//! Checks on token offsets of one document, ported from v31 src/posting_list.cpp. `offs[j]` holds the
//! offsets of the j-th query token in that document, in v31's layout (see `ts_index::analyze`).

use std::collections::BTreeMap;

/// v31 `is_single_token_verbatim_match` (posting_list.cpp:919).
pub(crate) fn single_token_verbatim(o: &[u32], is_array: bool) -> bool {
    if o.is_empty() {
        return false;
    }
    if !is_array && o[0] != 1 {
        return false;
    }
    if is_array {
        let mut prev: i64 = -1;
        let mut i = 0;
        while i < o.len() {
            let pos = i64::from(o[i]);
            i += 1;
            if pos == prev && pos == 1 && i + 1 < o.len() && o[i + 1] == 0 {
                return true;
            }
            prev = pos;
        }
        false
    } else {
        o.len() == 2 && o[o.len() - 1] == 0
    }
}

/// Whether a token's offsets (ascending, a single string's `position + 1`) hold `offset` (v31's loop that stops at
/// the first one past it).
fn at_position(offs: &[u32], offset: usize) -> bool {
    for &off in offs {
        if off as usize == offset {
            return true;
        }
        if off as usize > offset {
            return false;
        }
    }
    false
}

/// v31 `get_exact_matches` for one id (posting_list.cpp:1282).
pub fn exact_match(offs: &[&[u32]], is_array: bool) -> bool {
    let n = offs.len();
    if n == 1 {
        return single_token_verbatim(offs[0], is_array);
    }
    if !is_array {
        for j in (0..n).rev() {
            let o = offs[j];
            if o.is_empty() {
                return false;
            }
            if j == n - 1 {
                let end = o.len();
                // `end_offset_index-2 >= 0` is unsigned in v31, so the second test always runs.
                if !(o[end - 1] == 0 && end >= 2 && o[end - 2] as usize == n) {
                    return false;
                }
            }
            if !at_position(o, j + 1) {
                return false;
            }
        }
        return true;
    }
    // Array field: one element must hold every token at its position and end with the last one.
    let mut by_index: BTreeMap<usize, (u128, bool)> = BTreeMap::new();
    for j in (0..n).rev() {
        let o = offs[j];
        let mut i = 0;
        let mut prev: i64 = -1;
        let mut has_atleast_one_last_token = false;
        let mut found_matching_index = false;
        let mut num_matching = 0usize;
        while i < o.len() {
            let pos = i64::from(o[i]);
            i += 1;
            if pos == prev {
                let array_index = o.get(i).copied().unwrap_or(0) as usize;
                if i + 1 < o.len() {
                    let next = o[i + 1];
                    if next == 0 && pos as usize == n {
                        by_index.entry(array_index).or_default().1 = true;
                        has_atleast_one_last_token = true;
                        i += 1;
                    }
                }
                if found_matching_index && j + 1 < 128 {
                    by_index.entry(array_index).or_default().0 |= 1u128 << (j + 1);
                }
                i += 1;
                prev = -1;
                found_matching_index = false;
                continue;
            }
            if pos as usize == j + 1 {
                found_matching_index = true;
                num_matching += 1;
            }
            prev = pos;
        }
        if j == n - 1 && !has_atleast_one_last_token {
            return false;
        }
        if num_matching == 0 {
            return false;
        }
    }
    by_index.values().any(|(bits, last)| bits.count_ones() as usize == n && *last)
}

/// v31 `get_prefix_matches` for one id (posting_list.cpp:1130).
pub fn prefix_match(offs: &[&[u32]], is_array: bool) -> bool {
    let n = offs.len();
    if n == 1 {
        // `is_single_token_prefix_match`: the value starts with the token.
        return offs[0].first() == Some(&1);
    }
    if !is_array {
        for j in (0..n).rev() {
            if !at_position(offs[j], j + 1) {
                return false;
            }
        }
        return true;
    }
    let mut by_index: BTreeMap<usize, u128> = BTreeMap::new();
    for j in (0..n).rev() {
        let o = offs[j];
        let mut i = 0;
        let mut prev: i64 = -1;
        let mut found = false;
        let mut num_matching = 0usize;
        while i < o.len() {
            let pos = i64::from(o[i]);
            i += 1;
            if pos == prev {
                let array_index = o.get(i).copied().unwrap_or(0) as usize;
                if found && j + 1 < 128 {
                    *by_index.entry(array_index).or_default() |= 1u128 << (j + 1);
                }
                i += 1;
                prev = -1;
                found = false;
                continue;
            }
            if pos as usize == j + 1 {
                found = true;
                num_matching += 1;
            }
            prev = pos;
        }
        if num_matching == 0 {
            return false;
        }
    }
    by_index.values().any(|bits| bits.count_ones() as usize == n)
}

/// Positions (0-based) of one token per array element, from v31 `get_offsets(its, array_token_pos)`
/// (posting_list.cpp:833).
pub fn array_token_positions(offs: &[&[u32]]) -> BTreeMap<usize, Vec<(bool, Vec<u16>)>> {
    let mut out: BTreeMap<usize, Vec<(bool, Vec<u16>)>> = BTreeMap::new();
    for o in offs {
        let mut positions: Vec<u16> = Vec::new();
        let mut prev: i64 = -1;
        let mut is_last = false;
        let mut i = 0;
        while i < o.len() {
            let pos = i64::from(o[i]);
            i += 1;
            if pos == 0 {
                is_last = true;
                i += 1;
                continue;
            }
            if pos == prev {
                if !positions.is_empty() {
                    let array_index = o.get(i).copied().unwrap_or(0) as usize;
                    is_last = false;
                    if i + 1 < o.len() && o[i + 1] == 0 {
                        is_last = true;
                        i += 1;
                    }
                    out.entry(array_index).or_default().push((is_last, std::mem::take(&mut positions)));
                }
                i += 1;
                prev = -1;
                continue;
            }
            prev = pos;
            positions.push((pos - 1) as u16);
        }
        if !positions.is_empty() {
            out.entry(0).or_default().push((is_last, positions));
        }
    }
    out
}

/// v31 `found_token_sequence` (posting_list.cpp:1720).
fn found_token_sequence(tp: &[(bool, Vec<u16>)], token_index: usize, target: u32) -> bool {
    if token_index == tp.len() {
        return true;
    }
    let mut found = false;
    let mut prev: i64 = -1;
    for &p in &tp[token_index].1 {
        if i64::from(p) < prev {
            found = false;
            break;
        }
        if u32::from(p) == target {
            found = true;
            break;
        }
        prev = i64::from(p);
    }
    found && found_token_sequence(tp, token_index + 1, target + 1)
}

/// v31 `has_phrase_match(token_positions)` (posting_list.cpp:1772).
pub fn has_phrase(tp: &[(bool, Vec<u16>)]) -> bool {
    let mut prev: i64 = -1;
    for &p in &tp[0].1 {
        if i64::from(p) < prev {
            return false;
        }
        if found_token_sequence(tp, 1, u32::from(p) + 1) {
            return true;
        }
        prev = i64::from(p);
    }
    false
}

/// v31 `get_phrase_matches` for one id (posting_list.cpp:1792).
pub fn phrase_match(offs: &[&[u32]]) -> bool {
    if offs.len() == 1 {
        return true;
    }
    array_token_positions(offs).values().any(|tp| tp.len() == offs.len() && has_phrase(tp))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ts_index::analyze::{Offsets, tokenize_string, tokenize_string_array};
    use ts_schema::{Field, types};

    fn offs_single(text: &str, q: &[&str]) -> Vec<Vec<u32>> {
        let f = Field::new("f", types::STRING, false);
        let mut o = Offsets::default();
        tokenize_string(text, &f, &[], &[], &mut o);
        q.iter().map(|t| o.get(*t).cloned().unwrap_or_default()).collect()
    }

    fn offs_array(texts: &[&str], q: &[&str]) -> Vec<Vec<u32>> {
        let f = Field::new("f", types::STRING_ARRAY, false);
        let mut o = Offsets::default();
        let v: Vec<String> = texts.iter().map(std::string::ToString::to_string).collect();
        tokenize_string_array(&v, &f, &[], &[], &mut o);
        q.iter().map(|t| o.get(*t).cloned().unwrap_or_default()).collect()
    }

    fn r(v: &[Vec<u32>]) -> Vec<&[u32]> {
        v.iter().map(Vec::as_slice).collect()
    }

    #[test]
    fn exact_single() {
        assert!(exact_match(&r(&offs_single("south africa", &["south", "africa"])), false));
        assert!(!exact_match(&r(&offs_single("south africa today", &["south", "africa"])), false));
        assert!(exact_match(&r(&offs_single("tv", &["tv"])), false));
        assert!(!exact_match(&r(&offs_single("tv show", &["tv"])), false));
    }

    #[test]
    fn exact_array() {
        assert!(exact_match(&r(&offs_array(&["new south wales", "south africa"], &["south", "africa"])), true));
        assert!(!exact_match(&r(&offs_array(&["south africa x"], &["south", "africa"])), true));
        assert!(exact_match(&r(&offs_array(&["x", "tv"], &["tv"])), true));
    }

    #[test]
    fn phrase() {
        assert!(phrase_match(&r(&offs_single("in south africa today", &["south", "africa"]))));
        assert!(!phrase_match(&r(&offs_single("africa south", &["south", "africa"]))));
    }
}
