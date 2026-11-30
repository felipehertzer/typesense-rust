//! `sort_by` strings into [`SortBy`] clauses: `CollectionManager::parse_sort_by_str` (src/collection_manager.cpp:2087)
//! with `parse_eval`, `parse_multi_eval` and `parse_nested_join_sort_by_str` (:1783-2084).
//!
//! Like v31 this only splits: `_text_match(buckets: 10)`, `loc(48.8, 2.3, exclude_radius: 2mi)`,
//! `_vector_distance`, `_group_found`, `_rand(5)` stay whole in `name`, and the order is uppercased but not
//! checked. Validating names, orders and those parameters against the schema is
//! `Collection::validate_and_standardize_sort_fields` (src/collection.cpp:1834), which is not ported here.

use super::cstr;
use super::cxx::{NPOS, at, find, string, substr, trim};
use super::num::stoll;

/// `sort_by::eval_mode_t` (include/field.h:634).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EvalMode {
    /// Score of the first matching expression.
    #[default]
    FirstMatch,
    /// `mode: sum`: sum of the scores of every matching expression.
    SumMatches,
}

/// The parts of v31 `struct sort_by` (include/field.h:601) that parsing fills.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortBy {
    /// Field name or expression as written (`loc(1, 2)`, `_text_match(buckets: 10)`, `$Coll(x:asc)`);
    /// `_eval` for both `_eval` forms.
    pub name: String,
    /// Uppercased, unchecked; empty for reference sorts, whose order is inside `name`.
    pub order: String,
    /// `_eval` filter expressions, without their outer parentheses.
    pub eval_expressions: Vec<String>,
    /// `eval.scores`: one per expression; 1 for the single-expression form.
    pub eval_scores: Vec<i64>,
    pub eval_mode: EvalMode,
    /// For a sort nested in a reference sort, the collections from the outermost in.
    pub nested_join_collection_names: Vec<String>,
}

impl SortBy {
    fn field(name: &[u8], order: &[u8]) -> Self {
        Self { name: string(name), order: string(order), ..Self::default() }
    }

    fn eval(expressions: Vec<String>, scores: Vec<i64>, order: &[u8], mode: EvalMode) -> Self {
        Self {
            name: "_eval".to_string(),
            order: string(order),
            eval_expressions: expressions,
            eval_scores: scores,
            eval_mode: mode,
            nested_join_collection_names: Vec::new(),
        }
    }

    fn reference(collection: &[u8], expr: &[u8]) -> Self {
        let mut name = b"$".to_vec();
        name.extend_from_slice(collection);
        name.push(b'(');
        name.extend_from_slice(expr);
        name.push(b')');
        Self::field(&name, b"")
    }

    pub fn is_eval(&self) -> bool {
        self.name == "_eval"
    }

    pub fn is_nested_join_sort_by(&self) -> bool {
        self.nested_join_collection_names.len() > 1
    }
}

fn upper_trimmed(order: &[u8]) -> Vec<u8> {
    trim(order).to_ascii_uppercase()
}

/// `CollectionManager::parse_sort_by_str`; `None` where v31 returns false ("Parameter `sort_by` is malformed.").
pub fn parse_sort_by(sort_by_str: &str) -> Option<Vec<SortBy>> {
    let s = sort_by_str.as_bytes();
    let size = s.len();
    let mut out = Vec::new();
    let mut expr: Vec<u8> = Vec::new();
    let mut prev_non_space_char = b'`';
    let mut brace_open_count: i32 = 0;

    let mut i = 0usize;
    while i < size {
        if expr.is_empty() {
            if s[i] == b'$' {
                // Reference sort `$Coll(...)`, possibly holding nested ones.
                let open_paren_pos = find(s, b'(', i);
                if open_paren_pos == NPOS {
                    return None;
                }
                let collection_name = &s[i + 1..open_paren_pos];
                i = open_paren_pos;
                let mut paren_count = 1;
                loop {
                    i += 1;
                    if !(i < size && paren_count > 0) {
                        break;
                    }
                    if s[i] == b'(' {
                        paren_count += 1;
                    } else if s[i] == b')' {
                        paren_count -= 1;
                        if paren_count == 0 {
                            break;
                        }
                    }
                    if s[i] == b'$' && (prev_non_space_char == b'`' || prev_non_space_char == b',') {
                        // Flush what came before, so `$C(a:desc, $D(b:asc))` keeps its order.
                        if !expr.is_empty() {
                            out.push(SortBy::reference(collection_name, &expr));
                            expr.clear();
                        }
                        if !parse_nested_join_sort_by(s, &mut i, collection_name, &mut out) {
                            return None;
                        }
                        continue;
                    }
                    expr.push(s[i]);
                    if s[i] != b' ' {
                        prev_non_space_char = s[i];
                    }
                }
                if paren_count != 0 {
                    return None;
                }
                if !expr.is_empty() {
                    out.push(SortBy::reference(collection_name, &expr));
                    expr.clear();
                }
                while i + 1 < size && (s[i + 1] == b' ' || s[i + 1] == b',') {
                    i += 1;
                }
                i += 1;
                continue;
            } else if substr(s, i, 5) == b"_eval" {
                // Any text between `_eval` and `(` is skipped, so `_evaluated_at:desc` fails here.
                let open_paren_pos = find(s, b'(', i);
                if open_paren_pos == NPOS {
                    return None;
                }
                i = open_paren_pos;
                loop {
                    i += 1;
                    if at(s, i) != b' ' {
                        break;
                    }
                }
                if at(s, i) == b'$' && find(s, b'(', i) != NPOS {
                    // A reference expression inside `_eval()`.
                    return None;
                }
                let ok = if at(s, i) == b'[' {
                    parse_multi_eval(s, &mut i, &mut out)
                } else {
                    i -= 1;
                    parse_eval(s, &mut i, &mut out)
                };
                if !ok {
                    return None;
                }
                while i + 1 < size && s[i + 1] == b' ' {
                    i += 1;
                }
                i += 1;
                continue;
            }
        }

        // A comma right after a digit does not split (geo points), nor one inside parentheses.
        if i == size - 1 || (s[i] == b',' && !prev_non_space_char.is_ascii_digit() && brace_open_count == 0) {
            if i == size - 1 {
                expr.push(s[i]);
            }
            let colon_index = expr.iter().rposition(|&c| c == b':')?;
            if colon_index + 1 == expr.len() {
                return None;
            }
            let order = upper_trimmed(&expr[colon_index + 1..]);
            out.push(SortBy::field(trim(&expr[..colon_index]), &order));
            expr.clear();
            while i + 1 < size && s[i + 1] == b' ' {
                i += 1;
            }
        } else {
            if s[i] == b'(' {
                brace_open_count += 1;
            } else if s[i] == b')' {
                brace_open_count -= 1;
            }
            expr.push(s[i]);
        }

        if s[i] != b' ' {
            prev_non_space_char = s[i];
        }
        i += 1;
    }
    Some(out)
}

/// `parse_nested_join_sort_by_str` (src/collection_manager.cpp:2014): `$Coll(...)` inside a reference sort; the
/// clauses get `[parent, Coll, ...]` as their collection path.
fn parse_nested_join_sort_by(s: &[u8], index: &mut usize, parent: &[u8], out: &mut Vec<SortBy>) -> bool {
    if at(s, *index) != b'$' {
        return false;
    }
    let size = s.len();
    let mut expr: Vec<u8> = Vec::new();
    let mut prev_non_space_char = b'`';

    let open_paren_pos = find(s, b'(', *index);
    if open_paren_pos == NPOS {
        return false;
    }
    let collection_name = &s[*index + 1..open_paren_pos];
    let path = |out: &mut SortBy| {
        out.nested_join_collection_names = vec![string(parent), string(collection_name)];
    };

    *index = open_paren_pos;
    let mut paren_count = 1;
    loop {
        *index += 1;
        if !(*index < size && paren_count > 0) {
            break;
        }
        let c = s[*index];
        if c == b'(' {
            paren_count += 1;
        } else if c == b')' {
            paren_count -= 1;
            if paren_count == 0 {
                break;
            }
        }
        if c == b'$' && (prev_non_space_char == b'`' || prev_non_space_char == b',') {
            if !expr.is_empty() {
                let mut sort = SortBy::reference(collection_name, &expr);
                path(&mut sort);
                out.push(sort);
                expr.clear();
            }
            let prev_size = out.len();
            if !parse_nested_join_sort_by(s, index, collection_name, out) {
                return false;
            }
            for sort in &mut out[prev_size..] {
                sort.nested_join_collection_names.insert(0, string(parent));
            }
            continue;
        }
        expr.push(c);
        if c != b' ' {
            prev_non_space_char = c;
        }
    }
    if paren_count != 0 {
        return false;
    }
    if !expr.is_empty() {
        let mut sort = SortBy::reference(collection_name, &expr);
        path(&mut sort);
        out.push(sort);
    }
    while *index + 1 < size && (s[*index + 1] == b' ' || s[*index + 1] == b',') {
        *index += 1;
    }
    true
}

/// The `(...)` group starting after `index`, with nesting and backticks, as both `_eval` forms read it:
/// returns the inside and leaves `index` one past the closing `)`; `None` when unbalanced or at the end.
fn eval_group(s: &[u8], index: &mut usize) -> Option<String> {
    let size = s.len();
    let mut eval_expr: Vec<u8> = vec![b'('];
    let mut paren_count = 1;
    let mut in_backtick = false;
    loop {
        *index += 1;
        if !(*index < size && paren_count > 0) {
            break;
        }
        let c = s[*index];
        if c == b'`' {
            in_backtick = !in_backtick;
        } else if !in_backtick && c == b'(' {
            paren_count += 1;
        } else if !in_backtick && c == b')' {
            paren_count -= 1;
        }
        eval_expr.push(c);
    }
    let inner = string(substr(&eval_expr, 1, eval_expr.len().wrapping_sub(2)));
    (paren_count == 0 && *index < size).then_some(inner)
}

/// The order after the first `:` from `index` up to the next `,`; `index` stops on that `,` or the end.
fn eval_order(s: &[u8], index: &mut usize) -> Option<Vec<u8>> {
    let size = s.len();
    while at(s, *index) != b':' {
        *index += 1;
        if *index >= size {
            return None;
        }
    }
    let mut order = Vec::new();
    loop {
        *index += 1;
        if !(*index < size && s[*index] != b',') {
            break;
        }
        order.push(s[*index]);
    }
    Some(upper_trimmed(&order))
}

/// `parse_eval` (src/collection_manager.cpp:1965): `_eval(<expr>):<order>` and `_eval((<expr>), mode: sum):<order>`.
/// `index` is on the byte before the expression.
fn parse_eval(s: &[u8], index: &mut usize, out: &mut Vec<SortBy>) -> bool {
    let Some(mut eval_expr) = eval_group(s, index) else {
        return false;
    };
    let mut mode = EvalMode::FirstMatch;
    if !split_trailing_eval_params(&mut eval_expr, &mut mode) {
        return false;
    }
    let Some(order) = eval_order(s, index) else {
        return false;
    };
    out.push(SortBy::eval(vec![eval_expr], vec![1], &order, mode));
    true
}

/// `parse_multi_eval` (src/collection_manager.cpp:1822): `_eval([(<expr>):<score>, ...], mode: sum):<order>`.
/// `index` is on the `[`.
fn parse_multi_eval(s: &[u8], index: &mut usize, out: &mut Vec<SortBy>) -> bool {
    let size = s.len();
    let mut expressions = Vec::new();
    let mut scores = Vec::new();
    loop {
        if *index >= size {
            return false;
        } else if s[*index] == b']' {
            break;
        }
        let open_paren_pos = find(s, b'(', *index);
        if open_paren_pos == NPOS {
            return false;
        }
        *index = open_paren_pos;
        let Some(eval_expr) = eval_group(s, index) else {
            return false;
        };
        while at(s, *index) != b':' {
            *index += 1;
            if *index >= size {
                return false;
            }
        }
        let mut score = Vec::new();
        loop {
            *index += 1;
            if !(*index < size && !(s[*index] == b',' || s[*index] == b']')) {
                break;
            }
            score.push(s[*index]);
        }
        let score = string(trim(&score));
        if !cstr::is_int64_t(&score) {
            return false;
        }
        // `std::stoll` throws past the i64 range, which `is_int64_t` lets through; v31 never answers such a
        // request (the exception is swallowed by its thread pool). Treated as malformed here.
        let Some(score) = stoll(&score) else {
            return false;
        };
        expressions.push(eval_expr);
        scores.push(score);
    }

    // `index` is on `]`: what follows up to `)` is the optional parameter list.
    let close_paren_pos = find(s, b')', *index);
    if close_paren_pos == NPOS {
        return false;
    }
    let mut mode = EvalMode::FirstMatch;
    let params = substr(s, *index + 1, close_paren_pos - *index - 1);
    if !parse_multi_eval_params(&string(params), &mut mode) {
        return false;
    }
    *index = close_paren_pos;
    loop {
        *index += 1;
        if !(*index < size && s[*index] != b':') {
            break;
        }
    }
    if *index >= size {
        return false;
    }
    let mut order = Vec::new();
    loop {
        *index += 1;
        if !(*index < size && s[*index] != b',') {
            break;
        }
        order.push(s[*index]);
    }
    out.push(SortBy::eval(expressions, scores, &upper_trimmed(&order), mode));
    true
}

/// `parse_multi_eval_params` (src/collection_manager.cpp:1783): `, mode: sum` or `, mode: first_match`.
fn parse_multi_eval_params(params_str: &str, mode: &mut EvalMode) -> bool {
    let p = cstr::trim(params_str);
    if p.is_empty() {
        return true;
    }
    let Some(p) = p.strip_prefix(',') else {
        return false;
    };
    let params = cstr::split(p, ",");
    if params.is_empty() {
        return false;
    }
    for param in params {
        let parts = cstr::split(&param, ":");
        if parts.len() != 2 || parts[0] != "mode" {
            return false;
        }
        *mode = match parts[1].as_str() {
            "sum" => EvalMode::SumMatches,
            "first_match" => EvalMode::FirstMatch,
            _ => return false,
        };
    }
    true
}

/// `split_trailing_eval_params` (src/collection_manager.cpp:1922): a parameter list after the single expression,
/// only when that expression is wrapped in its own parentheses, `_eval((a:1), mode: sum)`.
fn split_trailing_eval_params(eval_expr: &mut String, mode: &mut EvalMode) -> bool {
    let expr = cstr::trim(eval_expr).as_bytes().to_vec();
    if expr.first() != Some(&b'(') {
        return true;
    }
    let mut paren_count = 0;
    let mut in_backtick = false;
    let mut expr_end = NPOS;
    for (i, &c) in expr.iter().enumerate() {
        if c == b'`' {
            in_backtick = !in_backtick;
        } else if in_backtick {
            continue;
        } else if c == b'(' {
            paren_count += 1;
        } else if c == b')' {
            paren_count -= 1;
            if paren_count == 0 {
                expr_end = i;
                break;
            }
        }
    }
    if expr_end == NPOS {
        return true;
    }
    let trailing = string(trim(&expr[expr_end + 1..]));
    if !trailing.starts_with(',') {
        return true;
    }
    if !parse_multi_eval_params(&trailing, mode) {
        return false;
    }
    *eval_expr = string(trim(&expr[1..expr_end]));
    true
}
