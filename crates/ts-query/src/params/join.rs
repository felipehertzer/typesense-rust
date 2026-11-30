//! Reference includes and excludes, `$Coll(fields, strategy: merge) as alias`:
//! `Join::initialize_ref_include_exclude_fields_vec` (src/join.cpp:1150) with `get_reference_collection_names`
//! (:850), `parse_nested_include` (:1044), `parse_nested_exclude` (:904) and `parse_ref_include_parameters`
//! (:991).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use ts_schema::{ApiError, ApiResult};

use super::cstr;
use super::cxx::{NPOS, at, find, find_str, rfind, string, substr, trim};
use super::num::stoul;

use super::split::split_reference_include_exclude_fields;

/// `ref_include::strategy_enum` (include/field.h:538).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IncludeStrategy {
    Merge,
    #[default]
    Nest,
    NestArray,
}

impl IncludeStrategy {
    /// `ref_include::string_to_enum` (include/field.h:540).
    pub fn from_name(s: &str) -> ApiResult<Self> {
        match s {
            "merge" => Ok(Self::Merge),
            "nest" => Ok(Self::Nest),
            "nest_array" => Ok(Self::NestArray),
            _ => Err(ApiError::bad_request(format!(
                "Unknown include strategy `{s}`. Valid options are `merge`, `nest`, `nest_array`."
            ))),
        }
    }
}

/// v31 `struct ref_include_exclude_fields` (include/field.h:554).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RefIncludeExcludeFields {
    pub collection_name: String,
    /// Comma-separated as written, trimmed; empty means all (`*` becomes empty).
    pub include_fields: String,
    pub exclude_fields: String,
    /// `alias` for `nest`/`nest_array`, `alias.` for `merge`, empty without `as`.
    pub alias: String,
    pub strategy: IncludeStrategy,
    pub related_docs_field: String,
    pub sort_by_str: String,
    pub limit: usize,
    pub nested_join_includes: Vec<RefIncludeExcludeFields>,
    /// v31 `policy_exclude_field_patterns`: the API key's denied patterns, pruned from the included document
    /// after its fields are picked.
    pub policy_exclude_field_patterns: Vec<String>,
}

impl RefIncludeExcludeFields {
    fn named(collection_name: String) -> Self {
        Self { collection_name, ..Self::default() }
    }
}

/// `ref_include_collection_names_t` (include/join.h:69): the collections a filter joins, one set per nesting
/// level (`levels[1]` is v31's `nested_include`).
type CollectionLevels = Vec<BTreeSet<String>>;

/// `skip_index_to_join` (src/join.cpp:820): 1 at the next `$`/`!$`, 0 at the end, -1 on a lone `&` or `|`.
fn skip_index_to_join(filter: &str, i: &mut usize) -> i8 {
    let b = filter.as_bytes();
    let size = b.len();
    while *i < size {
        let c = b[*i];
        if c == b' ' || c == b'(' || c == b')' {
            *i += 1;
        } else if c == b'&' || c == b'|' {
            if *i + 1 >= size || b[*i + 1] != c {
                return -1;
            }
            *i += 2;
        } else if c == b'$' || (*i + 1 < size && c == b'!' && b[*i + 1] == b'$') {
            return 1;
        } else {
            // `skip_index_to_join` (join.cpp:820) keeps only the index; the token and any error are ignored.
            let _ = crate::filter::tokenize::parse_filter_string(filter, i);
        }
    }
    0
}

/// The collections a filter joins, level by level (`$A($B(…))`: A, then B), as
/// `Join::get_reference_collection_names` leaves them.
pub fn reference_collection_levels(filter: &str) -> Vec<BTreeSet<String>> {
    let mut levels = CollectionLevels::new();
    get_reference_collection_names(filter, &mut levels, 0);
    levels
}

/// `Join::get_reference_collection_names`: on a parse problem the level's names are cleared (deeper levels
/// stay).
fn get_reference_collection_names(filter: &str, levels: &mut CollectionLevels, depth: usize) {
    if levels.len() == depth {
        levels.push(BTreeSet::new());
    }
    let b = filter.as_bytes();
    let size = b.len();
    let mut i = 0usize;
    while i < size {
        match skip_index_to_join(filter, &mut i) {
            -1 => {
                levels[depth].clear();
                return;
            }
            0 => break,
            _ => {}
        }
        let is_negate_join = usize::from(b[i] == b'!');
        i += 1;
        let open_paren_pos = find(b, b'(', i);
        if open_paren_pos == NPOS {
            levels[depth].clear();
            return;
        }
        let name_start = i + is_negate_join;
        let name = trim(substr(b, name_start, open_paren_pos.wrapping_sub(name_start)));
        if !name.is_empty() {
            levels[depth].insert(string(name));
        }

        i = open_paren_pos;
        let mut parenthesis_count = 1;
        loop {
            i += 1;
            if !(i < size && parenthesis_count > 0) {
                break;
            }
            if b[i] == b'(' {
                parenthesis_count += 1;
            } else if b[i] == b')' {
                parenthesis_count -= 1;
            }
        }
        if parenthesis_count != 0 {
            levels[depth].clear();
            return;
        }
        let sub = string(substr(b, open_paren_pos + 1, i - open_paren_pos - 2));
        if sub.contains('$') {
            get_reference_collection_names(&sub, levels, depth + 1);
        }
    }
}

/// `split_ref_include_parameters` (src/join.cpp:956): top-level commas, outside `()`, `[]` and backticks.
fn split_ref_include_parameters(parameters: &[u8]) -> Vec<Vec<u8>> {
    let mut tokens = Vec::new();
    let mut token_start = 0;
    let mut parenthesis_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut in_backtick = false;
    for (i, &c) in parameters.iter().enumerate() {
        if c == b'`' {
            in_backtick = !in_backtick;
        } else if in_backtick {
        } else if c == b'(' {
            parenthesis_depth += 1;
        } else if c == b')' && parenthesis_depth > 0 {
            parenthesis_depth -= 1;
        } else if c == b'[' {
            bracket_depth += 1;
        } else if c == b']' && bracket_depth > 0 {
            bracket_depth -= 1;
        } else if c == b',' && parenthesis_depth == 0 && bracket_depth == 0 {
            let token = trim(&parameters[token_start..i]);
            if !token.is_empty() {
                tokens.push(token.to_vec());
            }
            token_start = i + 1;
        }
    }
    let token = trim(&parameters[token_start..]);
    if !token.is_empty() {
        tokens.push(token.to_vec());
    }
    tokens
}

/// What `parse_ref_include_parameters` fills.
#[derive(Default)]
struct IncludeParams {
    strategy: IncludeStrategy,
    related_docs_field: String,
    sort_by_str: String,
    limit: usize,
}

impl IncludeParams {
    /// The included reference `collection_name` (its `ref_fields`, `alias` and `nested` includes) with these
    /// parameters.
    fn include(
        self,
        collection_name: String,
        ref_fields: String,
        alias: &[u8],
        nested: Vec<RefIncludeExcludeFields>,
    ) -> RefIncludeExcludeFields {
        RefIncludeExcludeFields {
            collection_name,
            include_fields: ref_fields,
            exclude_fields: String::new(),
            alias: alias_for(alias, self.strategy),
            strategy: self.strategy,
            related_docs_field: self.related_docs_field,
            sort_by_str: self.sort_by_str,
            limit: self.limit,
            nested_join_includes: nested,
            policy_exclude_field_patterns: Vec::new(),
        }
    }
}

/// `parse_ref_include_parameters` (src/join.cpp:991): `strategy:`, `related_docs_count:`, `limit:`, `sort_by:`;
/// after a `sort_by:`, other `name:order` pairs extend it.
fn parse_ref_include_parameters(include_field_exp: &[u8], parameters: &[u8], p: &mut IncludeParams) -> ApiResult<()> {
    let exp = string(include_field_exp);
    for tok in split_ref_include_parameters(parameters) {
        let tok = string(&tok);
        let error = || ApiError::bad_request(format!("Error parsing `{exp}`: {tok}"));
        let kv = cstr::split(&tok, ":");
        if kv.len() < 2 {
            return Err(error());
        }
        match kv[0].as_str() {
            "strategy" => {
                p.strategy = IncludeStrategy::from_name(&kv[1])
                    .map_err(|e| ApiError::bad_request(format!("Error parsing `{exp}`: {}", e.message)))?;
            }
            "related_docs_count" => p.related_docs_field.clone_from(&kv[1]),
            // `std::stoul` throws on `limit: abc` and v31 never answers (its thread pool swallows the exception);
            // the same error as other bad parameters here.
            "limit" => p.limit = stoul(&kv[1]).ok_or_else(error)? as usize,
            "sort_by" => {
                if kv.len() < 3 {
                    return Err(error());
                }
                p.sort_by_str = kv[1..].join(":");
            }
            name => {
                if p.sort_by_str.is_empty() {
                    return Err(ApiError::bad_request(format!(
                        "Unknown reference `include_fields` parameter: `{name}`."
                    )));
                }
                let _ = write!(p.sort_by_str, ", {}:{}", kv[0], kv[1]);
            }
        }
    }
    Ok(())
}

/// The parameters at the end of `ref_fields` (from the last `,` before its first `:`), parsed and cut off.
fn take_include_params(include_field_exp: &[u8], ref_fields: &mut Vec<u8>) -> ApiResult<IncludeParams> {
    let mut p = IncludeParams::default();
    let colon_pos = find(ref_fields, b':', 0);
    let parameters_start = rfind(ref_fields, b',', colon_pos);
    let parameters = if parameters_start == NPOS {
        std::mem::take(ref_fields)
    } else {
        let parameters = ref_fields[parameters_start + 1..].to_vec();
        ref_fields.truncate(parameters_start);
        parameters
    };
    parse_ref_include_parameters(include_field_exp, &parameters, &mut p)?;
    Ok(p)
}

fn alias_for(alias: &[u8], strategy: IncludeStrategy) -> String {
    if alias.is_empty() {
        return String::new();
    }
    let nest_ref_doc = matches!(strategy, IncludeStrategy::Nest | IncludeStrategy::NestArray);
    let mut alias = string(trim(alias));
    if !nest_ref_doc {
        alias.push('.');
    }
    alias
}

/// v31 loops forever on some nested expressions (each pass of the outer loop restarts from the first `(`; see
/// `parse_nested_exclude` with ` as x` after the closing parenthesis). A start index seen twice means that loop;
/// it is reported as the invalid reference it is instead of hanging.
fn check_progress(seen: &mut HashSet<usize>, index: usize, exp: &[u8]) -> ApiResult<()> {
    if seen.insert(index) {
        Ok(())
    } else {
        Err(ApiError::bad_request(format!(
            "Invalid reference `{}` in include_fields/exclude_fields, expected `$CollectionName(fieldA, ...)`.",
            string(exp)
        )))
    }
}

/// `parse_nested_include` (src/join.cpp:1044). `level` is the `ref_include_collection_names_t` matching this
/// depth, when the filter reached it.
fn parse_nested_include(
    exp: &[u8],
    level: Option<usize>,
    levels: &mut CollectionLevels,
    out: &mut Vec<RefIncludeExcludeFields>,
) -> ApiResult<()> {
    let size = exp.len();
    let mut seen = HashSet::new();
    let mut index = 0usize;
    while index < size {
        check_progress(&mut seen, index, exp)?;
        let parenthesis_index = find(exp, b'(', 0);
        let collection_name = string(substr(exp, index + 1, parenthesis_index.wrapping_sub(index).wrapping_sub(1)));
        let mut ref_fields: Vec<u8> = Vec::new();

        index = parenthesis_index.wrapping_add(1);
        let mut nested_include_pos = find(exp, b'$', parenthesis_index);
        let mut closing_parenthesis_pos = exp.iter().rposition(|&c| c == b')').unwrap_or(NPOS);
        let mut colon_pos = find(exp, b':', index);
        let mut nested = Vec::new();
        if nested_include_pos < closing_parenthesis_pos {
            loop {
                ref_fields.extend_from_slice(substr(exp, index, nested_include_pos.wrapping_sub(index)));
                ref_fields = trim(&ref_fields).to_vec();
                index = nested_include_pos;
                let nested_exp = split_reference_include_exclude_fields(exp, &mut index)?;
                let nested_level = level.map(|l| l + 1).filter(|&l| l < levels.len());
                parse_nested_include(nested_exp.as_bytes(), nested_level, levels, &mut nested)?;

                nested_include_pos = find(exp, b'$', index);
                closing_parenthesis_pos = find(exp, b')', index);
                colon_pos = find(exp, b':', index);
                let comma_pos = find(exp, b',', index);
                index = closing_parenthesis_pos.min(colon_pos).min(comma_pos).wrapping_add(1);
                if !(index < size && nested_include_pos < closing_parenthesis_pos) {
                    break;
                }
            }
        }

        if index < closing_parenthesis_pos {
            ref_fields.extend_from_slice(substr(exp, index, closing_parenthesis_pos - index));
        }
        index = closing_parenthesis_pos;

        let p = if colon_pos < closing_parenthesis_pos {
            take_include_params(exp, &mut ref_fields)?
        } else {
            IncludeParams::default()
        };
        let ref_fields = string(trim(&ref_fields));

        let as_pos = find_str(exp, b" as ", index);
        let comma_pos = find(exp, b',', index);
        let alias = if as_pos != NPOS && as_pos < comma_pos {
            substr(exp, as_pos + 4, comma_pos.wrapping_sub(as_pos).wrapping_sub(4))
        } else {
            &[]
        };

        if let Some(l) = level {
            levels[l].remove(&collection_name);
        }
        out.push(p.include(collection_name, ref_fields, alias, nested));
        if comma_pos == NPOS {
            break;
        }
        index = comma_pos + 1;
    }
    Ok(())
}

/// `parse_nested_exclude` (src/join.cpp:904): fills `collection -> excluded fields` for every level.
fn parse_nested_exclude(exp: &[u8], ref_excludes: &mut HashMap<String, String>) -> ApiResult<()> {
    let size = exp.len();
    let mut seen = HashSet::new();
    let mut index = 0usize;
    while index < size {
        check_progress(&mut seen, index, exp)?;
        let parenthesis_index = find(exp, b'(', 0);
        let collection_name = string(substr(exp, index + 1, parenthesis_index.wrapping_sub(index).wrapping_sub(1)));
        let mut ref_fields: Vec<u8> = Vec::new();

        index = parenthesis_index.wrapping_add(1);
        let mut nested_exclude_pos = find(exp, b'$', parenthesis_index);
        let mut closing_parenthesis_pos = find(exp, b')', parenthesis_index);
        if nested_exclude_pos < closing_parenthesis_pos {
            loop {
                ref_fields.extend_from_slice(substr(exp, index, nested_exclude_pos.wrapping_sub(index)));
                ref_fields = trim(&ref_fields).to_vec();
                index = nested_exclude_pos;
                let nested_exp = split_reference_include_exclude_fields(exp, &mut index)?;
                parse_nested_exclude(nested_exp.as_bytes(), ref_excludes)?;

                nested_exclude_pos = find(exp, b'$', index);
                closing_parenthesis_pos = find(exp, b')', index);
                let comma_pos = find(exp, b',', index);
                index = closing_parenthesis_pos.min(comma_pos).wrapping_add(1);
                if !(index < size && nested_exclude_pos < closing_parenthesis_pos) {
                    break;
                }
            }
        }

        if index < closing_parenthesis_pos {
            ref_fields.extend_from_slice(substr(exp, index, closing_parenthesis_pos - index));
        }
        ref_excludes.insert(collection_name, string(trim(&ref_fields)));
        index = closing_parenthesis_pos.wrapping_add(1);
    }
    Ok(())
}

/// `Join::initialize_ref_include_exclude_fields_vec`: moves the `$Coll(...)` entries out of the include and
/// exclude lists into reference entries, adds an entry (all fields) for every collection the filter joins that
/// no include names, and empties the include list when it named no field of this collection (only `*` or
/// references), which means all fields.
pub fn initialize_ref_include_exclude_fields_vec(
    filter_query: &str,
    include_fields_vec: &mut Vec<String>,
    exclude_fields_vec: &mut Vec<String>,
) -> ApiResult<Vec<RefIncludeExcludeFields>> {
    let mut levels = CollectionLevels::new();
    get_reference_collection_names(filter_query, &mut levels, 0);

    let mut refs: Vec<RefIncludeExcludeFields> = Vec::new();
    let mut result_include_fields_vec = Vec::new();
    let mut wildcard_include_all = true;
    for include_field_exp in include_fields_vec.iter() {
        let exp = include_field_exp.as_bytes();
        if at(exp, 0) != b'$' {
            if include_field_exp == "*" {
                continue;
            }
            wildcard_include_all = false;
            result_include_fields_vec.push(include_field_exp.clone());
            continue;
        }

        if find(exp, b'$', 1) != NPOS {
            parse_nested_include(exp, Some(0), &mut levels, &mut refs)?;
            continue;
        }

        // `$Coll(field_1, field_2, strategy: merge) as alias`
        let as_pos = find_str(exp, b" as ", 0);
        let ref_include = substr(exp, 0, as_pos);
        let alias = if as_pos == NPOS { &[][..] } else { substr(exp, as_pos + 4, exp.len() - (as_pos + 4)) };
        let parenthesis_index = find(ref_include, b'(', 0);
        let collection_name = string(substr(ref_include, 1, parenthesis_index.wrapping_sub(1)));
        let mut ref_fields = substr(
            ref_include,
            parenthesis_index.wrapping_add(1),
            ref_include.len().wrapping_sub(parenthesis_index).wrapping_sub(2),
        )
        .to_vec();

        let p = if find(&ref_fields, b':', 0) != NPOS {
            take_include_params(exp, &mut ref_fields)?
        } else {
            IncludeParams::default()
        };
        let mut ref_fields = string(trim(&ref_fields));
        if ref_fields == "*" {
            ref_fields.clear();
        }

        levels[0].remove(&collection_name);
        refs.push(p.include(collection_name, ref_fields, alias, Vec::new()));
    }

    // Joined in the filter but not included: every field. Deeper levels hang off the first entry.
    let mut target = &mut refs;
    for names in &levels {
        target.extend(names.iter().cloned().map(RefIncludeExcludeFields::named));
        if target.is_empty() {
            break;
        }
        target = &mut target[0].nested_join_includes;
    }

    let mut ref_excludes: HashMap<String, String> = HashMap::new();
    let mut result_exclude_fields_vec = Vec::new();
    for exclude_field_exp in exclude_fields_vec.iter() {
        let exp = exclude_field_exp.as_bytes();
        if at(exp, 0) != b'$' {
            result_exclude_fields_vec.push(exclude_field_exp.clone());
            continue;
        }
        if find(exp, b'$', 1) != NPOS {
            parse_nested_exclude(exp, &mut ref_excludes)?;
            continue;
        }
        // `$Coll(field_1, field_2)`, taken as written (not trimmed).
        let parenthesis_index = find(exp, b'(', 0);
        let collection_name = string(substr(exp, 1, parenthesis_index.wrapping_sub(1)));
        let ref_fields =
            substr(exp, parenthesis_index.wrapping_add(1), exp.len().wrapping_sub(parenthesis_index).wrapping_sub(2));
        if !ref_fields.is_empty() {
            ref_excludes.insert(collection_name, string(ref_fields));
        }
    }

    if !ref_excludes.is_empty() {
        let mut target = &mut refs;
        while !target.is_empty() {
            for r in target.iter_mut() {
                if let Some(fields) = ref_excludes.get(&r.collection_name) {
                    r.exclude_fields.clone_from(fields);
                }
            }
            target = &mut target[0].nested_join_includes;
        }
    }

    if wildcard_include_all {
        result_include_fields_vec.clear();
    }
    *include_fields_vec = result_include_fields_vec;
    *exclude_fields_vec = result_exclude_fields_vec;
    Ok(refs)
}
