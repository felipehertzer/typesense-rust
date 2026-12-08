//! Turning field values into tokens and offsets, as v31 does before indexing
//! (`Index::compute_token_offsets_facets`, `tokenize_string`, `tokenize_string_array`; src/index.cpp:300, 1333, 1361).
//!
//! Offsets layout (kept as v31 has it, ranking and highlighting read it):
//! - single string: each occurrence's `token_index + 1`; the last token of the text also gets a trailing 0.
//! - string array, per element: each occurrence's position, then for every token of the element (in sorted
//!   order) its last position repeated and the element index; the element's last token then gets a 0.

use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use ts_schema::{Field, types};
use ts_text::{Possessive, Tokenizer, TokenizerOptions};

/// Token → its offsets in one field of one document. FxHash: a document's tokens are hashed once each, and SipHash
/// was the larger part of an import's hashing.
pub type Offsets = HashMap<String, Vec<u32>, rustc_hash::FxBuildHasher>;

/// Not in v31: a `case_sensitive` field is also indexed as written, in a text field named as the field with this
/// suffix: every word under its spelling (`cased_form`, unstemmed; a possessive also under its word's, `cased_forms`),
/// at the positions the field gives it (same offsets layout). Searching it is searching the field case-sensitively (`caseSensitive:` in a boolean query, the
/// `case_sensitive` search parameter for `q`).
pub const CASE_SUFFIX: &str = "\u{1}case";

/// The text field holding `field`'s words as written (`CASE_SUFFIX`).
pub fn case_field(field: &str) -> String {
    format!("{field}{CASE_SUFFIX}")
}

/// How a word was written, compared by `caseSensitive:`: its letters and digits (and indexed symbols) with their
/// case, the rest left out (`U.S.` is `US`, `Contoso's` and `Contoso’s` are `Contosos`). Accents go as the default
/// locale's tokens drop them, the capitals kept (`Café` is `Cafe`): case tells words apart, accents do not, for the
/// capitalised forms as for the lowercase ones (which are the token's).
pub fn cased_form(original: &str, symbols: &[u8]) -> String {
    cased_forms(original, symbols).0
}

/// `cased_form`, and the spelling of its word when it is a possessive (`Contoso’s`: `Contosos` and `Contoso`,
/// `ts_text::Possessive`), which the index also holds at its position.
pub fn cased_forms(original: &str, symbols: &[u8]) -> (String, Option<String>) {
    let mut out = String::with_capacity(original.len());
    let mut possessive = Possessive::default();
    for c in original.chars() {
        let before = out.len();
        if c.is_ascii() {
            if c.is_ascii_alphanumeric() || symbols.contains(&(c as u8)) {
                out.push(c);
            }
        } else if c.is_alphanumeric() {
            match ts_text::transliterated(c) {
                Some(t) if c.is_uppercase() => out.push_str(&t.to_uppercase()),
                Some(t) => out.push_str(&t),
                None => out.push(c),
            }
        }
        possessive.read(c, before, out.len());
    }
    let word = possessive.finish().map(|n| out[..n].to_owned());
    (out, word)
}

/// Not in v31: the sort column (`Index::sort`) of an `ingress` string field's first paragraph is the field's name with
/// this suffix: per document whose text has a line break after its first words, the index of the first token past it.
/// A document without one is all first paragraph.
pub const LEAD_SUFFIX: &str = "\u{1}lead";

/// The column of `field`'s first-paragraph ends (`LEAD_SUFFIX`).
pub fn lead_column(field: &str) -> String {
    format!("{field}{LEAD_SUFFIX}")
}

/// The index of the first token after the first paragraph of `text` (up to its first line break past some words),
/// None when nothing follows that break.
pub fn lead_end(text: &str, field: &Field, symbols: &[u8], separators: &[u8]) -> Option<u32> {
    let begin = text.find(|c: char| !c.is_whitespace())?;
    let brk = begin + text[begin..].find(['\n', '\r'])?;
    if text[brk..].trim().is_empty() {
        return None;
    }
    let (symbols, separators) = field_chars(field, symbols, separators);
    let mut end = 0u32;
    tokens_of(&text[..brk], field, &symbols, &separators, |_, idx, _, _| end = idx as u32 + 1);
    Some(end)
}

/// The field's own symbols and separators, else the collection's.
pub fn field_chars(field: &Field, symbols: &[u8], separators: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let symbols: Vec<u8> = if field.symbols_to_index.is_empty() {
        symbols.to_vec()
    } else {
        field.symbols_to_index.iter().map(|c| *c as u8).collect()
    };
    let separators: Vec<u8> = if field.token_separators.is_empty() {
        separators.to_vec()
    } else {
        field.token_separators.iter().map(|c| *c as u8).collect()
    };
    (symbols, separators)
}

/// The terms of `text` for its field (`case` false), or for the field's `case_field` (`case` true: each word's
/// spelling), with their token indexes. A possessive's word follows its term at the same index, flagged
/// (`ts_text::Possessive`).
fn keys_of(
    text: &str,
    field: &Field,
    symbols: &[u8],
    separators: &[u8],
    case: bool,
    mut each: impl FnMut(String, usize, bool),
) {
    if !case {
        return tokens_of(text, field, symbols, separators, |t, idx, _, word| {
            each(t, idx, false);
            if let Some(w) = word {
                each(w, idx, true);
            }
        });
    }
    let max = field.truncate_len as usize;
    let cut = |mut spelling: String| {
        if max > 0 && spelling.len() > max {
            let mut end = max;
            while !spelling.is_char_boundary(end) {
                end -= 1;
            }
            spelling.truncate(end);
        }
        spelling
    };
    tokens_of(text, field, symbols, separators, |_, idx, span, _| {
        let Some(original) = text.get(span.0..=span.1) else { return };
        let (spelling, word) = cased_forms(original, symbols);
        let spelling = cut(spelling);
        let word = word.map(cut).filter(|w| !w.is_empty() && *w != spelling);
        if !spelling.is_empty() {
            each(spelling, idx, false);
        }
        if let Some(w) = word {
            each(w, idx, true);
        }
    });
}

/// Each token with its index, its span and the possessive's word (`Tokenizer::possessive_word`).
fn tokens_of(
    text: &str,
    field: &Field,
    symbols: &[u8],
    separators: &[u8],
    mut each: impl FnMut(String, usize, (usize, usize), Option<String>),
) {
    let opts = TokenizerOptions {
        normalize: true,
        no_op: !field.is_string(),
        locale: &field.locale,
        symbols_to_index: symbols,
        separators,
        stemmer: field.stemmer.get(),
        ..Default::default()
    };
    let Ok(mut tok) = Tokenizer::new(text, opts) else { return };
    let max = field.truncate_len as usize;
    // v31 `token.erase(truncate_len)` cuts bytes.
    let cut = |s: &str| {
        if max > 0 && s.len() > max { String::from_utf8_lossy(&s.as_bytes()[..max]).into_owned() } else { s.to_owned() }
    };
    while let Some(at) = tok.advance() {
        if tok.text().is_empty() {
            continue;
        }
        let s = cut(tok.text());
        let word = tok.possessive_word().map(cut).filter(|w| *w != s);
        each(s, at.index, (at.start, at.end), word);
    }
}

/// v31 `Index::tokenize_string`.
pub fn tokenize_string(text: &str, field: &Field, symbols: &[u8], separators: &[u8], out: &mut Offsets) {
    string_keys(text, field, symbols, separators, false, out);
}

fn string_keys(text: &str, field: &Field, symbols: &[u8], separators: &[u8], case: bool, out: &mut Offsets) {
    // The last token, and the word at its position when it is a possessive: both end the text.
    let mut last: Option<String> = None;
    let mut last_word: Option<String> = None;
    keys_of(text, field, symbols, separators, case, |tok, idx, word| {
        // A token seen before takes no copy of its text (most of a long text's occurrences).
        match out.get_mut(tok.as_str()) {
            Some(v) => v.push(idx as u32 + 1),
            None => {
                out.insert(tok.clone(), vec![idx as u32 + 1]);
            }
        }
        if word {
            last_word = Some(tok);
        } else {
            last = Some(tok);
            last_word = None;
        }
    });
    if !out.is_empty() {
        for l in [last, last_word].into_iter().flatten() {
            out.entry(l).or_default().push(0);
        }
    }
}

/// v31 `Index::tokenize_string_array`.
pub fn tokenize_string_array(strings: &[String], field: &Field, symbols: &[u8], separators: &[u8], out: &mut Offsets) {
    string_array_keys(strings, field, symbols, separators, false, out);
}

fn string_array_keys(
    strings: &[String],
    field: &Field,
    symbols: &[u8],
    separators: &[u8],
    case: bool,
    out: &mut Offsets,
) {
    for (array_index, s) in strings.iter().enumerate() {
        let mut token_set: BTreeSet<String> = BTreeSet::new();
        let mut last: Option<String> = None;
        let mut last_word: Option<String> = None;
        keys_of(s, field, symbols, separators, case, |tok, idx, word| {
            out.entry(tok.clone()).or_default().push(idx as u32 + 1);
            token_set.insert(tok.clone());
            if word {
                last_word = Some(tok);
            } else {
                last = Some(tok);
                last_word = None;
            }
        });
        if token_set.is_empty() {
            continue;
        }
        for t in &token_set {
            let v = out.get_mut(t).expect("token present");
            let lastv = *v.last().expect("non-empty");
            v.push(lastv);
            v.push(array_index as u32);
        }
        for l in [last, last_word].into_iter().flatten() {
            out.entry(l).or_default().push(0);
        }
    }
}

/// `std::to_string(bool)` is "1"/"0".
fn bool_str(b: bool) -> String {
    if b { "1".into() } else { "0".into() }
}

pub use ts_json::cnum::float_to_str;

/// The token offsets v31 computes for one field of a document (`compute_token_offsets_facets`).
/// None when the field has no tokens to index.
pub fn field_offsets(
    doc: &serde_json::Map<String, Value>,
    field: &Field,
    symbols: &[u8],
    separators: &[u8],
) -> Option<Offsets> {
    let v = doc.get(&field.name)?;
    if !field.index {
        return None;
    }
    let (symbols, separators) = field_chars(field, symbols, separators);
    let mut out = Offsets::default();
    if field.facet && !field.is_string() && !field.is_geopoint() {
        if field.is_array() {
            let strings: Vec<String> = v
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| match field.type_.as_str() {
                    types::INT32_ARRAY => (x.as_i64().unwrap_or(0) as i32).to_string(),
                    types::INT64_ARRAY => x.as_i64().unwrap_or(0).to_string(),
                    types::FLOAT_ARRAY => float_to_str(x.as_f64().unwrap_or(0.0) as f32),
                    types::BOOL_ARRAY => bool_str(x.as_bool().unwrap_or(false)),
                    _ => String::new(),
                })
                .collect();
            tokenize_string_array(&strings, field, &symbols, &separators, &mut out);
        } else {
            let text = match field.type_.as_str() {
                types::INT32 => (v.as_i64().unwrap_or(0) as i32).to_string(),
                types::INT64 => v.as_i64().unwrap_or(0).to_string(),
                types::FLOAT => float_to_str(v.as_f64().unwrap_or(0.0) as f32),
                types::BOOL => bool_str(v.as_bool().unwrap_or(false)),
                _ => String::new(),
            };
            tokenize_string(&text, field, &symbols, &separators, &mut out);
        }
    }
    if field.type_ == types::STRING {
        if let Some(s) = v.as_str() {
            tokenize_string(s, field, &symbols, &separators, &mut out);
        }
    } else if field.type_ == types::STRING_ARRAY {
        let strings: Vec<String> =
            v.as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        tokenize_string_array(&strings, field, &symbols, &separators, &mut out);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// The offsets of a `case_sensitive` string field's `case_field` for a document (`CASE_SUFFIX`). None when the
/// field is not case-sensitive or has no words.
pub fn case_offsets(
    doc: &serde_json::Map<String, Value>,
    field: &Field,
    symbols: &[u8],
    separators: &[u8],
) -> Option<Offsets> {
    if !field.case_sensitive || !field.index {
        return None;
    }
    let v = doc.get(&field.name)?;
    let (symbols, separators) = field_chars(field, symbols, separators);
    let mut out = Offsets::default();
    if field.type_ == types::STRING {
        string_keys(v.as_str()?, field, &symbols, &separators, true, &mut out);
    } else if field.type_ == types::STRING_ARRAY {
        let strings: Vec<String> =
            v.as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        string_array_keys(&strings, field, &symbols, &separators, true, &mut out);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// v31 `Index::tokenize_string_field` (index.cpp:7746): the tokens to remove for a string field (its
/// `case_field`'s with `case`).
pub fn string_field_tokens(v: &Value, field: &Field, symbols: &[u8], separators: &[u8], case: bool) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut push = |s: &str| keys_of(s, field, symbols, separators, case, |t, _, _| tokens.push(t));
    match v {
        Value::String(s) => push(s),
        Value::Array(a) => {
            for x in a {
                if let Some(s) = x.as_str() {
                    push(s);
                }
            }
        }
        _ => {}
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn single_string_offsets() {
        let f = Field::new("title", types::STRING, false);
        let mut out = Offsets::default();
        tokenize_string("the cat the end", &f, &[], &[], &mut out);
        assert_eq!(out["the"], vec![1, 3]);
        assert_eq!(out["cat"], vec![2]);
        assert_eq!(out["end"], vec![4, 0]);
    }

    #[test]
    fn array_offsets() {
        let f = Field::new("tags", types::STRING_ARRAY, false);
        let mut out = Offsets::default();
        tokenize_string_array(&["a b".into(), "b".into()], &f, &[], &[], &mut out);
        // element 0: a@1 b@2; then per token: last pos + index 0; last token b gets 0
        // element 1: b@1; then b: 1, 1; then 0
        assert_eq!(out["a"], vec![1, 1, 0]);
        assert_eq!(out["b"], vec![2, 2, 0, 0, 1, 1, 1, 0]);
    }

    #[test]
    fn numeric_facet_tokens() {
        let mut f = Field::new("n", types::INT64, true);
        f.facet = true;
        let doc = json!({"n": 42}).as_object().unwrap().clone();
        let o = field_offsets(&doc, &f, &[], &[]).unwrap();
        assert_eq!(o["42"], vec![1, 0]);
    }
}
