//! One `field: value` expression to a [`Filter`], v31 `toFilter` (src/filter.cpp:412) with
//! `toMultiValueNumericFilter` (:378), `validate_numerical_filter_value` (:7) and `extract_num_comparator` (:29).

use super::cstr::{at, is_float, is_int32_t, is_int64_t, is_integer, skip_spaces_after, split, split_to_values, trim};
use super::geo::geo_filter;
use super::{Filter, MISSING_FILTER_KEY, NumComparator, RANGE_OPERATOR, SchemaView};
use ts_schema::{ApiError, ApiResult, Field};

fn bad(message: String) -> ApiError {
    ApiError::bad_request(message)
}

/// `toFilter`. Unknown and vector fields come back as 404, as in v31; `toParseTree` reports them as 400.
pub(crate) fn to_filter(
    expression: &str,
    schema: &dyn SchemaView,
    validate_field_names: bool,
    object_field_prefix: &str,
) -> ApiResult<Filter> {
    let Some(found_index) = expression.find(':') else {
        return Err(bad("Could not parse the filter query.".into()));
    };
    let field_name = format!("{object_field_prefix}{}", trim(&expression[..found_index]));
    let raw_after_colon = &expression[found_index + 1..];

    if field_name == "id" {
        return id_filter(field_name, raw_after_colon);
    }

    let Some(field) = schema.field(&field_name) else {
        if !validate_field_names {
            return Ok(Filter { field_name, is_ignored_filter: true, ..Default::default() });
        }
        return Err(ApiError::not_found(format!("Could not find a filter field named `{field_name}` in the schema.")));
    };
    if field.num_dim > 0 {
        return Err(ApiError::not_found(format!("Cannot filter on vector field `{field_name}`.")));
    }

    let mut raw = trim(raw_after_colon);

    // `field: _missing` / `field: !_missing`, checked before the field type (src/filter.cpp:526).
    if !raw.is_empty() && at(raw.as_bytes(), 0) != b'=' {
        let (is_negated, token) = match raw.strip_prefix('!') {
            Some(rest) => (true, trim(rest)),
            None => (false, raw),
        };
        if token == MISSING_FILTER_KEY {
            if !field.optional || !field.track_missing_values {
                return Err(bad("Missing filter can only be applied to optional fields with `track_missing_values` \
                                enabled in the schema."
                    .into()));
            }
            return Ok(Filter {
                field_name,
                comparators: vec![NumComparator::Missing],
                apply_not_equals: is_negated,
                ..Default::default()
            });
        }
    }

    // `:=` means nothing for non-string fields: skip it and the spaces after it.
    if !field.is_string() && at(raw.as_bytes(), 0) == b'=' {
        let idx = skip_spaces_after(raw.as_bytes(), 0);
        raw = &raw[idx..];
    }

    if field.is_integer() || field.is_float() {
        numeric_filter(field, field_name, raw)
    } else if field.is_bool() {
        bool_filter(field, field_name, raw)
    } else if field.is_geopoint() || field.is_geopolygon() {
        geo_filter(field, &field_name, raw)
    } else if field.is_string() {
        match expression_filter(field, &field_name, raw)? {
            Some(f) => Ok(f),
            None => string_filter(field, field_name, raw),
        }
    } else {
        Err(bad(format!(
            "Error with filter field `{}`: Unidentified field data type, see docs for supported data types.",
            field.name
        )))
    }
}

/// `field:(expression)` and `field:!=(expression)` on a string field (not in v31, which matches a parenthesized value
/// as its plain words: `(a b)` as `a` and `b`, the same documents as the expression): the expression in
/// `boolean_query`'s syntax, searched in this field — words, phrases, wildcards, AND, OR, NOT, NEAR/n, ONEAR/n,
/// frequencies, `caseSensitive:` and `ingress:`. Parsed now, so its errors are the filter's. `field:=(…)` stays v31's
/// exact match of the value as written. None when the value is not one parenthesized expression.
fn expression_filter(field: &Field, field_name: &str, raw: &str) -> ApiResult<Option<Filter>> {
    let (negate, rest) = match raw.strip_prefix("!=") {
        Some(r) => (true, trim(r)),
        None => (false, raw),
    };
    if !rest.starts_with('(') || !rest.ends_with(')') || closing_paren(rest) != Some(rest.len() - 1) {
        return Ok(None);
    }
    if !field.index {
        return Err(bad(format!("Error with filter field `{field_name}`: a text expression needs an indexed field.")));
    }
    let query = &rest[1..rest.len() - 1];
    // Inside, the field is the one outside: only `ingress:` (and `caseSensitive:`, which the parser knows) may prefix.
    let known = |name: &str| name == "ingress";
    crate::boolean::parse(query, &known).map_err(|e| bad(format!("Error with filter field `{field_name}`: {e}.")))?;
    Ok(Some(Filter {
        field_name: field_name.to_string(),
        values: vec![query.to_string()],
        apply_not_equals: negate,
        expression: true,
        ..Default::default()
    }))
}

/// Where the parenthesis that opens `s` closes (quotes and backticks hold theirs), None when it does not.
fn closing_paren(s: &str) -> Option<usize> {
    let (mut depth, mut quote, mut backtick) = (0usize, false, false);
    for (i, c) in s.char_indices() {
        match c {
            '`' if !quote => backtick = !backtick,
            '"' | '\u{201c}' | '\u{201d}' if !backtick => quote = !quote,
            '(' if !quote && !backtick => depth += 1,
            ')' if !quote && !backtick => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The `id` branch of `toFilter` (src/filter.cpp:429). v31 turns each document id into its sequence id right here
/// (a store lookup that drops unknown ids); we keep the document ids, see [`super::FilterNode::resolve_ids`].
fn id_filter(field_name: String, raw_after_colon: &str) -> ApiResult<Filter> {
    const EMPTY: &str = "Error with filter field `id`: Filter value cannot be empty.";
    let mut raw = trim(raw_after_colon);
    if raw.is_empty() {
        return Err(bad(EMPTY.into()));
    }
    let mut filter = Filter { field_name, ..Default::default() };
    let b = raw.as_bytes();
    let mut comparator = NumComparator::Equals;
    let mut idx = 0;
    if b[0] == b'=' {
        idx = skip_spaces_after(b, 0);
    } else if b.len() >= 2 && b[0] == b'!' && b[1] == b'=' {
        comparator = NumComparator::NotEquals;
        filter.apply_not_equals = true;
        idx = skip_spaces_after(b, 1);
    } else if b[0] == b'!' && (b.len() == 1 || b[1] != b'=') {
        comparator = NumComparator::NotEquals;
        filter.apply_not_equals = true;
        idx = skip_spaces_after(b, 0);
    }
    if idx != 0 {
        raw = &raw[idx..];
    }
    if raw.is_empty() {
        return Err(bad(EMPTY.into()));
    }
    if raw.starts_with('[') && raw.ends_with(']') {
        for doc_id in split_to_values(&raw[1..raw.len() - 1]) {
            if doc_id == "*" {
                filter.values = vec!["*".into()];
                filter.comparators = vec![comparator];
                break;
            }
            filter.values.push(doc_id);
            filter.comparators.push(comparator);
        }
    } else {
        // Only the first value counts: `id: a, b` filters on `a` (src/filter.cpp:487-502).
        let doc_ids = split_to_values(raw);
        let Some(first) = doc_ids.into_iter().next() else {
            return Err(bad(EMPTY.into()));
        };
        filter.values.push(first);
        filter.comparators.push(comparator);
    }
    Ok(filter)
}

/// `filter::extract_num_comparator`: the comparator, and the value with the operator and spaces removed.
pub(crate) fn extract_num_comparator(comp_and_value: &str) -> Result<(NumComparator, &str), &'static str> {
    use NumComparator::*;
    let s = comp_and_value;
    // Two-letter operators before one-letter ones; `=` was handled by the caller.
    let comparator = if is_integer(s) || is_float(s) {
        Equals
    } else if s.starts_with("<=") {
        LessThanEquals
    } else if s.starts_with(">=") {
        GreaterThanEquals
    } else if s.starts_with("!=") {
        NotEquals
    } else if s.starts_with('<') {
        LessThan
    } else if s.starts_with('>') {
        GreaterThan
    } else if s.contains(RANGE_OPERATOR) {
        RangeInclusive
    } else {
        return Err("Numerical field has an invalid comparator.");
    };
    let value = match comparator {
        LessThan | GreaterThan => &s[1..],
        LessThanEquals | GreaterThanEquals | NotEquals => &s[2..],
        _ => s,
    };
    Ok((comparator, trim(value)))
}

/// `filter::validate_numerical_filter_value`.
pub(crate) fn validate_numerical_filter_value(field: &Field, raw_value: &str) -> ApiResult<()> {
    if field.is_int32() {
        if !is_integer(raw_value) {
            return Err(bad(format!("Error with filter field `{}`: Not an int32.", field.name)));
        }
        if !is_int32_t(raw_value) {
            return Err(bad(format!(
                "Error with filter field `{}`: `{raw_value}` exceeds the range of an int32.",
                field.name
            )));
        }
        return Ok(());
    }
    if field.is_int64() && !is_int64_t(raw_value) {
        return Err(bad(format!("Error with filter field `{}`: Not an int64.", field.name)));
    }
    if field.is_float() && !is_float(raw_value) {
        return Err(bad(format!("Error with filter field `{}`: Not a float.", field.name)));
    }
    Ok(())
}

/// The two bounds of `a..b`. Pieces are split on `..`, trimmed and empty ones dropped, so `1....2` is fine.
///
/// The count check is 31.0.rc25's (the server the fixture was recorded from), checked before the bounds are
/// validated. The reference tree (8532fc29, src/filter.cpp:390 and :586) has no such check and keeps a lone
/// bound, so there `5..` parses to a one-value range that matches nothing.
fn range_bounds(field: &Field, value: &str) -> ApiResult<Vec<String>> {
    let bounds = split(value, RANGE_OPERATOR);
    if bounds.len() != 2 {
        return Err(bad(format!(
            "Error with filter field `{}`: A range filter must have a start and an end value, like `[10..20]`.",
            field.name
        )));
    }
    Ok(bounds)
}

fn comparator_error(field: &Field, error: &str) -> ApiError {
    bad(format!("Error with filter field `{}`: {error}", field.name))
}

/// `toMultiValueNumericFilter`: `[1, >5, 10..20]`. The filter is named after `field.name` and starts without
/// `apply_not_equals`.
fn multi_value_numeric_filter(raw_value: &str, field: &Field) -> ApiResult<Filter> {
    let mut filter = Filter { field_name: field.name.clone(), ..Default::default() };
    for filter_value in split(&raw_value[1..raw_value.len() - 1], ",") {
        let (comparator, value) = extract_num_comparator(&filter_value).map_err(|e| comparator_error(field, e))?;
        if comparator == NumComparator::RangeInclusive {
            for range_value in range_bounds(field, value)? {
                validate_numerical_filter_value(field, &range_value)?;
                filter.values.push(range_value);
                filter.comparators.push(comparator);
            }
        } else {
            validate_numerical_filter_value(field, value)?;
            filter.values.push(value.to_string());
            filter.comparators.push(comparator);
        }
    }
    Ok(filter)
}

/// The integer/float branch of `toFilter` (src/filter.cpp:555).
fn numeric_filter(field: &Field, field_name: String, mut raw: &str) -> ApiResult<Filter> {
    let mut apply_not_equals = false;
    let b = raw.as_bytes();
    if at(b, 0) == b'!' && (b.len() == 1 || b[1] != b'=') {
        apply_not_equals = true;
        let idx = skip_spaces_after(b, 0);
        raw = &raw[idx..];
        if raw.is_empty() {
            return Err(bad(format!(
                "Error with filter field `{}`: Filter value cannot be empty after '!' operator.",
                field.name
            )));
        }
    }

    if raw.starts_with('[') && raw.ends_with(']') {
        let mut filter = multi_value_numeric_filter(raw, field)?;
        if apply_not_equals {
            filter.apply_not_equals = true;
        }
        return Ok(filter);
    }

    let (comparator, value) = extract_num_comparator(raw).map_err(|e| comparator_error(field, e))?;
    if comparator == NumComparator::RangeInclusive {
        // `!` before a range is dropped here (src/filter.cpp:583-595 never sets apply_not_equals).
        let mut filter = Filter { field_name, ..Default::default() };
        for range_value in range_bounds(field, value)? {
            validate_numerical_filter_value(field, &range_value)?;
            filter.values.push(range_value);
            filter.comparators.push(comparator);
        }
        Ok(filter)
    } else if comparator == NumComparator::NotEquals && value.starts_with('[') && value.ends_with(']') {
        let mut filter = multi_value_numeric_filter(value, field)?;
        filter.apply_not_equals = true;
        Ok(filter)
    } else {
        validate_numerical_filter_value(field, value)?;
        Ok(Filter {
            field_name,
            values: vec![value.to_string()],
            comparators: vec![comparator],
            apply_not_equals,
            ..Default::default()
        })
    }
}

/// The bool branch of `toFilter` (src/filter.cpp:613): values become "1"/"0".
fn bool_filter(field: &Field, field_name: String, mut raw: &str) -> ApiResult<Filter> {
    let b = raw.as_bytes();
    let mut comparator = NumComparator::Equals;
    let mut idx = 0;
    if at(b, 0) == b'=' {
        idx = skip_spaces_after(b, 0);
    } else if b.len() >= 2 && b[0] == b'!' && b[1] == b'=' {
        comparator = NumComparator::NotEquals;
        idx = skip_spaces_after(b, 1);
    } else if at(b, 0) == b'!' && (b.len() == 1 || b[1] != b'=') {
        comparator = NumComparator::NotEquals;
        idx = skip_spaces_after(b, 0);
    }
    if idx != 0 {
        raw = &raw[idx..];
        // Also reached by `==`, with the same message.
        if raw.is_empty() {
            return Err(bad(format!(
                "Error with filter field `{}`: Filter value cannot be empty after '!' operator.",
                field.name
            )));
        }
    }
    let as_digit = |v: &str| if v == "true" { "1" } else { "0" }.to_string();
    if raw.starts_with('[') && raw.ends_with(']') {
        let mut filter = Filter { field_name, ..Default::default() };
        if comparator == NumComparator::NotEquals {
            filter.apply_not_equals = true;
            comparator = NumComparator::Equals;
        }
        for value in split(&raw[1..raw.len() - 1], ",") {
            if value != "true" && value != "false" {
                return Err(bad(format!("Values of filter field `{}`: must be `true` or `false`.", field.name)));
            }
            filter.values.push(as_digit(&value));
            filter.comparators.push(comparator);
        }
        Ok(filter)
    } else {
        if raw.is_empty() {
            return Err(bad(format!("Error with filter field `{}`: Filter value cannot be empty.", field.name)));
        }
        if raw != "true" && raw != "false" {
            return Err(bad(format!("Value of filter field `{}` must be `true` or `false`.", field.name)));
        }
        Ok(Filter { field_name, values: vec![as_digit(raw)], comparators: vec![comparator], ..Default::default() })
    }
}

fn is_phrase(v: &str) -> bool {
    v.len() > 1 && v.starts_with('"') && v.ends_with('"')
}

/// The string branch of `toFilter` (src/filter.cpp:709). A single value keeps its backticks; only lists strip them.
fn string_filter(field: &Field, field_name: String, raw: &str) -> ApiResult<Filter> {
    let b = raw.as_bytes();
    let mut idx = 0;
    let mut comparator = NumComparator::Contains;
    let mut apply_not_equals = false;
    if at(b, 0) == b'=' {
        comparator = NumComparator::Equals;
        idx = skip_spaces_after(b, 0);
    } else if b.len() >= 2 && b[0] == b'!' {
        if b[1] == b'=' {
            comparator = NumComparator::NotEquals;
            idx += 1;
        }
        apply_not_equals = true;
        idx = skip_spaces_after(b, idx);
    }
    if idx == b.len() {
        return Err(bad(format!("Error with filter field `{}`: Filter value cannot be empty.", field.name)));
    }

    let value_part = &raw[idx..];
    let mut filter = Filter { field_name, ..Default::default() };
    if is_phrase(value_part) {
        filter.values.push(value_part[1..value_part.len() - 1].to_string());
        filter.comparators.push(NumComparator::ContainsPhrase);
    } else if value_part.starts_with('[') && value_part.ends_with(']') {
        let values = split_to_values(&value_part[1..value_part.len() - 1]);
        // One phrase in the list turns every other value into an exact match (src/filter.cpp:740-748).
        let default_comparator = if values.iter().any(|v| is_phrase(v)) { NumComparator::Equals } else { comparator };
        for value in values {
            if is_phrase(&value) {
                filter.values.push(value[1..value.len() - 1].to_string());
                filter.comparators.push(NumComparator::ContainsPhrase);
            } else {
                filter.values.push(value);
                filter.comparators.push(default_comparator);
            }
        }
    } else {
        // One value between backticks is what is inside them, as each of a list's is: `` f:`KAT*` `` a prefix
        // (v31 kept the backticks, so the `*` was not last: typesense#3196).
        let value =
            if value_part.len() >= 2 { value_part.strip_prefix('`').and_then(|v| v.strip_suffix('`')) } else { None };
        filter.values.push(value.unwrap_or(value_part).to_string());
        filter.comparators.push(comparator);
    }
    filter.apply_not_equals = apply_not_equals;
    Ok(filter)
}
