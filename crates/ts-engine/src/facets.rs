//! Faceting (`facet_by`, `facet_query`, `facet_return_parent`, sampling), as v31 does it:
//! - the `facet_by` expressions: `Collection::parse_facet` (src/collection.cpp:8590), the facet query and the
//!   strategies: `Collection::search` (:3071–3170);
//! - the facet query's matching values: `Index::compute_facet_infos` (src/index.cpp:6588);
//! - the counts: `Index::do_facets` (src/index.cpp:1527) and its caller in `Index::search` (:4413), reference
//!   facets through `Index::get_reference_facet_ids` (:4710);
//! - the `facet_counts` entries: `Collection::populate_facets` (src/collection.cpp:10190) and
//!   `filter_dynamic_facets_by_occurrence` (:10611).
//!
//! Deviations from v31:
//! - counts are exact: v31's value index (`facet_strategy` `top_values`, or `automatic` on large results) walks
//!   values in count order and stops early; here every strategy counts every value (so a range facet's counts
//!   and a numeric facet's `stats` cover every value, not only the values the walk reached). Which values are
//!   kept follows v31: by count, or for an alpha-sorted facet v31 counts with its value index, the first ones in
//!   alphabetical order (`Settings::alpha_first`);
//! - the values kept at the `max_facet_values` cut are the first in the final order (count desc, shorter first,
//!   value desc); v31 breaks ties there on a hash of load-order facet ids;
//! - a value's `parent` and sort value come from its last document in seq_id order; v31 takes the one its last
//!   thread reached (with its value index, the collection's first document holding the value, as here);
//! - under group_by a value counts the groups of every match (v31: of the top 250 groups).

use crate::collection::{Collection, SchemaState};
use crate::references::Peers;
use crate::refsort::RefDocs;
use roaring::RoaringBitmap;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use ts_index::Index;
use ts_json::cnum;
use ts_query::params::{DropTokensMode, DropTokensParam, Enable, SearchArgs, TextMatchType};
use ts_schema::{ApiError, ApiResult, Field};
use ts_search::rank::Scored;
use ts_search::text::{QToken, QTokenLeaf, SearchField, TextOptions, TextSearch, TokenOrder};
use ts_text::{Tokenizer, TokenizerOptions};

/// One range of a range facet (v31 `range_specs_t`): `[lower, upper)`, keyed by its upper bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeSpec {
    pub label: String,
    pub lower: i64,
}

/// One parsed `facet_by` field (v31 `facet`).
#[derive(Debug, Clone, Default)]
pub struct Facet {
    pub field_name: String,
    pub orig_index: usize,
    pub is_top_k: bool,
    /// By upper bound.
    pub facet_range_map: BTreeMap<i64, RangeSpec>,
    pub is_range_query: bool,
    pub is_sort_by_alpha: bool,
    pub sort_order: String,
    pub sort_field: String,
    pub is_wildcard_match: bool,
    /// From a bare `*`: kept only for values in enough of the results (`facet_min_occurrence_ratio`).
    pub is_dynamic: bool,
    pub reference_collection_name: String,
    pub reference_collection_alias_name: String,
}

impl Facet {
    fn new(field_name: &str, orig_index: usize) -> Self {
        Self { field_name: field_name.to_string(), orig_index, ..Default::default() }
    }

    /// The collection a reference facet joins as written (an alias, or `coll.field`: typesense#3034), else its
    /// collection's name.
    fn join_name(&self) -> &str {
        if self.reference_collection_alias_name.is_empty() {
            &self.reference_collection_name
        } else {
            &self.reference_collection_alias_name
        }
    }

    /// The facet as `facet_by` names it: `$alias(field)` (or `$collection(field)` without `use_alias`) for a reference
    /// facet (typesense#2877 `get_facet_full_name`).
    fn full_name(&self, use_alias: bool) -> String {
        if use_alias && !self.reference_collection_alias_name.is_empty() {
            format!("${}({})", self.reference_collection_alias_name, self.field_name)
        } else if !self.reference_collection_name.is_empty() {
            format!("${}({})", self.reference_collection_name, self.field_name)
        } else {
            self.field_name.clone()
        }
    }

    /// v31 `facet::get_range`: the range holding `key`, by its upper bound.
    fn get_range(&self, key: i64) -> Option<i64> {
        let mut it = self.facet_range_map.range(key..);
        let mut e = it.next()?;
        if *e.0 == key {
            e = it.next()?;
        }
        (key >= e.1.lower).then_some(*e.0)
    }
}

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError::bad_request(msg)
}

fn trimmed(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_matches(|c: char| c.is_ascii_whitespace()).to_string()
}

/// A range bound (v31 `parse_facet`): empty = open, else an integer or float of the field's type.
fn range_bound(s: &str, f: &Field, open: i64) -> ApiResult<i64> {
    if s.is_empty() {
        Ok(open)
    } else if f.is_integer() && cnum::is_int64(s) {
        Ok(cnum::strtoll(s).0)
    } else if f.is_float() && cnum::is_float(s) {
        Ok(ts_index::float_to_int64(cnum::stof(s)))
    } else {
        Err(bad("Facet range value is not valid."))
    }
}

/// v31 `Collection::parse_facet` (collection.cpp:8590): adds the facets of one `facet_by` expression.
pub fn parse_facet(
    state: &SchemaState,
    facet_field: &str,
    facets: &mut Vec<Facet>,
    peers: &dyn Peers,
) -> ApiResult<()> {
    let b = facet_field.as_bytes();
    if b.first() == Some(&b'$') {
        return parse_reference_facet(facet_field, facets, peers);
    }
    let facet_of = |name: &str| state.search_field(name).filter(|f| f.facet);
    let not_found =
        |name: &str| ApiError::not_found(format!("Could not find a facet field named `{name}` in the schema."));
    let mut facet_field_name: Vec<u8> = Vec::new();
    let mut param_str: Vec<u8> = Vec::new();
    let (mut paran_open, mut brace_open) = (false, false);
    let mut order = String::new();
    let mut sort_alpha = false;
    let mut sort_field = String::new();
    let (mut colon_found, mut top_k_found, mut top_k) = (false, false, false);
    let (mut facet_param_count, mut comma_count) = (0u32, 0u32);
    let mut is_wildcard = false;
    let mut tup_vec: Vec<(i64, i64, String)> = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'(' {
            let name = String::from_utf8_lossy(&facet_field_name).into_owned();
            if facet_of(&name).is_none() {
                return Err(not_found(&name));
            }
            paran_open = true;
            i += 1;
            continue;
        } else if c == b'*' {
            if i != b.len() - 1 {
                return Err(ApiError::not_found("Only prefix matching with a wildcard is allowed."));
            }
            let prefix = &facet_field[..facet_field.len() - 1];
            let matching: Vec<&Field> = state.search_fields.iter().filter(|f| f.name.starts_with(prefix)).collect();
            if matching.is_empty() {
                return Err(ApiError::not_found(format!(
                    "Could not find a facet field for `{facet_field}` in the schema."
                )));
            }
            for f in matching.into_iter().filter(|f| f.facet) {
                let mut a = Facet::new(&f.name, facets.len());
                a.is_wildcard_match = true;
                a.is_dynamic = prefix.is_empty();
                facets.push(a);
            }
            i += 1;
            is_wildcard = true;
            continue;
        } else if c == b')' {
            if paran_open && facet_param_count == comma_count + 1 {
                if !colon_found && !top_k_found {
                    return Err(bad(format!("Invalid facet param `{}`.", String::from_utf8_lossy(&param_str))));
                }
                paran_open = false;
                comma_count = facet_param_count;
                break;
            }
            return Err(bad("Invalid facet format."));
        } else if c == b':' {
            if !paran_open || facet_param_count != comma_count {
                return Err(bad("Invalid facet format."));
            }
            colon_found = true;
            let param = trimmed(&param_str);
            param_str = param.clone().into_bytes();
            let name = String::from_utf8_lossy(&facet_field_name).into_owned();
            if param == "sort_by" {
                while i < b.len() && b[i] != b',' && b[i] != b')' {
                    param_str.push(b[i]);
                    i += 1;
                }
                let tokens = ts_schema::split_trimmed(&String::from_utf8_lossy(&param_str), ':');
                if tokens.len() != 3 {
                    return Err(bad("Invalid sort format."));
                }
                if tokens[1] == "_alpha" {
                    if !state.search_field(&name).is_some_and(Field::is_string) {
                        return Err(bad("Facet field should be string type to apply alpha sort."));
                    }
                    sort_alpha = true;
                } else {
                    sort_field.clone_from(&tokens[1]);
                    let Some(sf) = facet_of(&sort_field) else { return Err(not_found(&sort_field)) };
                    if sf.is_string() {
                        return Err(bad("Sort field should be non string type to apply sort."));
                    }
                }
                order = match tokens[2].as_str() {
                    "asc" | "desc" => tokens[2].clone(),
                    _ => return Err(bad("Invalid sort param.")),
                };
                facet_param_count += 1;
            } else if param == "top_k" {
                top_k_found = true;
                param_str.clear();
                i += 1;
                while i < b.len() && b[i] != b',' && b[i] != b')' {
                    param_str.push(b[i]);
                    i += 1;
                }
                match param_str.as_slice() {
                    b"true" => top_k = true,
                    b"false" => {}
                    _ => return Err(bad("top_k string format is invalid.")),
                }
                facet_param_count += 1;
            } else if i + 1 < b.len() && b[i + 1] == b'[' {
                let Some(a_field) = state.search_field(&name) else { return Err(not_found(&name)) };
                if tup_vec.is_empty() {
                    if !a_field.is_integer() && !a_field.is_float() {
                        return Err(bad("Range facet is restricted to only integer and float fields."));
                    }
                    if !a_field.sort {
                        return Err(bad("Range facets require sort enabled for the field."));
                    }
                }
                let range_val = param;
                if range_val.is_empty() {
                    return Err(bad("Facet range value is not valid."));
                }
                brace_open = true;
                let mut comma_found = 0;
                let (mut lower, mut upper) = (String::new(), String::new());
                i += 2;
                param_str.clear();
                while i < b.len() {
                    match b[i] {
                        b',' => {
                            if comma_found == 1 {
                                return Err(bad("Error splitting the facet range values."));
                            }
                            lower = trimmed(&param_str);
                            param_str.clear();
                            comma_found += 1;
                        }
                        b']' => {
                            brace_open = false;
                            upper = trimmed(&param_str);
                            i += 1;
                            break;
                        }
                        b')' => return Err(bad("Error splitting the facet range values.")),
                        x => param_str.push(x),
                    }
                    i += 1;
                }
                let lower_range = range_bound(&lower, a_field, i64::MIN)?;
                let upper_range = range_bound(&upper, a_field, i64::MAX)?;
                tup_vec.push((lower_range, upper_range, range_val));
                facet_param_count += 1;
            } else {
                return Err(bad(format!("Invalid facet param `{param}`.")));
            }
            continue;
        } else if c == b',' {
            param_str.clear();
            comma_count += 1;
            i += 1;
            continue;
        }
        if paran_open {
            param_str.push(c);
        } else {
            facet_field_name.push(c);
        }
        i += 1;
    }
    if paran_open || brace_open || facet_param_count != comma_count {
        return Err(bad("Invalid facet format."));
    }
    let name = String::from_utf8_lossy(&facet_field_name).into_owned();
    if facet_param_count == 0 && !is_wildcard && facet_of(&name).is_none() {
        return Err(not_found(&name));
    }
    if !tup_vec.is_empty() {
        tup_vec.sort();
        let mut a = Facet::new(&name, facets.len());
        for (lower, upper, label) in tup_vec {
            if !a.facet_range_map.is_empty() && !a.facet_range_map.contains_key(&lower) {
                return Err(bad("Ranges in range facet syntax should be continous."));
            }
            a.facet_range_map.insert(upper, RangeSpec { label, lower });
        }
        a.is_range_query = true;
        a.is_top_k = top_k;
        facets.push(a);
    } else if !is_wildcard {
        let mut a = Facet::new(&name, facets.len());
        a.is_top_k = top_k;
        a.is_sort_by_alpha = sort_alpha;
        a.sort_order = order;
        a.sort_field = sort_field;
        facets.push(a);
    }
    Ok(())
}

/// `$Coll(expr, …)`: the facets of the referenced collection (collection.cpp:8607).
fn parse_reference_facet(facet_field: &str, facets: &mut Vec<Facet>, peers: &dyn Peers) -> ApiResult<()> {
    let error_message = "Error parsing reference facet: ";
    let Some(open) = facet_field.find('(') else { return Err(bad(format!("{error_message}`{facet_field}`."))) };
    let mut ref_name = facet_field[1..open].to_string();
    let Some(ref_coll) = peers.collection(&ref_name) else {
        return Err(bad(format!("{error_message}Referenced collection `{ref_name}` not found.")));
    };
    let mut alias = String::new();
    let real = ref_coll.name();
    if ref_name != real {
        alias = std::mem::replace(&mut ref_name, real);
    }
    // `substr(open + 1, size - open - 2)`: the last character is dropped as the closing parenthesis.
    let end = facet_field.len().saturating_sub(1).max(open + 1);
    let expr = &facet_field[open + 1..end];
    let ref_state = ref_coll.state();
    let mut ref_facets = Vec::new();
    for s in ts_query::params::split_facet(expr) {
        if s.starts_with('$') {
            return Err(bad("Nested reference facets are not supported."));
        }
        parse_facet(&ref_state, &s, &mut ref_facets, peers)
            .map_err(|e| ApiError::new(e.code, format!("{error_message}{}", e.message)))?;
    }
    for mut f in ref_facets {
        f.reference_collection_name.clone_from(&ref_name);
        f.reference_collection_alias_name.clone_from(&alias);
        f.orig_index = facets.len();
        facets.push(f);
    }
    Ok(())
}

/// v31 `facet_query_t`, with the reference facet it names (typesense#2877).
#[derive(Debug, Clone, Default)]
pub struct FacetQuery {
    pub field_name: String,
    pub query: String,
    pub reference_collection_name: String,
    pub reference_collection_alias_name: String,
}

impl FacetQuery {
    /// Whether the query is on `facet` (typesense#2877 `facet_matches_query`): a reference facet's field of the same
    /// name is another facet.
    fn matches(&self, facet: &Facet) -> bool {
        !self.query.is_empty()
            && facet.field_name == self.field_name
            && facet.reference_collection_name == self.reference_collection_name
            && facet.reference_collection_alias_name == self.reference_collection_alias_name
    }
}

/// A search's faceting, checked before the search runs.
pub struct FacetPlan {
    pub facets: Vec<Facet>,
    pub query: FacetQuery,
    pub return_parent: Vec<String>,
    /// For each reference facet's collection, how a result reaches its documents.
    refs: HashMap<String, (Arc<Collection>, RefDocs)>,
}

/// v31 `Collection::process_facet_return_parent` (collection.cpp:8905).
fn return_parent_fields(state: &SchemaState, given: &[String]) -> ApiResult<Vec<String>> {
    let mut out = Vec::new();
    for val in given {
        if let Some(prefix) = val.strip_suffix('*') {
            if prefix.is_empty() {
                return Ok(vec!["*".into()]);
            }
            let matching: Vec<&Field> = state.search_fields.iter().filter(|f| f.name.starts_with(prefix)).collect();
            if matching.is_empty() {
                return Err(ApiError::not_found(format!(
                    "Could not find a facet_return_parent field for `{val}` in the schema."
                )));
            }
            out.extend(matching.into_iter().filter(|f| f.facet).map(|f| f.name.clone()));
        } else {
            out.push(val.clone());
        }
    }
    Ok(out)
}

/// The facets of a search (collection.cpp:3071–3170): `facet_by` (a missing field skipped under
/// `validate_field_names: false`), `facet_return_parent`, `facet_strategy` and `facet_query`.
pub fn plan(
    coll: &Collection,
    state: &SchemaState,
    a: &SearchArgs,
    joined: &HashMap<String, RoaringBitmap>,
    peers: &dyn Peers,
) -> ApiResult<FacetPlan> {
    let mut facets = Vec::new();
    for name in &a.facet_fields {
        match parse_facet(state, name, &mut facets, peers) {
            Ok(()) => {}
            Err(e) if e.code == 404 && !a.validate_field_names => {}
            Err(e) => return Err(e),
        }
    }
    // v31 `filter_reference_facets` (collection.cpp:3083).
    crate::join_policy::filter_reference_facets(a, &mut facets, peers)?;
    let return_parent = if a.facet_return_parent.is_empty() {
        Vec::new()
    } else {
        return_parent_fields(state, &a.facet_return_parent)?
    };
    let strategies = ts_schema::split_trimmed(&a.facet_strategy, ',');
    for s in &strategies {
        if !matches!(s.as_str(), "exhaustive" | "top_values" | "automatic") {
            return Err(bad(format!("Invalid facet index type: {s}")));
        }
    }
    if strategies.len() > 1 && strategies.len() != facets.len() {
        return Err(bad("Size of facet_index_type does not match size of facets."));
    }
    let mut query = FacetQuery::default();
    if !a.simple_facet_query.is_empty() {
        let Some(colon) = a.simple_facet_query.find(':') else {
            return Err(bad("Facet query must be in the `facet_field: value` format."));
        };
        if a.facet_fields.is_empty() {
            return Err(bad("The `facet_query` parameter is supplied without a `facet_by` parameter."));
        }
        let trim = |s: &str| s.trim_matches(|c: char| c.is_ascii_whitespace()).to_string();
        let fname = trim(&a.simple_facet_query[..colon]);
        let value = trim(&a.simple_facet_query[colon + 1..]);
        if !value.is_empty() {
            // A reference facet by its full name (`$Stock(location)`, alias or collection), any facet by its field's
            // name when only one facet has it (typesense#2877).
            let exact: Vec<&Facet> =
                facets.iter().filter(|f| fname == f.full_name(true) || fname == f.full_name(false)).collect();
            let short: Vec<&Facet> = facets.iter().filter(|f| f.field_name == fname).collect();
            let matched = match (exact.as_slice(), short.as_slice()) {
                ([f], _) => *f,
                ([], [f]) => *f,
                ([], [_, _, ..]) => {
                    return Err(bad(format!(
                        "Facet query refers to an ambiguous facet field `{fname}`. Use the fully-qualified reference \
                         facet field."
                    )));
                }
                _ => {
                    return Err(bad(format!(
                        "Facet query refers to a facet field `{fname}` that is not part of `facet_by` parameter."
                    )));
                }
            };
            // A reference facet's field was checked in its collection when `facet_by` was read.
            if matched.reference_collection_name.is_empty()
                && !state.search_field(&matched.field_name).is_some_and(|f| f.facet)
            {
                return Err(ApiError::not_found(format!(
                    "Could not find a facet field named `{fname}` in the schema."
                )));
            }
            query = FacetQuery {
                field_name: matched.field_name.clone(),
                query: value,
                reference_collection_name: matched.reference_collection_name.clone(),
                reference_collection_alias_name: matched.reference_collection_alias_name.clone(),
            };
        }
    }
    let mut refs = HashMap::new();
    for f in facets.iter().filter(|f| !f.reference_collection_name.is_empty()) {
        if refs.contains_key(f.join_name()) {
            continue;
        }
        let Some(ref_coll) = peers.collection(&f.reference_collection_name) else {
            return Err(bad(format!(
                "Referenced collection `{}` in `facet_by` not found.",
                f.reference_collection_name
            )));
        };
        let via = crate::references::join_field(f.join_name(), peers);
        let docs = RefDocs::new(coll, &ref_coll, joined, peers, via);
        refs.insert(f.join_name().to_string(), (ref_coll, docs));
    }
    Ok(FacetPlan { facets, query, return_parent, refs })
}

/// v31 `facet_count_t`: under group_by, `count` is the value's number of groups.
#[derive(Debug, Clone)]
struct Count {
    count: u64,
    doc_id: u32,
    sort_field_val: i64,
}

/// v31 `facet_stats_t`.
#[derive(Debug, Clone, Copy)]
struct Stats {
    min: f64,
    max: f64,
    sum: f64,
    count: f64,
}

impl Default for Stats {
    fn default() -> Self {
        Self { min: f64::MAX, max: -f64::MAX, sum: 0.0, count: 0.0 }
    }
}

/// One facet after counting (v31 `facet` after `do_facets`).
struct Counted {
    /// By value id, or by range (its upper bound) for a range facet; ascending.
    counts: Vec<(i64, Count)>,
    /// The facet query's searched tokens that reached each value.
    tokens: HashMap<i64, Vec<String>>,
    stats: Stats,
    sampled: bool,
}

/// Removes a referenced document's fields that the reference include leaves out (`prune_reference_parent`).
pub type PruneParent<'a> = &'a dyn Fn(&str, &mut Map<String, Value>);

/// What faceting needs from the search.
pub struct Inputs<'a> {
    /// Every match.
    pub ids: &'a RoaringBitmap,
    /// Under group_by, each match's group, in `ids` order.
    pub group_of: Option<&'a [u32]>,
    /// The results the topster kept (`top_k` facets count only those).
    pub top_k_ids: &'a RoaringBitmap,
    /// v31 `is_wildcard_no_filter_query` (index.cpp:4415): a wildcard search without filter or vector query.
    pub wildcard_no_filter: bool,
    /// `found` (groups under group_by).
    pub found: usize,
    pub num_documents: usize,
    /// A union member (v31 `populate_facets(…, is_union)`): no dynamic-facet filter here (the union filters
    /// after merging), and the keys the merge reads.
    pub union: bool,
    /// v31 `prune_reference_facet_parent`: the API key's join policy over a reference facet's parent document
    /// (by the facet's collection name or alias).
    pub prune_reference_parent: Option<PruneParent<'a>>,
}

/// The collection-level token settings (`symbols_to_index`, `token_separators`).
fn settings_of(state: &SchemaState) -> (Vec<u8>, Vec<u8>) {
    let s = state.index_settings();
    (s.symbols, s.separators)
}

/// v31 `compute_facet_infos` for the facet query's field (index.cpp:6672): the values of the results the
/// query's tokens reach, each with the searched tokens that reached it.
#[allow(clippy::too_many_arguments)]
fn facet_query_values(
    ix: &Index,
    field: &Field,
    query: &str,
    num_typos: usize,
    max_candidates: usize,
    ids: &RoaringBitmap,
    symbols: &[u8],
    separators: &[u8],
) -> HashMap<i64, Vec<String>> {
    let mut out = HashMap::new();
    let query = match (field.is_bool(), query) {
        (true, "true") => "1",
        (true, "false") => "0",
        _ => query,
    };
    // The field's own `symbols_to_index` / `token_separators`, else the collection's: the values were indexed with
    // them. Deviation (v31 issue #2351): v31 tokenizes the facet query with the collection's only, so with `+` indexed
    // by the field alone `name:C++` searched `c` and counted `C`, `C#` and `C++`.
    let own = |v: &[char]| -> Vec<u8> { v.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect() };
    let symbols = if field.symbols_to_index.is_empty() { symbols.to_vec() } else { own(&field.symbols_to_index) };
    let separators = if field.token_separators.is_empty() { separators.to_vec() } else { own(&field.token_separators) };
    // v31 tokenizes the facet query with the field's stemmer (collection.cpp:3812).
    let opts = TokenizerOptions {
        normalize: true,
        no_op: !field.is_string(),
        locale: &field.locale,
        symbols_to_index: &symbols,
        separators: &separators,
        stemmer: field.stemmer.get(),
        ..Default::default()
    };
    let query_tokens: Vec<String> = ts_text::tokenize(query, opts).unwrap_or_default();
    let n = query_tokens.len();
    let qtokens: Vec<QToken> = query_tokens
        .iter()
        .enumerate()
        .map(|(i, t)| QToken {
            position: i,
            value: t.clone(),
            is_prefix_searched: i == n - 1,
            root_len: t.len(),
            num_typos: 0,
        })
        .collect();
    let fields = [SearchField {
        name: field.name.clone(),
        str_name: field.faceted_name(),
        weight: 1,
        num_typos: num_typos as u32,
        prefix: true,
        is_array: field.is_array(),
        locale: field.locale.clone(),
        infix: ts_query::params::Enable::Off,
        infix_index: false,
    }];
    let o = TextOptions {
        match_type: TextMatchType::MaxScore,
        prioritize_exact_match: true,
        prioritize_token_position: false,
        prioritize_num_matching_fields: false,
        token_order: TokenOrder::MaxScore,
        typo_tokens_threshold: 1,
        drop_tokens_threshold: 0,
        drop_tokens_mode: DropTokensParam { mode: DropTokensMode::RightToLeft, token_limit: 1000 },
        max_candidates,
        min_len_1typo: 3,
        min_len_2typo: 7,
        exhaustive_search: false,
        enable_typos_for_numerical_tokens: true,
        enable_typos_for_alpha_numerical_tokens: true,
        split_join_tokens: Enable::Off,
        max_extra_prefix: i16::MAX as usize,
        max_extra_suffix: i16::MAX as usize,
        stopwords: None,
    };
    let excluded = RoaringBitmap::new();
    let mut ts = TextSearch::new(ix, &fields, Some(ids), &excluded, &o, |id, _| Scored {
        scores: [0; 3],
        seq_id: id,
        match_score_index: -1,
    });
    // The values the tokens reach are wanted, not the documents' text match.
    ts.text_score_needed = false;
    ts.fuzzy_only(&qtokens);
    let results = ts.results;
    let (Some(tf), Some(ff)) = (ix.text.get(&field.faceted_name()), ix.facets.get(&field.name)) else { return out };
    // Fewer distinct values than matching documents: each value's own tokens are checked instead of each document's
    // postings and positions (a wildcard `tags:tag01` read them for 13,000 documents to find 10 of 200 values). The
    // same values come out: an array element is reached when its tokens hold every searched token, and a value that
    // no document of `ids` holds is not counted.
    if field.is_string() && ff.num_values() < results.ids.len() as usize {
        let mut tokens_of: Vec<Option<Vec<String>>> = vec![None; ff.id_bound()];
        for searched in &results.searched_query_tokens {
            for v in 0..ff.id_bound() as u32 {
                if !ff.is_held(v) || out.contains_key(&i64::from(v)) {
                    continue;
                }
                let tokens = tokens_of[v as usize].get_or_insert_with(|| {
                    ts_index::analyze::string_field_tokens(
                        &Value::String(ff.value(v).to_string()),
                        field,
                        &symbols,
                        &separators,
                        false,
                    )
                });
                if searched.iter().all(|t| tokens.contains(t)) {
                    out.insert(i64::from(v), searched.clone());
                }
            }
        }
        return out;
    }
    for searched in &results.searched_query_tokens {
        let postings: Option<Vec<_>> = searched.iter().map(|t| tf.get(t.as_str())).collect();
        let Some(postings) = postings else { continue };
        for seq_id in &results.ids {
            // A document whose values all have their tokens already adds nothing (the first searched tokens to reach a
            // value stay): skipped before its postings and positions are read (a wildcard `tags:tag01` read them for
            // 13,000 documents to find 10 values).
            let values = ff.doc_values(seq_id);
            if values.is_empty() || values.iter().all(|v| out.contains_key(&i64::from(*v))) {
                continue;
            }
            if !postings.iter().all(|p| p.contains(seq_id)) {
                continue;
            }
            if field.is_array() {
                for array_index in matching_array_indices(&postings, seq_id) {
                    if let Some(v) = values.get(array_index) {
                        out.entry(i64::from(*v)).or_insert_with(|| searched.clone());
                    }
                }
            } else {
                out.entry(i64::from(values[0])).or_insert_with(|| searched.clone());
            }
        }
    }
    out
}

/// v31 `posting_list_t::get_matching_array_indices` (posting_list.cpp:1828): the array elements of
/// `seq_id` holding every token.
fn matching_array_indices(postings: &[ts_index::Postings<'_>], seq_id: u32) -> Vec<usize> {
    let mut tokens_at: BTreeMap<usize, HashSet<usize>> = BTreeMap::new();
    let mut offsets = Vec::new();
    for (j, p) in postings.iter().enumerate() {
        if !p.offsets_into(seq_id, &mut offsets) {
            return Vec::new();
        }
        let end = offsets.len();
        let mut k = 0usize;
        let mut prev_pos: i64 = -1;
        while k < end {
            let pos = i64::from(offsets[k]);
            k += 1;
            if pos == prev_pos {
                // The array index follows a repeated position; a 0 after it marks the element's last token.
                let array_index = offsets.get(k).copied().unwrap_or(0) as usize;
                if k + 1 < end && offsets[k + 1] == 0 {
                    k += 1;
                }
                tokens_at.entry(array_index).or_default().insert(j);
                k += 1;
                prev_pos = -1;
                continue;
            }
            prev_pos = pos;
        }
    }
    tokens_at.into_iter().filter(|(_, t)| t.len() == postings.len()).map(|(i, _)| i).collect()
}

/// v31 `Index::compute_facet_stats` for one value of the field.
fn stat_value(f: &Field, s: &str) -> Option<f64> {
    if f.is_int32() {
        Some(f64::from(cnum::atoll(s) as i32))
    } else if f.is_int64() {
        Some(cnum::atoll(s) as f64)
    } else if f.is_float() {
        Some(f64::from(cnum::stof(s)))
    } else {
        None
    }
}

/// Under group_by, the groups a facet's document counts for.
#[derive(Clone, Copy)]
enum Groups<'a> {
    /// A match's own group, by its position in the documents and its id.
    Own(&'a dyn Fn(usize, u32) -> Option<u32>),
    /// A reference facet's document: the groups of the matches that reference it (typesense#2877), the `i`th
    /// document's at `groups[starts[i]..starts[i + 1]]`.
    Referencing { groups: &'a [u32], starts: &'a [u32] },
}

/// v31 `Index::do_facets`, hash path (index.cpp:1654), for one facet over `docs` (ascending). Per value id:
/// its count (or its groups under group_by), its last document and that document's sort value.
#[allow(clippy::too_many_arguments)]
fn count_facet(
    ix: &Index,
    field: &Field,
    facet: &Facet,
    docs: &[u32],
    group: Option<Groups<'_>>,
    query_values: Option<&HashMap<i64, Vec<String>>>,
    sample_mod: Option<usize>,
    need_docs: bool,
) -> Counted {
    let mut out = Counted { counts: Vec::new(), tokens: HashMap::new(), stats: Stats::default(), sampled: false };
    let Some(ff) = ix.facets.get(&field.name) else { return out };
    if ff.num_values() == 0 {
        return out;
    }
    let compute_stats = !field.is_string() && !field.is_bool();
    let range_col = ix.sort.get(&facet.field_name);
    let sort_col = ix.sort.get(&facet.sort_field);
    let bound = ff.id_bound();
    // Every document of the collection (a wildcard search without filter): a value's count is the number of documents
    // holding it, which the facet index keeps, so no document is read (v31 takes its value index's counts the same
    // way, `facet_index_t::intersect`). Not when a value's last document is wanted (parents, a sort field), for
    // groups, ranges or sampling, nor for float stats (summed per document, their rounding would change).
    if docs.len() as u64 == ix.seq_ids.len()
        && !need_docs
        && group.is_none()
        && !facet.is_range_query
        && facet.sort_field.is_empty()
        && sample_mod.is_none()
        && !(compute_stats && field.is_float())
        && ff.doc_count(0).is_some()
    {
        for v in 0..bound as u32 {
            let Some(c) = ff.doc_count(v).filter(|&c| c > 0) else { continue };
            if compute_stats && let Some(x) = stat_value(field, ff.value(v)) {
                out.stats.min = out.stats.min.min(x);
                out.stats.max = out.stats.max.max(x);
                out.stats.sum += x * f64::from(c);
                out.stats.count += f64::from(c);
            }
            let key = i64::from(v);
            if let Some(q) = query_values {
                let Some(t) = q.get(&key) else { continue };
                out.tokens.entry(key).or_insert_with(|| t.clone());
            }
            out.counts.push((key, Count { count: u64::from(c), doc_id: 0, sort_field_val: i64::MAX }));
        }
        return out;
    }
    // Each value's documents counted on every core when nothing else is gathered per value (no groups, facet query,
    // ranges, sort field or stats): an exhaustive facet over 6M documents was 550 ms on one core. The last document
    // of a value is the highest (the documents ascend), so `fetch_max` gives what the walk in order gives.
    if !facet.is_range_query
        && group.is_none()
        && query_values.is_none()
        && !compute_stats
        && facet.sort_field.is_empty()
        && docs.len() > 100_000
    {
        use rayon::prelude::*;
        use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
        const PART: usize = 1 << 16;
        // Each part's values, once per document, handed to `count` (the documents ascend within a part).
        let walk = |part: usize, chunk: &[u32], count: &mut dyn FnMut(u32, u32)| {
            let mut doc_values = ff.cursor();
            let mut seen: Vec<u32> = Vec::new();
            for (j, &doc) in chunk.iter().enumerate() {
                if sample_mod.is_some_and(|m| !(part * PART + j).is_multiple_of(m)) {
                    continue;
                }
                let values = doc_values.doc_values(doc);
                seen.clear();
                for &v in values {
                    // An array value counts once per document.
                    if values.len() > 1 {
                        if seen.contains(&v) {
                            continue;
                        }
                        seen.push(v);
                    }
                    count(v, doc);
                }
            }
        };
        // Per value: its count and its last document plus one (0: none).
        let (counts, last): (Vec<u32>, Vec<u32>) = if bound <= 1 << 16 {
            // Few values (`type`: 5): every thread counts into arrays of its own, added up after (shared counters
            // were fought over: twice the time of one core).
            docs.par_chunks(PART)
                .enumerate()
                .fold(
                    || (vec![0u32; bound], vec![0u32; bound]),
                    |(mut c, mut l), (part, chunk)| {
                        walk(part, chunk, &mut |v, doc| {
                            c[v as usize] += 1;
                            l[v as usize] = l[v as usize].max(doc + 1);
                        });
                        (c, l)
                    },
                )
                .reduce(
                    || (vec![0u32; bound], vec![0u32; bound]),
                    |(mut c, mut l), (c2, l2)| {
                        for v in 0..bound {
                            c[v] += c2[v];
                            l[v] = l[v].max(l2[v]);
                        }
                        (c, l)
                    },
                )
        } else {
            // Many values (1.9M in a field): shared counters, rarely the same one at once.
            let counts: Vec<AtomicU32> = (0..bound).map(|_| AtomicU32::new(0)).collect();
            let last: Vec<AtomicU32> = (0..bound).map(|_| AtomicU32::new(0)).collect();
            docs.par_chunks(PART).enumerate().for_each(|(part, chunk)| {
                walk(part, chunk, &mut |v, doc| {
                    counts[v as usize].fetch_add(1, Relaxed);
                    last[v as usize].fetch_max(doc + 1, Relaxed);
                });
            });
            (
                counts.into_iter().map(AtomicU32::into_inner).collect(),
                last.into_iter().map(AtomicU32::into_inner).collect(),
            )
        };
        out.counts = (0..bound)
            .filter(|&v| last[v] != 0)
            .map(|v| (v as i64, Count { count: u64::from(counts[v]), doc_id: last[v] - 1, sort_field_val: i64::MAX }))
            .collect();
        return out;
    }
    const UNSEEN: u32 = u32::MAX;
    let mut counts: Vec<u32> = Vec::new();
    let mut last_doc: Vec<u32> = Vec::new();
    let mut sort_vals: Vec<i64> = Vec::new();
    if !facet.is_range_query {
        counts = vec![0; bound];
        last_doc = vec![UNSEEN; bound];
        if !facet.sort_field.is_empty() {
            sort_vals = vec![i64::MAX; bound];
        }
    }
    // Each value's number for the stats, parsed once.
    let mut nums: Vec<Option<f64>> = Vec::new();
    let mut parsed: Vec<bool> = Vec::new();
    if compute_stats {
        nums = vec![None; bound];
        parsed = vec![false; bound];
    }
    // Which (value, group) pairs counted already: FxHash (SipHash was a fifth of a group_by with facets).
    let mut value_groups: rustc_hash::FxHashSet<(i64, u32)> = rustc_hash::FxHashSet::default();
    if group.is_some() {
        // At most a pair a document's value: sized once (growing it was a sixth of a group_by with facets).
        value_groups.reserve(docs.len());
    }
    let mut ranges: Vec<(i64, Count)> = Vec::new();
    let mut seen: Vec<u32> = Vec::new();
    // The documents come in ascending order (a bitmap's): the multi-valued ones are read in one walk.
    let mut doc_values = ff.cursor();
    for (i, &doc) in docs.iter().enumerate() {
        if sample_mod.is_some_and(|m| i % m != 0) {
            continue;
        }
        let values = doc_values.doc_values(doc);
        if values.is_empty() {
            continue;
        }
        let own = match group {
            Some(Groups::Own(f)) => f(i, doc).map(|g| [g]),
            _ => None,
        };
        let groups: Option<&[u32]> = match group {
            None => None,
            Some(Groups::Own(_)) => own.as_ref().map(|g| &g[..]),
            Some(Groups::Referencing { groups, starts }) => Some(&groups[starts[i] as usize..starts[i + 1] as usize]),
        };
        // How many of the document's groups a value (or range) did not count yet: 1 without groups.
        let mut fresh = |key: i64| -> u32 {
            groups.map_or(1, |gs| gs.iter().filter(|&&g| value_groups.insert((key, g))).count() as u32)
        };
        seen.clear();
        for &v in values {
            // An array value counts once per document.
            if values.len() > 1 {
                if seen.contains(&v) {
                    continue;
                }
                seen.push(v);
            }
            let vi = v as usize;
            if compute_stats {
                if !parsed[vi] {
                    parsed[vi] = true;
                    nums[vi] = stat_value(field, ff.value(v));
                }
                if let Some(x) = nums[vi] {
                    out.stats.min = out.stats.min.min(x);
                    out.stats.max = out.stats.max.max(x);
                    out.stats.sum += x;
                    out.stats.count += 1.0;
                }
            }
            if facet.is_range_query {
                let doc_val = range_col.and_then(|c| c.get(doc)).unwrap_or(i64::MAX);
                let Some(range_id) = facet.get_range(doc_val) else { continue };
                let pos = match ranges.iter().position(|(k, _)| *k == range_id) {
                    Some(p) => p,
                    None => {
                        ranges.push((range_id, Count { count: 0, doc_id: doc, sort_field_val: 0 }));
                        ranges.len() - 1
                    }
                };
                ranges[pos].1.count += u64::from(fresh(range_id));
                continue;
            }
            let key = i64::from(v);
            if let Some(q) = query_values {
                let Some(t) = q.get(&key) else { continue };
                out.tokens.entry(key).or_insert_with(|| t.clone());
            }
            last_doc[vi] = doc;
            counts[vi] += fresh(key);
            if !sort_vals.is_empty() {
                sort_vals[vi] = sort_col.and_then(|s| s.get(doc)).unwrap_or(i64::MAX);
            }
        }
    }
    if facet.is_range_query {
        ranges.sort_by_key(|(k, _)| *k);
        out.counts = ranges;
    } else {
        out.counts = (0..bound)
            .filter(|&v| last_doc[v] != UNSEEN)
            .map(|v| {
                let sort_field_val = sort_vals.get(v).copied().unwrap_or(i64::MAX);
                (v as i64, Count { count: u64::from(counts[v]), doc_id: last_doc[v], sort_field_val })
            })
            .collect();
    }
    out
}

/// v31 `Collection::get_parent_object` (collection.cpp:5692).
fn parent_object(parent: &Value, child: &Value, path: &[String], index: usize, val: &str) -> Value {
    if index == path.len() {
        let as_str = |v: &Value| -> String {
            match v {
                Value::String(s) => s.clone(),
                Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string(),
                Value::Number(n) => cnum::float_to_str(n.as_f64().unwrap_or(0.0) as f32),
                Value::Bool(b) => (if *b { "true" } else { "false" }).into(),
                _ => String::new(),
            }
        };
        if as_str(child) == val {
            return parent.clone();
        }
        if let Value::Array(a) = child
            && a.iter().any(|e| as_str(e) == val)
        {
            return parent.clone();
        }
        return Value::Null;
    }
    let fname = &path[index];
    match child {
        Value::Object(m) if m.contains_key(fname) => parent_object(child, &m[fname], path, index + 1, val),
        Value::Array(a) => {
            for e in a {
                let doc = parent_object(e, e, path, index, val);
                if !json_empty(&doc) {
                    return doc;
                }
            }
            Value::Null
        }
        _ => Value::Null,
    }
}

/// nlohmann `empty()`: null, or an empty array or object.
fn json_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.is_empty(),
        _ => false,
    }
}

/// v31 `Collection::get_facet_parent` (collection.cpp:5756).
fn facet_parent(field_name: &str, document: &Map<String, Value>, val: &str) -> Value {
    let path: Vec<String> = ts_schema::split_trimmed(field_name, '.');
    let doc = Value::Object(document.clone());
    match path.first().and_then(|p| document.get(p)) {
        Some(child) => parent_object(&doc, child, &path, 1, val),
        None => doc,
    }
}

/// One `facet_counts` value before ordering (v31 `facet_value_t`).
struct FacetValue {
    value: String,
    highlighted: String,
    count: u64,
    sort_field_val: i64,
    parent: Value,
    facet_filter: String,
}

/// v31 `Collection::facet_count_str_compare`: count desc, shorter value first, value desc.
fn count_str_order(a: &FacetValue, b: &FacetValue) -> std::cmp::Ordering {
    // `then_with`: the strings are compared only when the counts and lengths tie (`then` compared them every time).
    b.count.cmp(&a.count).then(a.value.len().cmp(&b.value.len())).then_with(|| b.value.cmp(&a.value))
}

/// The search's settings faceting reads.
pub struct Settings<'a> {
    pub prune_reference_parent: Option<PruneParent<'a>>,
    pub max_facet_values: usize,
    pub raw_query: &'a str,
    pub highlight_affix_num_tokens: usize,
    pub snippet_threshold: usize,
    pub highlight_start_tag: &'a str,
    pub highlight_end_tag: &'a str,
    /// A big facet's counts may be JSON text (`ts_json::raw`): the response is only written, not read
    /// (`SearchArgs::written_only`, not a union).
    pub raw_counts: bool,
    /// v31 counts this facet with its value index (`uses_value_index`): an alpha-sorted facet keeps the first
    /// `max_facet_values` values in alphabetical order (not the most frequent), and a value's parent is the
    /// first document of the collection holding it.
    pub value_index: bool,
}

/// Whether v31 counts a facet with its value index (`Index::compute_facet_infos`, index.cpp:6661): never under
/// `exhaustive` or group_by, nor for a field without one (past 10,000 documents, a field with more distinct values
/// than 80% of the documents, or held by fewer than 10,000 of them, has none:
/// `facet_index_t::check_for_high_cardinality`, facet_index.cpp:499); always under `top_values`; under
/// `automatic`, without a sort field, for a wildcard search with no filter, an alpha sort, or more than 1,000
/// results that are either more than half the documents or spread over fewer than 250 values.
fn uses_value_index(
    ff: &ts_index::facets::FacetField,
    facet: &Facet,
    strategy: &str,
    grouped: bool,
    results: usize,
    total_docs: usize,
    wildcard_no_filter: bool,
) -> bool {
    let high_cardinality = total_docs > 10_000
        && (ff.num_values() > (0.8 * total_docs as f64) as usize || (ff.num_docs() > 0 && ff.num_docs() < 10_000));
    if strategy == "exhaustive" || grouped || high_cardinality {
        return false;
    }
    strategy == "top_values"
        || (facet.sort_field.is_empty()
            && (wildcard_no_filter
                || (results > 1000 && ff.num_values() < 250)
                || (results > 1000 && results * 2 > total_docs)
                || facet.is_sort_by_alpha))
}

/// v31's value index gives a value the first document of the collection holding it (`ids_t::first_id`,
/// facet_index.cpp:313): the first in seq_id order for each of `wanted`.
fn first_docs(ix: &Index, ff: &ts_index::facets::FacetField, wanted: &[u32]) -> HashMap<u32, u32> {
    let mut left: HashSet<u32> = wanted.iter().copied().collect();
    let mut out = HashMap::with_capacity(left.len());
    let mut cursor = ff.cursor();
    for doc in &ix.seq_ids {
        if left.is_empty() {
            break;
        }
        for v in cursor.doc_values(doc) {
            if left.remove(v) {
                out.insert(*v, doc);
            }
        }
    }
    out
}

/// The `facet_counts` of a search: the counts (v31 `Index::search`'s faceting, index.cpp:4413) and the entries
/// (`populate_facets`, `filter_dynamic_facets_by_occurrence`). `ix` is the collection's index, held by the caller.
pub fn facet_counts(
    coll: &Collection,
    ix: &Index,
    state: &SchemaState,
    plan: &FacetPlan,
    a: &SearchArgs,
    inputs: &Inputs<'_>,
) -> ApiResult<Vec<Value>> {
    let mut out: Vec<(Value, bool)> = Vec::new();
    if plan.facets.is_empty() {
        return Ok(Vec::new());
    }
    // Sampling (collection.cpp:3400, index.cpp:4413).
    let mut sample_percent = a.facet_sample_percent;
    if a.facet_sample_slope > 0 && a.facet_sample_threshold > 0 {
        let slope = a.facet_sample_slope as f32 / 100.0;
        let docs = inputs.num_documents as f32 - a.facet_sample_threshold as f32;
        sample_percent = 5f32.max(100.0 - slope * docs / a.facet_sample_threshold as f32) as usize;
    }
    let estimate = sample_percent > 0 && sample_percent < 100 && inputs.ids.len() as usize > a.facet_sample_threshold;
    let sample_mod = estimate.then(|| 100 / sample_percent.max(1));
    let all_docs: Vec<u32> = inputs.ids.iter().collect();
    let top_k_docs: Vec<u32> = inputs.top_k_ids.iter().collect();
    // A document's group: by position over every match, by rank over the top-k ones.
    let group_all = |i: usize, _doc: u32| -> Option<u32> { inputs.group_of?.get(i).copied() };
    let group_ranked = |_i: usize, doc: u32| -> Option<u32> {
        let pos = inputs.ids.rank(doc).checked_sub(1)? as usize;
        inputs.group_of?.get(pos).copied()
    };
    let (symbols, separators) = settings_of(state);
    let strategies = ts_schema::split_trimmed(&a.facet_strategy, ',');
    for facet in &plan.facets {
        let is_ref = !facet.reference_collection_name.is_empty();
        // A reference facet counts in the referenced collection, over the documents the results reference.
        let ref_entry = if is_ref { plan.refs.get(facet.join_name()) } else { None };
        let ref_ix_guard = ref_entry.map(|(c, _)| c.index());
        let ref_state = ref_entry.map(|(c, _)| c.state());
        let (f_ix, f_state): (&Index, &SchemaState) = match (&ref_ix_guard, &ref_state) {
            (Some(g), Some(s)) => (g, s),
            _ => (ix, state),
        };
        let Some(field) = f_state.search_field(&facet.field_name).cloned() else { continue };
        let own_group: &dyn Fn(usize, u32) -> Option<u32> = if facet.is_top_k { &group_ranked } else { &group_all };
        let ref_docs: Vec<u32>;
        let (mut ref_groups, mut ref_starts): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
        let docs: &[u32] = match ref_entry {
            Some((_, refs)) => {
                let base: &[u32] = if facet.is_top_k { &top_k_docs } else { &all_docs };
                if inputs.group_of.is_some() {
                    // Each referenced document with the groups of the matches referencing it (typesense#2877).
                    let mut pairs: Vec<(u32, u32)> = Vec::with_capacity(base.len());
                    for (i, &d) in base.iter().enumerate() {
                        let Some(g) = own_group(i, d) else { continue };
                        pairs.extend(refs.of(ix, d).into_iter().map(|r| (r, g)));
                    }
                    pairs.sort_unstable();
                    pairs.dedup();
                    let mut docs = Vec::new();
                    ref_groups.reserve(pairs.len());
                    for (r, g) in pairs {
                        if docs.last() != Some(&r) {
                            docs.push(r);
                            ref_starts.push(ref_groups.len() as u32);
                        }
                        ref_groups.push(g);
                    }
                    ref_starts.push(ref_groups.len() as u32);
                    ref_docs = docs;
                } else {
                    let mut r = RoaringBitmap::new();
                    for &d in base {
                        r.extend(refs.of(ix, d));
                    }
                    ref_docs = r.iter().collect();
                }
                &ref_docs
            }
            None if facet.is_top_k => &top_k_docs,
            None => &all_docs,
        };
        let groups = match (inputs.group_of, is_ref) {
            (None, _) => None,
            (Some(_), false) => Some(Groups::Own(own_group)),
            (Some(_), true) => Some(Groups::Referencing { groups: &ref_groups, starts: &ref_starts }),
        };
        let query_values = (!docs.is_empty() && plan.query.matches(facet)).then(|| {
            let ids: RoaringBitmap = docs.iter().copied().collect();
            let (s, sep) = if is_ref { settings_of(f_state) } else { (symbols.clone(), separators.clone()) };
            facet_query_values(
                f_ix,
                &field,
                &plan.query.query,
                a.facet_query_num_typos,
                a.max_candidates,
                &ids,
                &s,
                &sep,
            )
        });
        let parent_coll = match ref_entry {
            Some((c, _)) => &**c,
            None => coll,
        };
        let strategy = if strategies.len() > 1 { strategies.get(facet.orig_index) } else { strategies.first() };
        let value_index = f_ix.facets.get(&field.name).is_some_and(|ff| {
            let strategy = strategy.map_or("automatic", String::as_str);
            uses_value_index(
                ff,
                facet,
                strategy,
                inputs.group_of.is_some(),
                docs.len(),
                parent_coll.num_documents() as usize,
                inputs.wildcard_no_filter && !is_ref,
            )
        });
        // A wildcard search without filter reads v31's value index's own counts: exact, sampled or not.
        let exact = value_index && inputs.wildcard_no_filter && !is_ref;
        // A value's last document is read for its parent unless v31's value index gives the first one (`first_docs`).
        let return_parent =
            (plan.return_parent.len() == 1 && plan.return_parent[0] == "*") || plan.return_parent.contains(&field.name);
        let need_docs = return_parent && (field.nested || is_ref) && !value_index;
        let mut counted = count_facet(
            f_ix,
            &field,
            facet,
            docs,
            groups,
            query_values.as_ref(),
            if exact { None } else { sample_mod },
            need_docs,
        );
        if estimate && !exact {
            for (_, c) in &mut counted.counts {
                c.count = (c.count as f64 * f64::from(100.0f32 / sample_percent as f32)) as u64;
            }
        }
        counted.sampled = estimate;
        if let Some(entry) = facet_entry(
            parent_coll,
            f_ix,
            f_state,
            &field,
            facet,
            &counted,
            plan,
            &Settings {
                prune_reference_parent: inputs.prune_reference_parent,
                max_facet_values: a.max_facet_values,
                raw_query: &a.raw_query,
                highlight_affix_num_tokens: a.highlight_affix_num_tokens,
                snippet_threshold: a.snippet_threshold,
                highlight_start_tag: &a.highlight_start_tag,
                highlight_end_tag: &a.highlight_end_tag,
                raw_counts: a.written_only && !inputs.union,
                value_index,
            },
        )? {
            let mut entry = entry;
            if inputs.union {
                entry["is_dynamic"] = json!(facet.is_dynamic);
                entry["is_sortby_alpha"] = json!(facet.is_sort_by_alpha);
                entry["sort_order"] = json!(facet.sort_order);
                if !facet.reference_collection_name.is_empty() {
                    entry["merge_key"] = json!(format!("${}({})", facet.reference_collection_name, facet.field_name));
                }
            }
            out.push((entry, facet.is_dynamic));
        }
    }
    if inputs.union {
        return Ok(out.into_iter().map(|(e, _)| e).collect());
    }
    // v31 `filter_dynamic_facets_by_occurrence`: a bare `*` keeps the values in enough of the results.
    let ratio = a.facet_min_occurrence_ratio;
    let mut kept = Vec::new();
    for (mut entry, dynamic) in out {
        if !dynamic || ratio <= 0.0 || inputs.found == 0 {
            kept.push(entry);
            continue;
        }
        let counts: Vec<Value> = entry["counts"].as_array().map_or_default(|c| {
            c.iter()
                .filter(|x| x["count"].as_u64().unwrap_or(0) as f32 / inputs.found as f32 >= ratio)
                .cloned()
                .collect()
        });
        if !counts.is_empty() {
            entry["stats"]["total_values"] = json!(counts.len());
            entry["counts"] = Value::Array(counts);
            kept.push(entry);
        }
    }
    Ok(kept)
}

/// v31 `Collection::populate_facets` for one facet (collection.cpp:10202); None for a wildcard facet with no
/// value.
#[allow(clippy::too_many_arguments)]
fn facet_entry(
    coll: &Collection,
    ix: &Index,
    state: &SchemaState,
    field: &Field,
    facet: &Facet,
    counted: &Counted,
    plan: &FacetPlan,
    s: &Settings<'_>,
) -> ApiResult<Option<Value>> {
    if facet.is_wildcard_match && counted.counts.is_empty() {
        return Ok(None);
    }
    let ref_display = if facet.reference_collection_alias_name.is_empty() {
        &facet.reference_collection_name
    } else {
        &facet.reference_collection_alias_name
    };
    let is_ref = !facet.reference_collection_name.is_empty();
    let field_name = if is_ref { format!("${ref_display}({})", facet.field_name) } else { facet.field_name.clone() };
    let mut values: Vec<FacetValue> = Vec::new();
    let mut raw_counts: Option<String> = None;
    if facet.is_range_query {
        for (upper, c) in &counted.counts {
            let Some(spec) = facet.facet_range_map.get(upper) else { continue };
            let mut facet_filter = String::new();
            if is_ref {
                let bound = |x: i64| {
                    if field.is_float() { cnum::float_to_str(ts_index::int64_to_float(x)) } else { x.to_string() }
                };
                facet_filter = if spec.lower == i64::MIN {
                    format!("${ref_display}({}: <={})", facet.field_name, bound(*upper))
                } else if *upper == i64::MAX {
                    format!("${ref_display}({}: >={})", facet.field_name, bound(spec.lower))
                } else {
                    format!("${ref_display}({}: [{}..{}])", facet.field_name, bound(spec.lower), bound(*upper))
                };
            }
            values.push(FacetValue {
                value: spec.label.clone(),
                highlighted: String::new(),
                count: c.count,
                sort_field_val: 0,
                parent: Value::Null,
                facet_filter,
            });
        }
    } else {
        let should_return_parent =
            (plan.return_parent.len() == 1 && plan.return_parent[0] == "*") || plan.return_parent.contains(&field.name);
        // The `max_facet_values` best (see the module's deviations); no value counted when no document holds one.
        let mut order: Vec<(&i64, &Count, &str)> = Vec::new();
        let ff = ix.facets.get(&field.name);
        if let Some(ff) = ff {
            // Each value's text looked up once (a comparison looked both up again: 1.8M values sorted in an
            // exhaustive facet); ties keep the counting order, as the stable sort did, so the order is total and
            // the best `max_facet_values` can be selected before only they are sorted.
            let mut keyed: Vec<(usize, &i64, &Count, &str)> =
                counted.counts.iter().enumerate().map(|(i, (k, c))| (i, k, c, ff.value(*k as u32))).collect();
            let (alpha_first, alpha_desc) = (s.value_index && facet.is_sort_by_alpha, facet.sort_order != "asc");
            let best = |x: &(usize, &i64, &Count, &str), y: &(usize, &i64, &Count, &str)| {
                if alpha_first {
                    // v31 walks the value index in its `std::map` (byte) order and keeps the first values found.
                    let o = x.3.cmp(y.3);
                    return if alpha_desc { o.reverse() } else { o }.then(x.0.cmp(&y.0));
                }
                // The strings compared only on a tie of count and length (`then` compared them every time).
                y.2.count.cmp(&x.2.count).then(x.3.len().cmp(&y.3.len())).then_with(|| y.3.cmp(x.3)).then(x.0.cmp(&y.0))
            };
            if s.max_facet_values == 0 {
                keyed.clear();
            } else if s.max_facet_values < keyed.len() {
                keyed.select_nth_unstable_by(s.max_facet_values - 1, best);
                keyed.truncate(s.max_facet_values);
            }
            // On every core when large (1.9M values over 8.85M documents: most counts tie, so the values' strings
            // are compared); the order is total, so the result is the one-core sort's.
            if keyed.len() > 50_000 {
                use rayon::prelude::*;
                keyed.par_sort_unstable_by(best);
            } else {
                keyed.sort_unstable_by(best);
            }
            order = keyed.into_iter().map(|(_, k, c, v)| (k, c, v)).collect();
        }
        let (own_symbols, own_separators) = field_settings(field, state);
        let simple = !plan.query.matches(facet) && !(should_return_parent && (field.nested || is_ref));
        // Written straight to JSON when only the response reads them, the order is the count order and nothing
        // filters them after (no dynamic facet): no entry made (1.9M values, 139 MB, a third of the request).
        if s.raw_counts
            && simple
            && order.len() > 50_000
            && !facet.is_dynamic
            && !facet.is_sort_by_alpha
            && facet.sort_field.is_empty()
        {
            let filter = is_ref.then(|| (ref_display.as_str(), facet.field_name.as_str(), field.is_string()));
            raw_counts = Some(counts_json(&order, filter));
            order = Vec::new();
        }
        // Without a facet query or parents, each value's entry is its text and count: many of them (1.9M values)
        // are made on every core, in order.
        if order.len() > 50_000 && simple {
            use rayon::prelude::*;
            values = order
                .into_par_iter()
                .map(|(_, c, value)| {
                    let facet_filter = if !is_ref {
                        String::new()
                    } else if field.is_string() {
                        format!("${ref_display}({}: `{value}`)", facet.field_name)
                    } else {
                        format!("${ref_display}({}: {value})", facet.field_name)
                    };
                    let value = value.to_string();
                    FacetValue {
                        highlighted: value.clone(),
                        value,
                        count: c.count,
                        sort_field_val: c.sort_field_val,
                        parent: Value::Null,
                        facet_filter,
                    }
                })
                .collect();
            order = Vec::new();
        }
        let parents = if should_return_parent
            && (field.nested || is_ref)
            && s.value_index
            && let Some(ff) = ff
        {
            first_docs(ix, ff, &order.iter().map(|(k, _, _)| **k as u32).collect::<Vec<_>>())
        } else {
            HashMap::new()
        };
        for (key, c, value) in order {
            let value = value.to_string();
            let mut highlighted = value.clone();
            if plan.query.matches(facet) {
                match facet_query_highlight(
                    ix,
                    field,
                    &value,
                    &plan.query.query,
                    counted.tokens.get(key),
                    &own_symbols,
                    &own_separators,
                    s,
                ) {
                    Some(h) => highlighted = h,
                    None => continue,
                }
            }
            let mut parent = Value::Null;
            if should_return_parent && (field.nested || is_ref) {
                let state = coll.state();
                let doc_id = parents.get(&(*key as u32)).copied().unwrap_or(c.doc_id);
                let Ok(mut document) = coll.document_from_store(&state, doc_id, false) else { continue };
                if is_ref && let Some(prune) = s.prune_reference_parent {
                    prune(ref_display, &mut document);
                }
                parent = facet_parent(&field.name, &document, &value);
            }
            let facet_filter = if is_ref {
                if field.is_string() {
                    format!("${ref_display}({}: `{value}`)", facet.field_name)
                } else {
                    format!("${ref_display}({}: {value})", facet.field_name)
                }
            } else {
                String::new()
            };
            values.push(FacetValue {
                value,
                highlighted,
                count: c.count,
                sort_field_val: c.sort_field_val,
                parent,
                facet_filter,
            });
        }
    }
    let asc = facet.sort_order == "asc";
    if facet.is_sort_by_alpha {
        values.sort_by(|x, y| if asc { x.value.cmp(&y.value) } else { y.value.cmp(&x.value) });
    } else if !facet.sort_field.is_empty() {
        values.sort_by(|x, y| {
            let o = (x.sort_field_val, x.count).cmp(&(y.sort_field_val, y.count));
            if asc { o } else { o.reverse() }
        });
    } else {
        values.sort_by(count_str_order);
    }
    // The strings moved in (`json!` of a String copies it); on every core when many.
    let entry = |v: FacetValue| -> Value {
        let mut m = Map::with_capacity(3);
        m.insert("count".into(), json!(v.count));
        m.insert("highlighted".into(), Value::String(v.highlighted));
        m.insert("value".into(), Value::String(v.value));
        if !json_empty(&v.parent) {
            m.insert("parent".into(), v.parent);
        }
        if !v.facet_filter.is_empty() {
            m.insert("facet_filter".into(), Value::String(v.facet_filter));
        }
        Value::Object(m)
    };
    let counts: Vec<Value> = if values.len() > 50_000 {
        use rayon::prelude::*;
        values.into_par_iter().map(entry).collect()
    } else {
        values.into_iter().map(entry).collect()
    };
    let mut stats = Map::new();
    let st = counted.stats;
    if st.count != 0.0 {
        stats.insert("min".into(), json!(st.min));
        stats.insert("max".into(), json!(st.max));
        stats.insert("sum".into(), json!(st.sum));
        stats.insert("avg".into(), json!(st.sum / st.count));
    }
    stats.insert("total_values".into(), json!(counted.counts.len()));
    // v31's `is_dynamic` key is only read by `filter_dynamic_facets_by_occurrence` and then erased. Built by moving
    // the parts in: `json!` with variables serializes them into a new tree (a copy of every count).
    let mut out = Map::with_capacity(4);
    out.insert("counts".into(), raw_counts.map_or(Value::Array(counts), ts_json::raw));
    out.insert("field_name".into(), Value::String(field_name));
    out.insert("sampled".into(), json!(counted.sampled));
    out.insert("stats".into(), Value::Object(stats));
    Ok(Some(Value::Object(out)))
}

/// The JSON of the count entries of `order` (values in their final order), as the `Value` entries are written: keys
/// sorted, `facet_filter` for a reference facet (`filter`: how it is shown, the field, whether a string), no parent.
/// In slices on every core.
fn counts_json(order: &[(&i64, &Count, &str)], filter: Option<(&str, &str, bool)>) -> String {
    use rayon::prelude::*;
    let parts: Vec<String> = order
        .par_chunks(8192)
        .map(|slice| {
            let mut s = String::with_capacity(slice.len() * 64);
            for (i, (_, c, v)) in slice.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str("{\"count\":");
                ts_json::write_number(&mut s, &serde_json::Number::from(c.count));
                if let Some((shown, name, is_string)) = filter {
                    s.push_str(",\"facet_filter\":");
                    let f =
                        if is_string { format!("${shown}({name}: `{v}`)") } else { format!("${shown}({name}: {v})") };
                    ts_json::write_str(&mut s, &f);
                }
                s.push_str(",\"highlighted\":");
                ts_json::write_str(&mut s, v);
                s.push_str(",\"value\":");
                ts_json::write_str(&mut s, v);
                s.push('}');
            }
            s
        })
        .collect();
    let mut out = String::with_capacity(parts.iter().map(String::len).sum::<usize>() + parts.len() + 2);
    out.push('[');
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(p);
    }
    out.push(']');
    out
}

/// The field's own `symbols_to_index` / `token_separators`, else the collection's.
fn field_settings(field: &Field, state: &SchemaState) -> (Vec<u8>, Vec<u8>) {
    let (cs, csep) = settings_of(state);
    let own = |v: &[char]| -> Vec<u8> { v.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect() };
    let symbols = if field.symbols_to_index.is_empty() { cs } else { own(&field.symbols_to_index) };
    let separators = if field.token_separators.is_empty() { csep } else { own(&field.token_separators) };
    (symbols, separators)
}

/// A facet value highlighted for the facet query (collection.cpp:10347); None when the value is left out
/// (the query has no token).
#[allow(clippy::too_many_arguments)]
fn facet_query_highlight(
    ix: &Index,
    field: &Field,
    value: &str,
    query: &str,
    searched: Option<&Vec<String>>,
    symbols: &[u8],
    separators: &[u8],
    s: &Settings<'_>,
) -> Option<String> {
    let opts = |normalize| TokenizerOptions {
        normalize,
        locale: &field.locale,
        symbols_to_index: symbols,
        separators,
        stemmer: field.stemmer.get(),
        ..Default::default()
    };
    let fquery_tokens = ts_text::tokenize(query, opts(true)).unwrap_or_default();
    if fquery_tokens.is_empty() {
        return None;
    }
    let ftokens: Vec<String> = searched.cloned().unwrap_or_default();
    let mut leaves: BTreeMap<String, QTokenLeaf> = BTreeMap::new();
    for (ti, tok) in ftokens.iter().enumerate() {
        let tok = if field.is_bool() {
            if tok == "1" { "true".to_string() } else { "false".to_string() }
        } else {
            tok.clone()
        };
        // `Tokenizer::tokenize(std::string&)`: the token normalized in place (its first token).
        let resolved =
            Tokenizer::new(&tok, opts(true)).ok().and_then(|mut t| t.next()).map_or_else(|| tok.clone(), |t| t.text);
        let root_len = if fquery_tokens.len() == ftokens.len() { fquery_tokens[ti].len() } else { resolved.len() };
        leaves.insert(resolved, QTokenLeaf { root_len, num_typos: 0, is_prefix_searched: ti == ftokens.len() - 1 });
    }
    // Unnormalized for the word-tokenizer locales (collection.cpp:10343, 10397).
    let raw_tokens = ts_text::tokenize(query, opts(!ts_text::has_word_tokenizer(&field.locale))).unwrap_or_default();
    let last = raw_tokens.last()?;
    let prefix_token_num_chars = last.chars().count();
    let snippet = ts_search::highlight::facet_value_snippet(
        ix,
        value,
        field,
        symbols,
        separators,
        &leaves,
        prefix_token_num_chars,
        s.highlight_affix_num_tokens,
        s.snippet_threshold,
        s.highlight_start_tag,
        s.highlight_end_tag,
        s.raw_query,
    );
    Some(snippet.unwrap_or_else(|| value.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The counts written as JSON text are the bytes of the `Value` entries written by `ts_json`: escapes and
    /// other scripts in values, big counts, a plain facet and reference facets on a string and a number field.
    #[test]
    fn counts_json_writes_the_value_entries() {
        let names = ["Donald Trump", "a \"quoted\" \\ value\n", "é€😀", "", "x"];
        let counts: Vec<Count> = (0..names.len())
            .map(|i| Count { count: [90_342u64, 1, u64::MAX, 7, 0][i], doc_id: i as u32, sort_field_val: 0 })
            .collect();
        let keys: Vec<i64> = (0..names.len() as i64).collect();
        let order: Vec<(&i64, &Count, &str)> = (0..names.len()).map(|i| (&keys[i], &counts[i], names[i])).collect();
        for filter in [None, Some(("Authors", "name", true)), Some(("Pubs", "id", false))] {
            let entries: Vec<Value> = order
                .iter()
                .map(|(_, c, v)| {
                    let mut m = Map::new();
                    m.insert("count".into(), json!(c.count));
                    m.insert("highlighted".into(), json!(v));
                    m.insert("value".into(), json!(v));
                    if let Some((shown, name, is_string)) = filter {
                        let f = if is_string {
                            format!("${shown}({name}: `{v}`)")
                        } else {
                            format!("${shown}({name}: {v})")
                        };
                        m.insert("facet_filter".into(), json!(f));
                    }
                    Value::Object(m)
                })
                .collect();
            assert_eq!(counts_json(&order, filter), ts_json::to_string(&Value::Array(entries)), "{filter:?}");
        }
        assert_eq!(counts_json(&[], None), "[]");
    }

    fn facet_with_ranges(ranges: &[(i64, i64)]) -> Facet {
        let mut f = Facet::new("x", 0);
        for (i, (lo, hi)) in ranges.iter().enumerate() {
            f.facet_range_map.insert(*hi, RangeSpec { label: i.to_string(), lower: *lo });
        }
        f
    }

    #[test]
    fn ranges_hold_their_lower_bound_not_their_upper() {
        let f = facet_with_ranges(&[(0, 40), (40, 100)]);
        assert_eq!(f.get_range(0), Some(40));
        assert_eq!(f.get_range(39), Some(40));
        assert_eq!(f.get_range(40), Some(100));
        assert_eq!(f.get_range(99), Some(100));
        assert_eq!(f.get_range(100), None);
        assert_eq!(f.get_range(-1), None);
    }

    #[test]
    fn open_ranges() {
        let f = facet_with_ranges(&[(i64::MIN, 10), (10, i64::MAX)]);
        assert_eq!(f.get_range(-5), Some(10));
        assert_eq!(f.get_range(10), Some(i64::MAX));
        assert_eq!(f.get_range(i64::MAX - 1), Some(i64::MAX));
    }

    #[test]
    fn parent_is_the_object_holding_the_value() {
        let doc = json!({"value": [{"color": "red", "r": 255}, {"color": "blue", "r": 0}]});
        let m = doc.as_object().unwrap();
        assert_eq!(facet_parent("value.color", m, "blue"), json!({"color": "blue", "r": 0}));
        assert_eq!(facet_parent("value.color", m, "green"), Value::Null);
    }
}
