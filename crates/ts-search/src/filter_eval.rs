//! Evaluation of a parsed `filter_by` tree against a collection's index, giving the matching sequence ids.
//! Port of v31 `filter_result_iterator_t::init` / `compute_iterators` (src/filter_result_iterator.cpp:1137, 3203)
//! and the position checks in src/posting_list.cpp (`get_exact_matches` :1282, `get_prefix_matches` :1130,
//! `get_phrase_matches` :1792). Results are sets; an `&&` checks each operand only on what the more selective
//! ones left, as v31's lazy iterators do.

use crate::positions;
use crate::refs::{Refs, and_references, or_references};
use roaring::RoaringBitmap;
use std::collections::{BTreeSet, HashMap};
use ts_index::geo::GeoBox;
use ts_index::{Index, Postings, float_to_int64};
use ts_query::filter::{Filter, FilterNode, FilterNodeKind, FilterOperator, NumComparator, SchemaView};
use ts_schema::{ApiError, ApiResult};
use ts_text::{Tokenizer, TokenizerOptions};

/// A filter's result: the matching ids, and for those a join matched, the related documents of each joined
/// collection (v31 `filter_result_t`'s `docs` and `coll_to_references`).
#[derive(Debug, Clone, Default)]
pub struct FilterOut {
    pub ids: RoaringBitmap,
    /// Only results with references are present.
    pub refs: HashMap<u32, Refs>,
    /// For a result an `||` matched both through a join and without needing it: the joined collections whose
    /// references do not constrain it (`or`); an `&&` then takes the other side's references for them instead of
    /// intersecting (`and`). Deviation (v31 issue #2145): v31 keeps the joined side's references, so
    /// `(id:=D1 || $uda(user_id:=b)) && $uda(user_id:=a)` intersected user b's rows with user a's and dropped D1,
    /// which `id:=D1` and an `a` row both match. `$C(x) && $C(y)` still needs one `C` document matching both, as in v31.
    pub free: HashMap<u32, BTreeSet<String>>,
}

impl FilterOut {
    pub fn from_ids(ids: RoaringBitmap) -> Self {
        Self { ids, refs: HashMap::new(), free: HashMap::new() }
    }

    /// Keeps the results in `w`.
    fn restrict(mut self, w: Option<&RoaringBitmap>) -> Self {
        if let Some(w) = w {
            self.ids &= w;
            if !self.refs.is_empty() {
                self.refs.retain(|id, _| w.contains(*id));
            }
            if !self.free.is_empty() {
                self.free.retain(|id, _| w.contains(*id));
            }
        }
        self
    }

    /// v31 `filter_result_t::and_filter_results`: results of both, their references and-ed (a result whose
    /// references to one collection do not intersect is dropped).
    pub fn and(mut self, other: FilterOut) -> Self {
        self.ids &= &other.ids;
        if self.refs.is_empty() && other.refs.is_empty() {
            return self;
        }
        let mut refs: HashMap<u32, Refs> = HashMap::new();
        let mut free: HashMap<u32, BTreeSet<String>> = HashMap::new();
        let mut dropped: Vec<u32> = Vec::new();
        let ids: Vec<u32> =
            self.refs.keys().chain(other.refs.keys()).copied().filter(|id| self.ids.contains(*id)).collect();
        let none = BTreeSet::new();
        for id in ids {
            if refs.contains_key(&id) || dropped.contains(&id) {
                continue;
            }
            let empty = Refs::new();
            let (a, b) = (self.refs.get(&id).unwrap_or(&empty), other.refs.get(&id).unwrap_or(&empty));
            let (fa, fb) = (self.free.get(&id).unwrap_or(&none), other.free.get(&id).unwrap_or(&none));
            let mut kept_free: BTreeSet<String> = BTreeSet::new();
            let r = if fa.is_empty() && fb.is_empty() {
                and_references(a, b)
            } else {
                // A collection one side does not need: the other side's references; both: the two merged, still free.
                let (mut a2, mut b2) = (a.clone(), b.clone());
                let mut merged: Vec<(String, crate::refs::RefResult)> = Vec::new();
                for name in a.keys().chain(b.keys()) {
                    let (in_a, in_b) = (a.contains_key(name), b.contains_key(name));
                    let (free_a, free_b) = (!in_a || fa.contains(name), !in_b || fb.contains(name));
                    if free_a && free_b {
                        kept_free.insert(name.clone());
                    }
                    if !(in_a && in_b) {
                        continue;
                    }
                    if free_a && free_b {
                        let one = |n: &str, r: &Refs| Refs::from([(n.to_string(), r[n].clone())]);
                        let u = or_references(&one(name, a), &one(name, b));
                        merged.push((name.clone(), u[name.as_str()].clone()));
                        a2.remove(name);
                        b2.remove(name);
                    } else if free_a {
                        a2.remove(name);
                    } else if free_b {
                        b2.remove(name);
                    }
                }
                and_references(&a2, &b2).map(|mut r| {
                    r.extend(merged);
                    r
                })
            };
            match r {
                Some(r) => {
                    kept_free.retain(|n| r.contains_key(n));
                    if !kept_free.is_empty() {
                        free.insert(id, kept_free);
                    }
                    if !r.is_empty() {
                        refs.insert(id, r);
                    }
                }
                None => dropped.push(id),
            }
        }
        for id in dropped {
            self.ids.remove(id);
        }
        self.refs = refs;
        self.free = free;
        self
    }

    /// v31 `filter_result_t::or_filter_results`: results of either, references of a result in both merged.
    pub fn or(mut self, other: FilterOut) -> Self {
        // A result of both sides that one side matched without a joined collection's references (no references for it
        // there, or already free there): free for that collection (see `free`).
        let mut free: HashMap<u32, BTreeSet<String>> = HashMap::new();
        let none = BTreeSet::new();
        let empty = Refs::new();
        let candidates: BTreeSet<u32> = self.refs.keys().chain(other.refs.keys()).copied().collect();
        for id in candidates {
            let (in_a, in_b) = (self.ids.contains(id), other.ids.contains(id));
            let (a, b) = (self.refs.get(&id).unwrap_or(&empty), other.refs.get(&id).unwrap_or(&empty));
            let (fa, fb) = (self.free.get(&id).unwrap_or(&none), other.free.get(&id).unwrap_or(&none));
            let set: BTreeSet<String> = a
                .keys()
                .chain(b.keys())
                .filter(|n| match (in_a, in_b) {
                    (true, true) => !a.contains_key(*n) || fa.contains(*n) || !b.contains_key(*n) || fb.contains(*n),
                    (true, false) => fa.contains(*n),
                    (false, true) => fb.contains(*n),
                    (false, false) => false,
                })
                .cloned()
                .collect();
            if !set.is_empty() {
                free.insert(id, set);
            }
        }
        self.free = free;
        self.ids |= &other.ids;
        for (id, rb) in other.refs {
            match self.refs.get(&id) {
                Some(ra) => {
                    let merged = or_references(ra, &rb);
                    self.refs.insert(id, merged);
                }
                None => {
                    self.refs.insert(id, rb);
                }
            }
        }
        self
    }
}

/// Cross-collection pieces of evaluation (joins).
pub trait JoinContext {
    /// `$Collection(inner)`: ids in this collection whose reference to `ref_collection` points at a document
    /// matching `inner` there (v31 `do_filtering_with_reference_ids`, or `get_reference_filter_ids` for the
    /// referenced-in direction), each with its related documents of `ref_collection`. `negate` is
    /// `!$Collection(...)`. Only the documents in `within` (all when None) are worked out: the rest of an `&&`
    /// keeps only those, and a join of every document of a large collection costs seconds.
    fn reference_filter(
        &self,
        ref_collection: &str,
        inner: &str,
        negate: bool,
        within: Option<&RoaringBitmap>,
    ) -> ApiResult<FilterOut>;
    /// The stored document of `seq_id` in this collection (object filters check its array elements).
    fn document(&self, _seq_id: u32) -> Option<serde_json::Map<String, serde_json::Value>> {
        None
    }

    /// This collection's field referencing `ref_collection` (v31 `get_referenced_in_field`), if any.
    fn reference_field_to(&self, _ref_collection: &str) -> Option<String> {
        None
    }

    /// The name of the collection `name` refers to (through an alias).
    fn canonical_name(&self, name: &str) -> Option<String> {
        Some(name.to_string())
    }
}

/// No joins available (filters on a collection without references, or reference resolution itself).
pub struct NoJoins;

impl JoinContext for NoJoins {
    fn reference_filter(
        &self,
        ref_collection: &str,
        _inner: &str,
        _negate: bool,
        _within: Option<&RoaringBitmap>,
    ) -> ApiResult<FilterOut> {
        Err(ApiError::bad_request(format!("Failed to join on `{ref_collection}`: No reference field found.")))
    }
}

pub struct EvalContext<'a> {
    pub index: &'a Index,
    pub schema: &'a dyn SchemaView,
    /// Collection-level `symbols_to_index` / `token_separators`.
    pub symbols: &'a [u8],
    pub separators: &'a [u8],
    pub join: &'a dyn JoinContext,
    pub validate_field_names: bool,
    /// `max_filter_by_candidates`: the terms a prefix filter value (`field: abc*`) expands to.
    pub max_filter_by_candidates: usize,
    /// The search's time budget (`search_cutoff_ms`), for the walks of text expressions (`field:(…)`); None outside a
    /// search.
    pub budget: Option<&'a crate::budget::Budget>,
}

/// Evaluates the tree; `Ok` with the matching ids, or the first error v31 would report.
///
/// Like v31's iterators (`filter_result_iterator_t`), an `&&` does not compute each side over the whole
/// collection: its operands are taken from the most selective (estimated) to the least, and each one is only
/// checked on the documents the ones before it left (`evaluate_in`). The result is the same set.
pub fn evaluate(node: &FilterNode, c: &EvalContext<'_>) -> ApiResult<RoaringBitmap> {
    Ok(evaluate_with_refs(node, c)?.ids)
}

/// `evaluate` with each result's join references.
pub fn evaluate_with_refs(node: &FilterNode, c: &EvalContext<'_>) -> ApiResult<FilterOut> {
    // v31 builds every leaf's iterator before iterating, so a leaf's error is reported even when the result
    // is decided before reaching it: the leaves are checked in tree order first.
    validate(node, c)?;
    evaluate_in(node, c, None)
}

/// `evaluate_with_refs` among `within` only: the whole result within `within` (each operator and leaf restricts to
/// its candidates), with the same errors.
pub fn evaluate_within(node: &FilterNode, c: &EvalContext<'_>, within: &RoaringBitmap) -> ApiResult<FilterOut> {
    validate(node, c)?;
    evaluate_in(node, c, Some(within))
}

/// Whether the tree joins another collection (`$Coll(…)`).
pub fn joins_another(node: &FilterNode) -> bool {
    has_join(node)
}

/// Whether every leaf compares an indexed number or bool of this collection (no join, object filter, `id`,
/// string, geo): the leaves whose result among candidates is their whole result among them, so
/// `evaluate_within` is the whole filter within them. (A prefix filter picks its candidate terms among the
/// documents it is given, #2699: not so.)
pub fn numeric_only(node: &FilterNode, c: &EvalContext<'_>) -> bool {
    if node.is_object_filter_root {
        return false;
    }
    match &node.kind {
        FilterNodeKind::Operator { left, right, .. } => numeric_only(left, c) && numeric_only(right, c),
        FilterNodeKind::Filter(f) => {
            f.referenced_collection_name.is_empty()
                && !f.is_ignored_filter
                && c.schema
                    .field(&f.field_name)
                    .is_some_and(|fd| fd.index && (fd.is_integer() || fd.is_float() || fd.is_bool()))
        }
    }
}

/// Whether no leaf's result depends on the documents it is given: no join, object filter, `id`, prefix value (it
/// picks its candidate terms among them, #2699) or text expression. Its result among candidates is then its whole
/// result among them, so `evaluate_within` needs to read only those.
pub fn candidate_independent(node: &FilterNode, c: &EvalContext<'_>) -> bool {
    if node.is_object_filter_root {
        return false;
    }
    match &node.kind {
        FilterNodeKind::Operator { left, right, .. } => {
            candidate_independent(left, c) && candidate_independent(right, c)
        }
        FilterNodeKind::Filter(f) => {
            f.referenced_collection_name.is_empty()
                && !f.is_ignored_filter
                && !f.expression
                && f.field_name != "id"
                && c.schema.field(&f.field_name).is_some_and(|fd| {
                    fd.index
                        && (fd.is_integer()
                            || fd.is_float()
                            || fd.is_bool()
                            || (fd.is_string() && !f.values.iter().any(|v| v.ends_with('*'))))
                })
        }
    }
}

fn validate(node: &FilterNode, c: &EvalContext<'_>) -> ApiResult<()> {
    match &node.kind {
        FilterNodeKind::Operator { left, right, .. } => {
            validate(left, c)?;
            validate(right, c)
        }
        // A join's errors come from evaluating it (it is always evaluated, see `evaluate_in`).
        FilterNodeKind::Filter(f) if !f.referenced_collection_name.is_empty() => Ok(()),
        FilterNodeKind::Filter(f) => evaluate_leaf(f, c, Some(&RoaringBitmap::new())).map(|_| ()),
    }
}

/// One leaf among `within`, with a join's references.
fn evaluate_leaf_out(f: &Filter, c: &EvalContext<'_>, within: Option<&RoaringBitmap>) -> ApiResult<FilterOut> {
    if !f.is_ignored_filter && !f.referenced_collection_name.is_empty() {
        return Ok(c
            .join
            .reference_filter(&f.referenced_collection_name, &f.field_name, f.is_negate_join, within)?
            .restrict(within));
    }
    Ok(FilterOut::from_ids(evaluate_leaf(f, c, within)?))
}

/// The operands of a chain of `&&` (an object filter `field.{…}` stays whole: its check applies to its result).
fn and_children<'n>(node: &'n FilterNode, out: &mut Vec<&'n FilterNode>) {
    match &node.kind {
        FilterNodeKind::Operator { op: FilterOperator::And, left, right } => {
            for k in [left.as_ref(), right.as_ref()] {
                if !k.is_object_filter_root
                    && matches!(k.kind, FilterNodeKind::Operator { op: FilterOperator::And, .. })
                {
                    and_children(k, out);
                } else {
                    out.push(k);
                }
            }
        }
        _ => out.push(node),
    }
}

fn has_join(node: &FilterNode) -> bool {
    match &node.kind {
        FilterNodeKind::Operator { left, right, .. } => has_join(left) || has_join(right),
        FilterNodeKind::Filter(f) => !f.referenced_collection_name.is_empty(),
    }
}

/// The documents of `node` among `within` (all when `None`), with their join references.
fn evaluate_in(node: &FilterNode, c: &EvalContext<'_>, within: Option<&RoaringBitmap>) -> ApiResult<FilterOut> {
    let out = match &node.kind {
        FilterNodeKind::Operator { op: FilterOperator::Or, left, right } => {
            evaluate_in(left, c, within)?.or(evaluate_in(right, c, within)?)
        }
        FilterNodeKind::Operator { op: FilterOperator::And, .. } => {
            let mut kids = Vec::new();
            and_children(node, &mut kids);
            let mut ranked: Vec<(u64, usize, &FilterNode)> =
                kids.iter().enumerate().map(|(i, k)| (estimate(k, c), i, *k)).collect();
            ranked.sort_by_key(|(e, i, _)| (*e, *i));
            let empty = RoaringBitmap::new();
            let mut acc: Option<FilterOut> = within.map(|w| FilterOut::from_ids(w.clone()));
            for (_, _, k) in ranked {
                if acc.as_ref().is_some_and(|a| a.ids.is_empty()) {
                    // A join is still run: its errors and the documents it joins do not depend on the rest.
                    if has_join(k) {
                        evaluate_in(k, c, Some(&empty))?;
                    }
                    continue;
                }
                let next = evaluate_in(k, c, acc.as_ref().map(|a| &a.ids))?;
                acc = Some(match acc {
                    Some(a) => a.and(next),
                    None => next,
                });
            }
            acc.unwrap_or_default()
        }
        FilterNodeKind::Filter(f) => evaluate_leaf_out(f, c, within)?,
    };
    // v31 checks an object filter's documents in its `&&` and `||` iterators only (filter_result_iterator.cpp:499,
    // 2489, 3288): a single clause `field.{x:=1}` is what the index finds, as `field.x:=1` (and a `!=` keeps its
    // whole-array meaning).
    Ok(if node.is_object_filter_root && matches!(node.kind, FilterNodeKind::Operator { .. }) {
        let ids = validate_object_filter(node, &out, c);
        out.restrict(Some(&ids))
    } else {
        out
    })
}

/// About how many documents `node` matches, to order the operands of an `&&` (v31 orders by
/// `approx_filter_ids_length`). Unknown sizes (ranges, prefixes, negations) count as the whole collection.
pub fn estimate(node: &FilterNode, c: &EvalContext<'_>) -> u64 {
    let n = c.index.seq_ids.len();
    match &node.kind {
        FilterNodeKind::Operator { op: FilterOperator::And, left, right } => estimate(left, c).min(estimate(right, c)),
        FilterNodeKind::Operator { op: FilterOperator::Or, left, right } => {
            estimate(left, c).saturating_add(estimate(right, c)).min(n)
        }
        // A text expression ranks past the whole collection (`estimate_leaf`).
        FilterNodeKind::Filter(f) => estimate_leaf(f, c).min(n.saturating_add(1)),
    }
}

fn estimate_leaf(f: &Filter, c: &EvalContext<'_>) -> u64 {
    let n = c.index.seq_ids.len();
    if f.is_ignored_filter {
        return 0;
    }
    // A join works out only the candidates left (`JoinContext::reference_filter`): after the operands known to be
    // selective, so `id:[…] && $Coll(id:*)` joins a few documents, not the collection (4.5 s at 7.7M documents).
    if !f.referenced_collection_name.is_empty() {
        return n;
    }
    // A text expression (`field:(…)`) walks positions: after every other operand, the unknown ones (ranges, joins)
    // too, so it walks only what they leave (`text:(a NEAR/3 b) && n:<500`: half the CPU).
    if f.expression {
        return n.saturating_add(1);
    }
    if f.apply_not_equals {
        return n;
    }
    if f.field_name == "id" {
        return if f.values.first().is_some_and(|v| v == "*") { n } else { f.values.len() as u64 };
    }
    if f.comparators.first() == Some(&NumComparator::Missing) {
        return c.index.missing.get(&f.field_name).map_or(0, RoaringBitmap::len);
    }
    let Some(field) = c.schema.field(&f.field_name).filter(|fd| fd.index) else { return 0 };
    if field.is_integer() || field.is_float() || field.is_bool() {
        let Some(num) = c.index.num.get(&field.name) else { return 0 };
        let mut total = 0u64;
        for (i, v) in f.values.iter().enumerate() {
            match f.comparators.get(i).copied().unwrap_or(NumComparator::Equals) {
                NumComparator::Equals | NumComparator::Contains => total += num.count(num_value(field, v)),
                _ => return n,
            }
        }
        return total;
    }
    if field.is_string() {
        let Some(tf) = c.index.text.get(&field.name) else { return 0 };
        let mut total = 0u64;
        for raw in &f.values {
            if raw.len() > 1 && raw.ends_with('*') {
                return n;
            }
            let tokens = tokenize(raw, field, c);
            total += tokens.iter().map(|t| tf.get(t.as_str()).map_or(0, |p| p.len() as u64)).min().unwrap_or(0);
        }
        return total;
    }
    n
}

/// A filter value as the numeric index keys it.
fn num_value(field: &ts_schema::Field, s: &str) -> i64 {
    if field.is_float() {
        float_to_int64(ts_json::cnum::atof(s) as f32)
    } else if field.is_bool() {
        i64::from(s == "1")
    } else {
        // v31 `std::stol`.
        ts_json::cnum::atoll(s)
    }
}

/// The numeric comparisons of `f` with their values parsed once, to check documents one by one (an `IN` list of
/// 80 values over 156k candidates parsed every value for every document: 276 ms).
struct NumCheck {
    /// The `=` values, sorted.
    equals: Vec<i64>,
    /// The other comparisons: the comparator, its value, and a range's end.
    others: Vec<(NumComparator, i64, i64)>,
}

impl NumCheck {
    fn new(f: &Filter, field: &ts_schema::Field) -> Self {
        let (mut equals, mut others) = (Vec::new(), Vec::new());
        let mut fi = 0;
        while fi < f.values.len() {
            let x = num_value(field, &f.values[fi]);
            match f.comparators.get(fi).copied().unwrap_or(NumComparator::Equals) {
                NumComparator::RangeInclusive if fi + 1 < f.values.len() => {
                    others.push((NumComparator::RangeInclusive, x, num_value(field, &f.values[fi + 1])));
                    fi += 1;
                }
                NumComparator::Equals | NumComparator::Contains => equals.push(x),
                cmp @ (NumComparator::NotEquals
                | NumComparator::GreaterThan
                | NumComparator::GreaterThanEquals
                | NumComparator::LessThan
                | NumComparator::LessThanEquals) => others.push((cmp, x, x)),
                // A range without its end, and the comparators numbers do not have, match nothing.
                _ => {}
            }
            fi += 1;
        }
        equals.sort_unstable();
        equals.dedup();
        Self { equals, others }
    }

    /// Whether a document's value `v` (None: no value) passes any of the comparisons.
    fn matches(&self, v: Option<i64>) -> bool {
        if v.is_some_and(|v| self.equals.binary_search(&v).is_ok()) {
            return true;
        }
        self.others.iter().any(|&(cmp, x, end)| match cmp {
            NumComparator::RangeInclusive => v.is_some_and(|v| v >= x && v <= end),
            NumComparator::NotEquals => v != Some(x),
            NumComparator::GreaterThan => v.is_some_and(|v| v > x),
            NumComparator::GreaterThanEquals => v.is_some_and(|v| v >= x),
            NumComparator::LessThan => v.is_some_and(|v| v < x),
            NumComparator::LessThanEquals => v.is_some_and(|v| v <= x),
            _ => false,
        })
    }
}

/// `within` keeps few enough documents to check them one by one instead of building the leaf's whole set.
fn check_each(within: Option<&RoaringBitmap>, c: &EvalContext<'_>) -> Option<RoaringBitmap> {
    let w = within?;
    (w.len() <= 4096 || w.len() * 8 <= c.index.seq_ids.len()).then(|| w.clone())
}

/// `ids` among `within`, or the rest of `within` for a negated filter (`!=`, `!$Coll(…)`): the leaf's result
/// restricted to the candidates.
fn restrict(ids: RoaringBitmap, within: Option<&RoaringBitmap>) -> RoaringBitmap {
    match within {
        Some(w) => ids & w,
        None => ids,
    }
}

/// A value as v31's object filter compares it (`fieldType`).
#[derive(Debug, Clone, PartialEq)]
enum ObjVal {
    Int(i64),
    Float(f32),
    Bool(bool),
    Str(String),
}

/// v31 `filter_result_iterator_t::validate_object_filter` (filter_result_iterator.cpp:3935, as fixed upstream in
/// 319f73ec for #3186): a document matched by `field.{…}` stays when one object the path `field` reaches satisfies
/// the whole subtree, checked on the stored values (`evaluate_object_filter_expression`).
fn validate_object_filter(node: &FilterNode, out: &FilterOut, c: &EvalContext<'_>) -> RoaringBitmap {
    let path: Vec<&str> = node.object_field_name.split('.').filter(|p| !p.is_empty()).collect();
    let Some((first, rest)) = path.split_first() else { return RoaringBitmap::new() };
    out.ids
        .iter()
        .filter(|seq_id| {
            let Some(doc) = c.join.document(*seq_id) else { return false };
            let matches = object_join_matches(&node.object_field_name, &doc, out.refs.get(seq_id), c);
            doc.get(*first).is_some_and(|v| nested_object_matches(v, rest, 0, node, c, &matches))
        })
        .collect()
}

/// v31 `match_nested_object_filter` (319f73ec): an array is gone through element by element without taking a
/// part of the path (the element's index is the object index joins are checked against), an object takes the next
/// part, and the object the path ends on is checked whole, so the clauses never match across two elements.
/// (Before the fix v31 walked the path through objects only, and `performances.startDate.{…}` with `performances`
/// an `object[]` found nothing.)
fn nested_object_matches(
    v: &serde_json::Value,
    path: &[&str],
    index: u32,
    node: &FilterNode,
    c: &EvalContext<'_>,
    joins: &HashMap<String, std::collections::HashSet<u32>>,
) -> bool {
    match v {
        serde_json::Value::Array(items) => {
            items.iter().enumerate().any(|(i, item)| nested_object_matches(item, path, i as u32, node, c, joins))
        }
        serde_json::Value::Object(o) => match path.split_first() {
            None => object_matches(v, node, &node.object_field_name, c, joins, index),
            Some((part, rest)) => {
                o.get(*part).is_some_and(|child| nested_object_matches(child, rest, index, node, c, joins))
            }
        },
        _ => false,
    }
}

/// v31 `build_object_join_matches` (filter_result_iterator.cpp:3654): per collection a join in the object
/// filter matched, the indexes of the array elements whose reference points at one of the documents it
/// matched for this result.
fn object_join_matches(
    object_field: &str,
    doc: &serde_json::Map<String, serde_json::Value>,
    refs: Option<&Refs>,
    c: &EvalContext<'_>,
) -> HashMap<String, std::collections::HashSet<u32>> {
    let mut out = HashMap::new();
    let Some(refs) = refs else { return out };
    let prefix = format!("{object_field}.");
    for (ref_name, r) in refs {
        if r.docs.is_empty() {
            continue;
        }
        let Some(field) = c.join.reference_field_to(ref_name) else { continue };
        if !field.starts_with(&prefix) {
            continue;
        }
        let helper = format!("{field}{}", ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX);
        let matched = |id: u64| r.docs.binary_search(&(id as u32)).is_ok();
        let mut idx = std::collections::HashSet::new();
        // v31 `add_matching_object_indexes_from_helper_field`: an object array's helper holds
        // `[object index, referenced seq_id]` pairs; a single object's, the seq_id (element 0).
        match doc.get(&helper) {
            Some(serde_json::Value::Number(n)) => {
                if n.as_u64().is_some_and(matched) {
                    idx.insert(0);
                }
            }
            Some(serde_json::Value::Array(values)) => {
                for v in values {
                    match v {
                        serde_json::Value::Array(p) if p.len() == 2 => {
                            if let (Some(i), Some(id)) = (p[0].as_u64(), p[1].as_u64())
                                && matched(id)
                            {
                                idx.insert(i as u32);
                            }
                        }
                        serde_json::Value::Number(n) if n.as_u64().is_some_and(matched) => {
                            idx.insert(0);
                        }
                        _ => {}
                    }
                }
            }
            _ => continue,
        }
        if !idx.is_empty() {
            out.insert(ref_name.clone(), idx);
        }
    }
    out
}

/// v31 `evaluate_object_filter_expression` (`validate_object_filter_helper` before 319f73ec) on one object.
fn object_matches(
    item: &serde_json::Value,
    node: &FilterNode,
    object_field: &str,
    c: &EvalContext<'_>,
    joins: &HashMap<String, std::collections::HashSet<u32>>,
    index: u32,
) -> bool {
    let f = match &node.kind {
        FilterNodeKind::Operator { op: FilterOperator::And, left, right } => {
            return object_matches(item, left, object_field, c, joins, index)
                && object_matches(item, right, object_field, c, joins, index);
        }
        FilterNodeKind::Operator { op: FilterOperator::Or, left, right } => {
            return object_matches(item, left, object_field, c, joins, index)
                || object_matches(item, right, object_field, c, joins, index);
        }
        FilterNodeKind::Filter(f) => f,
    };
    if !f.referenced_collection_name.is_empty() {
        // The element's own reference must point at a document the join matched.
        return c
            .join
            .canonical_name(&f.referenced_collection_name)
            .and_then(|n| joins.get(&n))
            .is_some_and(|s| s.contains(&index));
    }
    let path = f.field_name.strip_prefix(&format!("{object_field}.")).unwrap_or(&f.field_name);
    let mut doc = item;
    for part in path.split('.').filter(|p| !p.is_empty()) {
        match doc.get(part) {
            Some(v) => doc = v,
            None => return false,
        }
    }
    let Some(field) = c.schema.field(&f.field_name) else { return false };
    let symbols: Vec<u8> = if field.symbols_to_index.is_empty() {
        c.symbols.to_vec()
    } else {
        field.symbols_to_index.iter().filter(|x| x.is_ascii()).map(|x| *x as u8).collect()
    };
    let separators: Vec<u8> = if field.token_separators.is_empty() {
        c.separators.to_vec()
    } else {
        field.token_separators.iter().filter(|x| x.is_ascii()).map(|x| *x as u8).collect()
    };
    // The value's tokens from the normalizing tokenizer, joined by spaces (the value itself when it has none). v31 kept
    // the first token only, so `New York` matched `New Jersey` and `es-MX` matched `es-ES` (typesense#2991).
    let tokenized = |s: &str| -> String {
        let opts = TokenizerOptions {
            normalize: true,
            locale: &field.locale,
            symbols_to_index: &symbols,
            separators: &separators,
            stemmer: field.stemmer.get(),
            ..Default::default()
        };
        let tokens: Vec<String> = Tokenizer::new(s, opts).map_or_else(|_| Vec::new(), |t| t.map(|t| t.text).collect());
        if tokens.is_empty() { s.to_string() } else { tokens.join(" ") }
    };
    // How a string value of the filter compares (`:`): every token among the document's (the last as a prefix with a
    // trailing `*`), or with `*…*` the tokens as a run inside the document's.
    let mode: std::cell::Cell<(bool, bool)> = std::cell::Cell::new((false, false));
    let doc_value = |v: &serde_json::Value| -> Option<ObjVal> {
        if field.is_string() {
            v.as_str().map(|s| ObjVal::Str(tokenized(s)))
        } else if field.is_float() {
            v.as_f64().map(|x| ObjVal::Float(x as f32))
        } else if field.is_bool() {
            v.as_bool().map(ObjVal::Bool)
        } else {
            v.as_i64().or_else(|| v.as_f64().map(|x| x as i64)).map(ObjVal::Int)
        }
    };
    let value_matches = |d: &ObjVal, fv: &ObjVal, cmp: NumComparator| -> bool {
        use NumComparator::*;
        match (cmp, d, fv) {
            (Equals, _, _) => d == fv,
            (NotEquals, _, _) => d != fv,
            (Contains, ObjVal::Str(a), ObjVal::Str(b)) => {
                let (prefix, infix) = mode.get();
                if infix {
                    return a.contains(b.as_str());
                }
                let n = b.split(' ').count();
                b.split(' ')
                    .enumerate()
                    .all(|(k, t)| a.split(' ').any(|d| if prefix && k + 1 == n { d.starts_with(t) } else { d == t }))
            }
            (LessThan, ObjVal::Int(a), ObjVal::Int(b)) => a < b,
            (LessThan, ObjVal::Float(a), ObjVal::Float(b)) => a < b,
            (LessThanEquals, ObjVal::Int(a), ObjVal::Int(b)) => a <= b,
            (LessThanEquals, ObjVal::Float(a), ObjVal::Float(b)) => a <= b,
            (GreaterThan, ObjVal::Int(a), ObjVal::Int(b)) => a > b,
            (GreaterThan, ObjVal::Float(a), ObjVal::Float(b)) => a > b,
            (GreaterThanEquals, ObjVal::Int(a), ObjVal::Int(b)) => a >= b,
            (GreaterThanEquals, ObjVal::Float(a), ObjVal::Float(b)) => a >= b,
            _ => false,
        }
    };
    let values_of = |v: &serde_json::Value| -> Vec<Option<ObjVal>> {
        match v {
            serde_json::Value::Array(a) => a.iter().map(doc_value).collect(),
            other => vec![doc_value(other)],
        }
    };
    let doc_matches = |fv: &ObjVal, cmp: NumComparator| -> bool {
        let vals = values_of(doc);
        if doc.is_array() && cmp == NumComparator::NotEquals {
            return !vals.iter().flatten().any(|d| value_matches(d, fv, NumComparator::Equals));
        }
        vals.iter().flatten().any(|d| value_matches(d, fv, cmp))
    };
    let mut match_found = false;
    let mut i = 0;
    while i < f.values.len() && !match_found {
        let mut val = f.values[i].clone();
        let comparator = if f.comparators.len() < f.values.len() && field.is_string() {
            f.comparators.first().copied().unwrap_or(NumComparator::Contains)
        } else {
            f.comparators.get(i).copied().unwrap_or(NumComparator::Contains)
        };
        let effective = if f.apply_not_equals && comparator == NumComparator::NotEquals {
            NumComparator::Equals
        } else {
            comparator
        };
        let filter_val = if field.is_string() {
            let infix =
                val.len() > 2 && val.starts_with('*') && val.ends_with('*') && comparator == NumComparator::Contains;
            let prefix = !infix && val.ends_with('*') && comparator == NumComparator::Contains;
            mode.set((prefix, infix));
            if infix {
                val = val[1..val.len() - 1].to_string();
            } else if prefix {
                val.pop();
            }
            ObjVal::Str(tokenized(&val))
        } else if field.is_float() {
            ObjVal::Float(ts_json::cnum::stof(&val))
        } else if field.is_bool() {
            ObjVal::Bool(val == "1")
        } else {
            ObjVal::Int(ts_json::cnum::atoll(&val))
        };
        if effective == NumComparator::RangeInclusive {
            i += 1;
            let end = f.values.get(i).cloned().unwrap_or_default();
            let end_val = match filter_val {
                ObjVal::Float(_) => ObjVal::Float(ts_json::cnum::stof(&end)),
                _ => ObjVal::Int(ts_json::cnum::atoll(&end)),
            };
            match_found = values_of(doc).iter().flatten().any(|d| {
                value_matches(d, &filter_val, NumComparator::GreaterThanEquals)
                    && value_matches(d, &end_val, NumComparator::LessThanEquals)
            });
        } else {
            match_found = doc_matches(&filter_val, effective);
        }
        i += 1;
    }
    if f.apply_not_equals { !match_found } else { match_found }
}

fn complement(c: &EvalContext<'_>, ids: RoaringBitmap) -> RoaringBitmap {
    &c.index.seq_ids - &ids
}

/// One leaf's documents among `within` (all when `None`).
/// `field:(expression)` (not in v31): the documents whose `field` matches the text expression (`crate::boolean`,
/// `boolean_query`'s syntax on this one field) among `within`; `field:!=(…)`, those it does not match. Its walks over
/// positions read only `within` (an `&&` evaluates it after the operands known to be more selective:
/// `estimate_leaf`) and stop with the search's time budget.
fn expression_leaf(f: &Filter, c: &EvalContext<'_>, within: Option<&RoaringBitmap>) -> ApiResult<RoaringBitmap> {
    let err = |e: String| ApiError::bad_request(format!("Error with filter field `{}`: {e}.", f.field_name));
    let query = f.values.first().map_or("", String::as_str);
    let node = ts_query::boolean::parse(query, &|name: &str| name == crate::boolean::INGRESS)
        .map_err(|e| err(e.to_string()))?;
    let Some(fd) = c.schema.field(&f.field_name) else { return Err(err("not a field of the schema".into())) };
    let universe = |ids: RoaringBitmap| -> RoaringBitmap {
        match within {
            Some(w) => w - ids,
            None => &c.index.seq_ids - ids,
        }
    };
    if within.is_some_and(RoaringBitmap::is_empty) {
        return Ok(RoaringBitmap::new());
    }
    let own = |v: &[char]| -> Vec<u8> { v.iter().filter(|c| c.is_ascii()).map(|c| *c as u8).collect() };
    let field = crate::boolean::BoolField {
        name: fd.name.clone(),
        is_array: fd.is_array(),
        locale: fd.locale.clone(),
        symbols: if fd.symbols_to_index.is_empty() { c.symbols.to_vec() } else { own(&fd.symbols_to_index) },
        separators: if fd.token_separators.is_empty() { c.separators.to_vec() } else { own(&fd.token_separators) },
        stemmer: fd.stemmer.get(),
        case_sensitive: fd.case_sensitive,
        ingress: fd.ingress,
    };
    let mut eval = crate::boolean::BoolEval::new(c.index, vec![field], vec![0], None, node);
    if let Some(b) = c.budget {
        eval.set_budget(b);
    }
    if let Some(w) = within {
        eval.set_within(w);
    }
    let ids = restrict(eval.docs().map_err(err)?, within);
    Ok(if f.apply_not_equals { universe(ids) } else { ids })
}

fn evaluate_leaf(f: &Filter, c: &EvalContext<'_>, within: Option<&RoaringBitmap>) -> ApiResult<RoaringBitmap> {
    if f.expression {
        return expression_leaf(f, c, within);
    }
    if f.is_ignored_filter {
        return Ok(RoaringBitmap::new());
    }
    if !f.referenced_collection_name.is_empty() {
        return Ok(c
            .join
            .reference_filter(&f.referenced_collection_name, &f.field_name, f.is_negate_join, within)?
            .restrict(within)
            .ids);
    }
    if f.field_name == "id" {
        if f.values.first().is_some_and(|v| v == "*") {
            return Ok(if f.apply_not_equals {
                RoaringBitmap::new()
            } else {
                restrict(c.index.seq_ids.clone(), within)
            });
        }
        let mut ids: RoaringBitmap = f.values.iter().filter_map(|v| v.parse::<u32>().ok()).collect();
        if f.apply_not_equals {
            ids = complement(c, ids);
        }
        return Ok(restrict(ids, within));
    }
    if f.comparators.first() == Some(&NumComparator::Missing) {
        let missing = c.index.missing.get(&f.field_name).cloned().unwrap_or_default();
        return Ok(restrict(if f.apply_not_equals { complement(c, missing) } else { missing }, within));
    }
    let Some(field) = c.schema.field(&f.field_name).filter(|fd| fd.index) else {
        if !c.validate_field_names {
            return Ok(RoaringBitmap::new());
        }
        return Err(ApiError::bad_request(format!("Cannot filter on non-indexed field `{}`.", f.field_name)));
    };
    if field.is_integer() || field.is_float() || field.is_bool() {
        if within.is_some_and(RoaringBitmap::is_empty) {
            return Ok(RoaringBitmap::new());
        }
        // Few candidates and one value per document: read each candidate's value from the sort column.
        if !field.is_array()
            && let Some(col) = c.index.sort.get(&field.name)
            && let Some(w) = check_each(within, c)
        {
            let check = NumCheck::new(f, field);
            let hit: RoaringBitmap = w.iter().filter(|id| check.matches(col.get(*id))).collect();
            return Ok(if f.apply_not_equals { &w - &hit } else { hit });
        }
        let empty = Default::default();
        let num = c.index.num.get(&field.name).unwrap_or(&empty);
        let parse = |s: &str| -> i64 { num_value(field, s) };
        let docs_eq = |v: i64| num.get(v);
        let range = |lo: std::ops::Bound<i64>, hi: std::ops::Bound<i64>| {
            if field.is_array() { num.range(lo, hi) } else { num.range_single_valued(lo, hi) }
        };
        use std::ops::Bound::*;
        let mut out = RoaringBitmap::new();
        let mut fi = 0;
        while fi < f.values.len() {
            let v = parse(&f.values[fi]);
            let cmp = f.comparators.get(fi).copied().unwrap_or(NumComparator::Equals);
            let part = match cmp {
                NumComparator::RangeInclusive if fi + 1 < f.values.len() => {
                    let end = parse(&f.values[fi + 1]);
                    fi += 1;
                    if end < v { RoaringBitmap::new() } else { range(Included(v), Included(end)) }
                }
                NumComparator::Equals | NumComparator::Contains => docs_eq(v),
                NumComparator::NotEquals => complement(c, docs_eq(v)),
                NumComparator::GreaterThan => range(Excluded(v), Unbounded),
                NumComparator::GreaterThanEquals => range(Included(v), Unbounded),
                NumComparator::LessThan => range(Unbounded, Excluded(v)),
                NumComparator::LessThanEquals => range(Unbounded, Included(v)),
                _ => RoaringBitmap::new(),
            };
            out |= part;
            fi += 1;
        }
        if f.apply_not_equals {
            out = complement(c, out);
        }
        return Ok(restrict(out, within));
    }
    if field.is_geopoint() {
        return geopoint_filter(f, field, c, within);
    }
    if field.is_geopolygon() {
        return geopolygon_filter(f, field, c, within);
    }
    if field.is_string() {
        return string_filter(f, field, c, within);
    }
    Ok(RoaringBitmap::new())
}

fn tokenize(value: &str, field: &ts_schema::Field, c: &EvalContext<'_>) -> Vec<String> {
    let symbols: Vec<u8> = if field.symbols_to_index.is_empty() {
        c.symbols.to_vec()
    } else {
        field.symbols_to_index.iter().map(|x| *x as u8).collect()
    };
    let seps: Vec<u8> = if field.token_separators.is_empty() {
        c.separators.to_vec()
    } else {
        field.token_separators.iter().map(|x| *x as u8).collect()
    };
    // v31 tokenizes a string filter's value with the field's stemmer (filter_result_iterator.cpp:2030).
    let opts = TokenizerOptions {
        locale: &field.locale,
        symbols_to_index: &symbols,
        separators: &seps,
        stemmer: field.stemmer.get(),
        ..Default::default()
    };
    let Ok(tok) = Tokenizer::new(value, opts) else { return Vec::new() };
    tok.map(|t| {
        let max = field.truncate_len as usize;
        if max > 0 && t.text.len() > max {
            String::from_utf8_lossy(&t.text.as_bytes()[..max]).into_owned()
        } else {
            t.text
        }
    })
    .collect()
}

/// The term lists a prefix filter value tries (filter_result_iterator.cpp:2104): v31 runs the keyword search on
/// the field alone (weight 1, no typos, the last token prefix-searched, `MAX_SCORE` order, typos off for
/// alphanumeric tokens) with `max_candidates = max_filter_by_candidates`, and takes every token combination it
/// searched. Deviation (v31 issue #2699): the candidates are chosen among the documents the rest of an `&&` left
/// (`within`); v31 chose them among all, so `fl_adep:EH* && fl_atype:=SC7` found none of the matching documents
/// whenever their terms were not among the few picked.
fn prefix_candidates(
    tokens: &[String],
    field: &ts_schema::Field,
    c: &EvalContext<'_>,
    within: Option<&RoaringBitmap>,
) -> Vec<Vec<String>> {
    use crate::text::{QToken, SearchField, TextOptions, TextSearch, TokenOrder};
    let fields = [SearchField {
        name: field.name.clone(),
        str_name: field.name.clone(),
        weight: 1,
        num_typos: 0,
        prefix: true,
        is_array: field.is_array(),
        locale: field.locale.clone(),
        infix: ts_query::params::Enable::Off,
        infix_index: false,
    }];
    let opts = TextOptions {
        match_type: ts_query::params::TextMatchType::MaxScore,
        prioritize_exact_match: false,
        prioritize_token_position: false,
        prioritize_num_matching_fields: false,
        token_order: TokenOrder::MaxScore,
        typo_tokens_threshold: 0,
        drop_tokens_threshold: 0,
        drop_tokens_mode: ts_query::params::DropTokensParam {
            mode: ts_query::params::DropTokensMode::RightToLeft,
            token_limit: 1000,
        },
        max_candidates: c.max_filter_by_candidates,
        min_len_1typo: 0,
        min_len_2typo: 0,
        exhaustive_search: false,
        enable_typos_for_numerical_tokens: true,
        enable_typos_for_alpha_numerical_tokens: false,
        split_join_tokens: ts_query::params::Enable::Off,
        max_extra_prefix: i16::MAX as usize,
        max_extra_suffix: i16::MAX as usize,
        stopwords: None,
    };
    let last = tokens.len() - 1;
    let qtokens: Vec<QToken> = tokens
        .iter()
        .enumerate()
        .map(|(i, t)| QToken {
            position: i,
            value: t.clone(),
            is_prefix_searched: i == last,
            root_len: t.len(),
            num_typos: 0,
        })
        .collect();
    let excluded = RoaringBitmap::new();
    let mut ts = TextSearch::new(c.index, &fields, within, &excluded, &opts, |seq_id, _| crate::rank::Scored {
        scores: [0; 3],
        seq_id,
        match_score_index: -1,
    });
    // Only the tokens searched are wanted, not the documents (scoring and keeping each was most of
    // `meta.author:Author*` over 100k documents).
    ts.searched_only = true;
    ts.run(&qtokens);
    ts.results.searched_query_tokens
}

/// String filter (filter_result_iterator.cpp:1995 + compute_iterators :3446).
fn string_filter(
    f: &Filter,
    field: &ts_schema::Field,
    c: &EvalContext<'_>,
    within: Option<&RoaringBitmap>,
) -> ApiResult<RoaringBitmap> {
    let Some(tf) = c.index.text.get(&field.name) else { return Ok(RoaringBitmap::new()) };
    let cmp0 = f.comparators.first().copied().unwrap_or(NumComparator::Contains);
    let is_array = field.is_array();
    let mut out = RoaringBitmap::new();
    for (vi, raw) in f.values.iter().enumerate() {
        // Each value with its own comparator (upstream 816078a9, #3187): in `[paris, "new york"]` the phrase is a
        // phrase and `paris` an exact match; v31 rc25 applied the first value's comparator to all of them.
        let cmp = if f.comparators.len() == 1 { cmp0 } else { f.comparators.get(vi).copied().unwrap_or(cmp0) };
        let is_infix = raw.len() > 2 && raw.starts_with('*') && raw.ends_with('*');
        let is_prefix = !is_infix && raw.len() > 1 && raw.ends_with('*');
        let value: &str = if is_infix {
            if !field.infix {
                return Err(ApiError::bad_request(format!(
                    "Error with filter field `{}`: Infix filtering requires the field to have `infix: true` in the schema.",
                    field.name
                )));
            }
            &raw[1..raw.len() - 1]
        } else if is_prefix {
            &raw[..raw.len() - 1]
        } else {
            raw
        };
        let tokens = tokenize(value, field, c);
        if tokens.is_empty() {
            return Err(ApiError::bad_request(format!(
                "Error with filter field `{}`: Filter value cannot be empty.",
                field.name
            )));
        }
        if is_infix && tokens.len() != 1 {
            return Err(ApiError::bad_request(format!(
                "Error with filter field `{}`: Infix filter value must be a single token. To match multiple substrings use separate conditions, e.g. `field:*foo* && field:*bar*`.",
                field.name
            )));
        }
        // No candidates left: the checks above are all a leaf reports.
        if within.is_some_and(RoaringBitmap::is_empty) {
            continue;
        }
        // Sets of term lists to try; the tokens of one list are ANDed, the lists are ORed.
        let mut candidates: Vec<Vec<String>> = Vec::new();
        if is_infix {
            let mut walk = tf.walk("");
            while let Some(term) = walk.next_term() {
                if term.contains(tokens[0].as_str()) {
                    candidates.push(vec![term.to_string()]);
                }
            }
        } else if is_prefix {
            candidates = prefix_candidates(&tokens, field, c, within);
        } else {
            candidates.push(tokens);
        }
        // Only `:=`, `!=` and a phrase look at the tokens' positions; `:` needs the documents holding every token.
        let needs_offsets =
            matches!(cmp, NumComparator::Equals | NumComparator::NotEquals | NumComparator::ContainsPhrase);
        for cand in candidates {
            let lists: Option<Vec<Postings<'_>>> = cand.iter().map(|t| tf.get(t.as_str())).collect();
            let Some(lists) = lists else { continue };
            // The documents holding every token (ascending), kept when their offsets match the comparator.
            let mut ids: Vec<u32> = Vec::new();
            if !needs_offsets {
                ts_index::postings::for_each_common_id_in(&lists, within, |id| ids.push(id));
                out |= RoaringBitmap::from_sorted_iter(ids).expect("ascending ids");
                continue;
            }
            ts_index::postings::for_each_common_in(&lists, within, |id, offsets| {
                let keep = if is_prefix && matches!(cmp, NumComparator::Equals | NumComparator::NotEquals) {
                    positions::prefix_match(offsets, is_array)
                } else if cmp == NumComparator::ContainsPhrase {
                    positions::phrase_match(offsets)
                } else if matches!(cmp, NumComparator::Equals | NumComparator::NotEquals) && !is_prefix {
                    positions::exact_match(offsets, is_array)
                } else {
                    true
                };
                if keep {
                    ids.push(id);
                }
            });
            out |= RoaringBitmap::from_sorted_iter(ids).expect("ascending ids");
        }
    }
    if f.apply_not_equals {
        out = match within {
            Some(w) => w - &out,
            None => complement(c, out),
        };
    }
    Ok(out)
}

/// v31's geopoint filter (filter_result_iterator.cpp:1807): each value a circle (`lat, lng, distance, unit`)
/// or a polygon (`lat, lng, lat, lng, …`, closed or not); a document matches when one of its points is inside
/// one of them.
///
/// Deviation: always exact. v31 checks the points exactly only for regions under `exact_filter_radius` (10 km
/// by default); above it, it returns every document in the region's S2 covering cells (coarse cells, so
/// documents well outside the region match).
fn geopoint_filter(
    f: &Filter,
    field: &ts_schema::Field,
    c: &EvalContext<'_>,
    within: Option<&RoaringBitmap>,
) -> ApiResult<RoaringBitmap> {
    use ts_index::geo;
    enum Region {
        Cap(geo::Cap),
        Loop(geo::Loop),
    }
    let num = |s: &str| s.trim().parse::<f64>().unwrap_or(0.0);
    let mut regions = Vec::new();
    // Per region, a latitude range and a longitude (center, half width) in degrees, a margin wider than the region:
    // a point outside it is not in the region, found without the exact test (its sines and cosines were 80% of a
    // 50 km radius filter over 100k points).
    let mut boxes: Vec<GeoBox> = Vec::new();
    const MARGIN: f64 = 1e-6;
    for (fi, value) in f.values.iter().enumerate() {
        let parts: Vec<&str> = value.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
        let is_polygon = parts.last().is_some_and(|p| p.parse::<f64>().is_ok());
        if is_polygon {
            let n = parts.len() / 2;
            let mut vertices = Vec::with_capacity(n);
            for i in 0..n {
                let (lat, lon) = (num(parts[i * 2]), num(parts[i * 2 + 1]));
                if i + 1 == n && lat == num(parts[0]) && lon == num(parts[1]) {
                    break;
                }
                vertices.push(geo::from_degrees(lat, lon));
            }
            let mut l = geo::Loop::new(vertices);
            if let Some(e) = l.find_validation_error() {
                let at = if f.values.len() > 1 { format!(" at position {}", fi + 1) } else { String::new() };
                return Err(ApiError::bad_request(format!("Polygon{at} is invalid: {e}")));
            }
            l.normalize();
            regions.push(Region::Loop(l));
            // Edges are great-circle arcs: they keep within their ends' longitudes (under 180° apart) but can bulge
            // past their latitudes, so only the longitude is bounded, and only when the vertices span under 180°.
            let lngs: Vec<f64> = (0..n).map(|i| num(parts[i * 2 + 1])).collect();
            let (lo, hi) = lngs.iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
            let lng = (hi - lo < 179.0).then(|| ((lo + hi) / 2.0, (hi - lo) / 2.0 + MARGIN));
            boxes.push(((f64::MIN, f64::MAX), lng));
        } else if parts.len() >= 4 {
            // `std::stof` of the distance, then scaled as a double.
            let mut meters = f64::from(parts[2].parse::<f32>().unwrap_or(0.0));
            meters *= if parts[3] == "km" { 1000.0 } else { 1609.34 };
            let center = geo::from_degrees(num(parts[0]), num(parts[1]));
            let angle = meters / geo::EARTH_RADIUS_METERS;
            regions.push(Region::Cap(geo::Cap::new(center, angle)));
            let (lat, lng, deg) = (num(parts[0]), num(parts[1]), angle.to_degrees());
            let lat_range = (lat - deg - MARGIN, lat + deg + MARGIN);
            // A cap reaching a pole holds every longitude; else its half width is asin(sin r / cos lat).
            let lng_box =
                (lat_range.0 > -89.0 && lat_range.1 < 89.0 && angle < std::f64::consts::FRAC_PI_2).then(|| {
                    let half = (angle.sin() / lat.to_radians().cos()).min(1.0).asin().to_degrees();
                    (lng, half + MARGIN)
                });
            boxes.push((lat_range, lng_box));
        }
    }
    let mut out = RoaringBitmap::new();
    let Some(col) = c.index.geo.get(&field.name) else { return Ok(out) };
    // The documents with a point in a cell of the regions' boxes (v31 reads its `geo_range_index` over the regions'
    // S2 covering): all 100k documents read for 55 in a 50 km radius took as long as v31. Documents already
    // narrowed to a few are read as they are.
    let near;
    let candidates = match c.index.num.get(&geo::cells_field(&field.name)) {
        Some(cells) if within.is_none_or(|w| w.len().saturating_mul(16) >= c.index.seq_ids.len()) => {
            let mut b = RoaringBitmap::new();
            for (lo, hi) in geo::cell_ranges(&boxes) {
                b |= cells.range(std::ops::Bound::Included(lo), std::ops::Bound::Included(hi));
            }
            if let Some(w) = within {
                b &= w;
            }
            near = b;
            &near
        }
        _ => within.unwrap_or(&c.index.seq_ids),
    };
    let in_box = |b: &GeoBox, lat: f64, lng: f64| {
        lat >= b.0.0
            && lat <= b.0.1
            && b.1.is_none_or(|(center, half)| {
                let d = (lng - center).abs() % 360.0;
                d.min(360.0 - d) <= half
            })
    };
    let exact = |lat: f64, lng: f64| -> bool {
        let p = geo::from_degrees(lat, lng);
        regions.iter().zip(&boxes).any(|(r, b)| {
            in_box(b, lat, lng)
                && match r {
                    Region::Cap(cap) => cap.contains(&p),
                    Region::Loop(l) => l.contains(&p),
                }
        })
    };
    for seq in candidates {
        let inside = col.get(seq).iter().any(|packed| {
            let (lat, lng) = geo::unpack(*packed);
            // The boxes first, in a loop of their own: with the point's sines and cosines in the same closure, the
            // compiler computed them before the box test (they have no side effects), for every point.
            if !boxes.iter().any(|b| in_box(b, lat, lng)) {
                return false;
            }
            std::hint::black_box(exact)(lat, lng)
        });
        if inside {
            out.insert(seq);
        }
    }
    Ok(out)
}

/// v31's geopolygon filter (filter_result_iterator.cpp:1959): the documents whose polygon holds the point.
fn geopolygon_filter(
    f: &Filter,
    field: &ts_schema::Field,
    c: &EvalContext<'_>,
    within: Option<&RoaringBitmap>,
) -> ApiResult<RoaringBitmap> {
    let value = f.values.first().map_or("", String::as_str);
    let parts: Vec<&str> = value.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.len() != 2 {
        return Err(ApiError::bad_request(
            "Invalid params for searching geopolygon. Lattitude-Longitude coordinates are expected.",
        ));
    }
    let mut out = RoaringBitmap::new();
    if let Some(m) = c.index.geopolygons.get(&field.name) {
        let (hits, _) = m.find(parts[0].parse().unwrap_or(0.0), parts[1].parse().unwrap_or(0.0));
        out.extend(hits.into_iter().filter(|s| within.is_none_or(|w| w.contains(*s))));
    }
    Ok(out)
}
