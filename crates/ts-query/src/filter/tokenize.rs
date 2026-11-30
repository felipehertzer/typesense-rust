//! Splitting a filter string into operands, `(`, `)`, `&&` and `||`: v31 `filter::tokenize_filter_query`
//! (src/filter.cpp:953), `filter::parse_filter_string` (:1068) and `Join::parse_reference_filter`
//! (src/join.cpp:726).

use super::OBJECT_FILTER_MARKER;
use super::cstr::{at, find_byte, trim};
use ts_schema::{ApiError, ApiResult};

/// `filter::tokenize_filter_query`. Only ' ' separates tokens; tabs and newlines become part of an operand.
pub fn tokenize_filter_query(filter_query: &str) -> ApiResult<Vec<String>> {
    let b = filter_query.as_bytes();
    let size = b.len();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < size {
        let c = b[i];
        match c {
            b' ' => i += 1,
            b'(' => {
                tokens.push("(".to_string());
                i += 1;
            }
            b')' => {
                tokens.push(")".to_string());
                i += 1;
            }
            b'&' | b'|' => {
                if i + 1 >= size || b[i + 1] != c {
                    return Err(ApiError::bad_request("Could not parse the filter filter_query."));
                }
                tokens.push(if c == b'&' { "&&" } else { "||" }.to_string());
                i += 2;
            }
            _ => {
                // A reference filter starts with `$` or `!$`.
                if c == b'$' || (c == b'!' && i + 1 < size && b[i + 1] == b'$') {
                    tokens.push(parse_reference_filter(filter_query, &mut i)?);
                    continue;
                }
                let token = parse_filter_string(filter_query, &mut i)?;
                let token = trim(&token);
                if !token.is_empty() {
                    tokens.push(token.to_string());
                }
            }
        }
    }
    Ok(tokens)
}

/// `parse_reference_filter_helper` (src/join.cpp:726): `$Coll(...)` up to its balancing `)`. Parentheses inside
/// backticks count too.
fn parse_reference_filter(filter_query: &str, index: &mut usize) -> ApiResult<String> {
    let b = filter_query.as_bytes();
    let start = *index;
    let error = || {
        ApiError::bad_request(format!(
            "Could not parse the reference filter: `{}`.",
            filter_query.get(start..).unwrap_or("")
        ))
    };
    if start + 2 >= b.len() || (b[start] != b'$' && (b[start] != b'!' || b[start + 1] != b'$')) {
        return Err(error());
    }
    let parenthesis_pos = find_byte(b, b'(', start + 1).ok_or_else(error)?;
    let mut i = parenthesis_pos;
    let mut parenthesis_count = 1i32;
    loop {
        i += 1;
        if !(i < b.len() && parenthesis_count > 0) {
            break;
        }
        match b[i] {
            b'(' => parenthesis_count += 1,
            b')' => parenthesis_count -= 1,
            _ => {}
        }
    }
    if parenthesis_count != 0 {
        return Err(error());
    }
    *index = i;
    Ok(filter_query[start..i].to_string())
}

/// `parse_object_filter` (src/filter.cpp:1034): `{ ... }` with no `{` inside.
fn parse_object_filter(filter_query: &str, index: &mut usize) -> ApiResult<()> {
    let b = filter_query.as_bytes();
    if *index >= b.len() || b[*index] != b'{' {
        return Err(ApiError::bad_request(format!(
            "Could not parse the object filter: `{}`.",
            filter_query.get(*index..).unwrap_or("")
        )));
    }
    let mut curly_braces_count = 1usize;
    loop {
        *index += 1;
        if !(*index < b.len() && curly_braces_count > 0) {
            break;
        }
        if b[*index] == b'}' {
            curly_braces_count -= 1;
        } else if b[*index] == b'{' {
            return Err(ApiError::bad_request("Nested object filters are not supported."));
        }
    }
    if curly_braces_count != 0 {
        return Err(ApiError::bad_request("Could not parse the object filter: unbalanced curly braces."));
    }
    Ok(())
}

/// `is_multi_valued_geopoint_filter` (src/filter.cpp:1057): the first non-space byte after `[` is `(`.
fn is_multi_valued_geopoint_filter(b: &[u8], mut index: usize) -> bool {
    loop {
        index += 1;
        if !(index < b.len() && b[index] == b' ') {
            break;
        }
    }
    index < b.len() && b[index] == b'('
}

/// `parse_multi_valued_geopoint_filter` (src/filter.cpp:1006): `[ ... ]` up to its balancing `]`.
fn parse_multi_valued_geopoint_filter(b: &[u8], index: &mut usize) -> ApiResult<()> {
    let error = || ApiError::bad_request("Could not parse the geopoint filter.");
    if at(b, *index) != b'[' {
        return Err(error());
    }
    let mut square_bracket_count = 1i32;
    loop {
        *index += 1;
        if !(*index < b.len() && square_bracket_count > 0) {
            break;
        }
        match b[*index] {
            b'[' => square_bracket_count += 1,
            b']' => square_bracket_count -= 1,
            _ => {}
        }
    }
    if square_bracket_count != 0 {
        return Err(error());
    }
    Ok(())
}

/// `filter::parse_filter_string`: one operand, up to `(`, `)`, `&&` or `||` outside backticks. After a `:`, a
/// value starting with `(` runs to its first `)` (the geo format) and `[ (` runs to the balancing `]`; `.{`
/// before the colon starts an object filter, returned with the `.{` marker in front.
pub(crate) fn parse_filter_string(filter_query: &str, index: &mut usize) -> ApiResult<String> {
    let b = filter_query.as_bytes();
    let size = b.len();
    let token_start_index = *index;
    let mut in_backtick = false;
    let mut preceding_colon = false;
    // Inside a parenthesized value (`loc: (1, 2, 3 km)`, a text expression `title:(a NEAR/2 (b OR c))`): how deep,
    // and whether in quotes (a `)` there is the value's). v31 ends the value at its first `)`.
    let mut value_depth = 0usize;
    let mut in_quote = false;
    let mut c = at(b, *index);
    let mut token = String::new();

    loop {
        if c == b':' {
            preceding_colon = true;
        }
        if c == b')' && value_depth > 0 && !in_quote && !in_backtick {
            value_depth -= 1;
        }
        if !in_backtick && !preceding_colon && c == b'{' && *index > 0 && b[*index - 1] == b'.' {
            parse_object_filter(filter_query, index)?;
            token.push_str(OBJECT_FILTER_MARKER);
            break;
        }

        // The first byte of a token never toggles the backtick state (src/filter.cpp:1093-1097).
        *index += 1;
        c = at(b, *index);

        if c == b'`' {
            in_backtick = !in_backtick;
        }
        if value_depth > 0 && c == b'"' && !in_backtick {
            in_quote = !in_quote;
        }
        if value_depth > 0 && c == b'(' {
            // A group inside the value (`caseSensitive:(…)` too: a colon inside does not start another value).
            if !in_quote && !in_backtick {
                value_depth += 1;
            }
            preceding_colon = false;
        } else if preceding_colon && c == b'(' {
            value_depth = 1;
            preceding_colon = false;
        } else if preceding_colon && c == b'[' && is_multi_valued_geopoint_filter(b, *index) {
            parse_multi_valued_geopoint_filter(b, index)?;
            break;
        } else if preceding_colon && c != b' ' && c != b'!' && c != b'=' {
            // `field:!=(…)` and `field:=(…)` open a parenthesized value too (v31 split them, a syntax error).
            preceding_colon = false;
        }

        let keep_going = *index < size
            && (in_backtick
                || value_depth > 0
                || (c != b'('
                    && c != b')'
                    && !(c == b'&' && at(b, *index + 1) == b'&')
                    && !(c == b'|' && at(b, *index + 1) == b'|')));
        if !keep_going {
            break;
        }
    }
    // A backtick left open swallowed the rest of the filter as one value (v31; typesense#3107). An escaped one
    // (`` `a\`b` ``) is part of its value.
    if in_backtick {
        let tok = &b[token_start_index..*index];
        let open = tok.iter().enumerate().filter(|&(i, &c)| c == b'`' && (i == 0 || tok[i - 1] != b'\\')).count();
        if open % 2 == 1 {
            return Err(ApiError::bad_request("Could not parse the filter query: unbalanced backticks."));
        }
    }

    token.push_str(&filter_query[token_start_index..*index]);
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::tokenize_filter_query as tok;

    #[test]
    fn splits_operands_and_operators() {
        assert_eq!(tok("a:1 && (b:2 || c:3)").unwrap(), ["a:1", "&&", "(", "b:2", "||", "c:3", ")"]);
        assert_eq!(tok("a:=`x && (y)` || b:[`,`]").unwrap(), ["a:=`x && (y)`", "||", "b:[`,`]"]);
        assert_eq!(tok("a: (1, 2, 3 km) && b:1").unwrap(), ["a: (1, 2, 3 km)", "&&", "b:1"]);
        assert_eq!(tok("a: [ ([1,2], radius: 1km) ] && b:1").unwrap(), ["a: [ ([1,2], radius: 1km) ]", "&&", "b:1"]);
        assert_eq!(tok("$C(x:(1)) || !$D(y:1)").unwrap(), ["$C(x:(1))", "||", "!$D(y:1)"]);
        assert_eq!(tok("o.{a:1 && b:2} && c:1").unwrap(), [".{o.{a:1 && b:2}", "&&", "c:1"]);
        assert_eq!(tok("a:b&c|d").unwrap(), ["a:b&c|d"]);
        // A text expression keeps its parentheses, and those in quotes or backticks.
        assert_eq!(tok("t:((a OR b) NEAR/2 c) || n:1").unwrap(), ["t:((a OR b) NEAR/2 c)", "||", "n:1"]);
        assert_eq!(tok("t:(\"a)\" OR `b)`) && (n:1)").unwrap(), ["t:(\"a)\" OR `b)`)", "&&", "(", "n:1", ")"]);
        assert_eq!(tok("t:!=(a (b)) && c:2").unwrap(), ["t:!=(a (b))", "&&", "c:2"]);
        assert_eq!(
            tok("t:(caseSensitive:(A) NEAR/1 b) && c:2").unwrap(),
            ["t:(caseSensitive:(A) NEAR/1 b)", "&&", "c:2"]
        );
    }

    #[test]
    fn tokenizer_errors() {
        let err = |q: &str| tok(q).unwrap_err().message;
        assert_eq!(err("(a:1) & b:2"), "Could not parse the filter filter_query.");
        assert_eq!(err("a:1 && |"), "Could not parse the filter filter_query.");
        assert_eq!(err("$C"), "Could not parse the reference filter: `$C`.");
        assert_eq!(err("$C(x:1"), "Could not parse the reference filter: `$C(x:1`.");
        assert_eq!(err("o.{a:1"), "Could not parse the object filter: unbalanced curly braces.");
        assert_eq!(err("o.{a:{1}}"), "Nested object filters are not supported.");
        assert_eq!(err("a:[ (1"), "Could not parse the geopoint filter.");
        assert_eq!(err("name: `foo && age: 1"), "Could not parse the filter query: unbalanced backticks.");
    }
}
