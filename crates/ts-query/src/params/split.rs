//! `facet_by` and `include_fields`/`exclude_fields` splitting: `StringUtils::split_facet` (src/string_utils.cpp:414),
//! `StringUtils::split_include_exclude_fields` (:377) and `Join::split_reference_include_exclude_fields`
//! (src/join.cpp:777).

use ts_schema::{ApiError, ApiResult};

use super::cxx::{NPOS, at, find, find_str, string, substr, trim};

/// `StringUtils::split_facet`: commas split, except inside `name(...)` range facets (which end at `),`) and
/// `$Coll(...)` reference facets (balanced parentheses).
///
/// Quirks kept from v31:
/// - an unbalanced `$Coll(` stops the split there and keeps what came before, and a `$Coll` with no `(` drops
///   itself and the rest; `init` ignores the return value, so neither is an error;
/// - the scan for a reference facet skips the byte right after its `(`;
/// - leading spaces before a first `$Coll(...)` shift where the next facet starts (the end is measured on the
///   trimmed string but applied to the original).
pub fn split_facet(s: &str) -> Vec<String> {
    let b = s.as_bytes();
    let mut result = Vec::new();
    let mut substart = 0usize;
    let mut current: &[u8] = trim(b);

    loop {
        let range_pos = find(current, b'(', 0);
        let normal_pos = find(current, b',', 0);

        if at(current, 0) == b'$' {
            if range_pos == NPOS {
                break;
            }
            let mut index = range_pos + 1;
            let mut paren_count = 1;
            loop {
                index += 1;
                if !(index < current.len() && paren_count > 0) {
                    break;
                }
                if current[index] == b'(' {
                    paren_count += 1;
                } else if current[index] == b')' {
                    paren_count -= 1;
                }
            }
            if paren_count != 0 {
                return result;
            }
            let temp = trim(&current[..index]);
            let mut subend = substart + index;
            // `while (subend != s.end() && *(subend++) != ',');`
            while subend != b.len() {
                subend += 1;
                if b[subend - 1] == b',' {
                    break;
                }
            }
            if !temp.is_empty() {
                result.push(string(temp));
            }
            if subend == b.len() {
                break;
            }
            substart = subend;
        } else if range_pos == NPOS && normal_pos == NPOS {
            let temp = trim(current);
            if !temp.is_empty() {
                result.push(string(temp));
            }
            break;
        } else if range_pos < normal_pos {
            // A range facet runs to the next `),`, or to the end.
            let subend = match find_str(b, b"),", substart) {
                NPOS => b.len(),
                p => p,
            };
            let mut temp = b[substart..subend].to_vec();
            if at(b, subend) == b')' {
                temp.push(b')');
            }
            let temp = trim(&temp);
            if !temp.is_empty() {
                result.push(string(temp));
            }
            if subend == b.len() {
                break;
            }
            substart = subend + 2;
        } else {
            let subend = match find(b, b',', substart) {
                NPOS => b.len(),
                p => p,
            };
            let temp = trim(&b[substart..subend]);
            if !temp.is_empty() {
                result.push(string(temp));
            }
            if subend == b.len() {
                break;
            }
            substart = subend + 1;
        }

        while at(b, substart) == b' ' {
            substart += 1;
            if substart == b.len() {
                break;
            }
        }
        current = &b[substart..];
    }
    result
}

fn invalid_reference(include_exclude_fields: &[u8]) -> ApiError {
    ApiError::bad_request(format!(
        "Invalid reference `{}` in include_fields/exclude_fields, expected `$CollectionName(fieldA, ...)`.",
        string(include_exclude_fields)
    ))
}

/// `StringUtils::split_include_exclude_fields`: comma-separated names, with `$Coll(...)` kept whole (alias
/// included, as `$Coll(a, b) as x`). Empty names are dropped.
pub fn split_include_exclude_fields(s: &str) -> ApiResult<Vec<String>> {
    let b = s.as_bytes();
    let size = b.len();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < size {
        match b[i] {
            b' ' => i += 1,
            b'$' => tokens.push(split_reference_include_exclude_fields(b, &mut i)?),
            _ => {
                let comma_pos = find(b, b',', i);
                let end = if comma_pos == NPOS { size } else { comma_pos };
                let token = trim(&b[i..end]);
                if !token.is_empty() {
                    tokens.push(string(token));
                }
                if comma_pos == NPOS {
                    break;
                }
                i = comma_pos + 1;
            }
        }
    }
    Ok(tokens)
}

/// `Join::split_reference_include_exclude_fields`: the `$Coll(...)` at `index`, balanced, plus an `as alias`
/// that ends before the next `)` or `,`. `index` ends on that `)` or `,`, or `npos` when there is neither, which
/// ends the caller's loop: text after a last reference without ` as ` is dropped (`$C(a) junk`).
///
/// The error quotes the whole string being split.
pub fn split_reference_include_exclude_fields(b: &[u8], index: &mut usize) -> ApiResult<String> {
    let size = b.len();
    let start_index = *index;
    loop {
        *index += 1;
        if !(*index < size && b[*index] != b'(') {
            break;
        }
    }
    if *index >= size {
        return Err(invalid_reference(b));
    }
    let mut parenthesis_count = 1;
    loop {
        *index += 1;
        if !(*index < size && parenthesis_count > 0) {
            break;
        }
        if b[*index] == b'(' {
            parenthesis_count += 1;
        } else if b[*index] == b')' {
            parenthesis_count -= 1;
        }
    }
    if parenthesis_count != 0 {
        return Err(invalid_reference(b));
    }

    let closing_parenthesis_pos = find(b, b')', *index);
    let comma_pos = find(b, b',', *index);
    let alias_start_pos = find_str(b, b" as ", *index);
    let alias_end_pos = closing_parenthesis_pos.min(comma_pos);
    let alias = if alias_start_pos != NPOS && alias_start_pos < alias_end_pos {
        substr(b, alias_start_pos, alias_end_pos.wrapping_sub(alias_start_pos))
    } else {
        &[]
    };

    let mut token = b[start_index..*index].to_vec();
    token.push(b' ');
    token.extend_from_slice(trim(alias));
    *index = alias_end_pos;
    Ok(string(trim(&token)))
}

#[cfg(test)]
mod tests {
    use super::split_reference_include_exclude_fields as split_reference;

    /// `StringUtilsTest.SplitReferenceIncludeExcludeFields` (test/string_utils_test.cpp:503): the token and where
    /// the caller resumes.
    #[test]
    fn reference_token_and_resume_index() {
        for (input, token, rest) in [
            (
                "$retailer(id,title,strategy:merge) as retailer_info, strategy:merge)  as variants, foo",
                "$retailer(id,title,strategy:merge) as retailer_info",
                ", strategy:merge)  as variants, foo",
            ),
            (
                "$inventory(qty,sku,$retailer(id,title, strategy : merge) as retailer_info)  as inventory)  as variants, foo",
                "$inventory(qty,sku,$retailer(id,title, strategy : merge) as retailer_info) as inventory",
                ")  as variants, foo",
            ),
            (
                "$Collection(title), $product_variants(id,$inventory(qty,sku,$retailer(id,title)))",
                "$Collection(title)",
                ", $product_variants(id,$inventory(qty,sku,$retailer(id,title)))",
            ),
            ("$inventory(qty,sku,$retailer(id,title)), foo)", "$inventory(qty,sku,$retailer(id,title))", ", foo)"),
        ] {
            let mut index = 0;
            assert_eq!(split_reference(input.as_bytes(), &mut index).unwrap(), token);
            assert_eq!(&input[index..], rest);
        }
        let mut index = 0;
        assert_eq!(split_reference(b"$a(b) as c", &mut index).unwrap(), "$a(b) as c");
        assert_eq!(index, usize::MAX, "nothing after: npos ends the caller's loop");
    }
}
