//! Documents written straight from their stored JSON, without a `Value` tree: an export's lines when nothing is
//! added to them and each top-level key is kept or dropped whole.
//!
//! The store holds each document as `ts_json` (or v31's nlohmann `dump()`) wrote it: keys sorted bytewise, no
//! spaces, numbers and escapes in nlohmann's form. A kept value's text is then exactly what parsing it and writing
//! it again gives, so it is copied; only the top-level keys are looked at. Skipping a value is a scan of its bytes
//! (a document's 384 embedding floats were parsed one by one to be skipped, 12% of an export).

use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeSet;

/// A top-level member of a stored document: its key (decoded) and its value's JSON text.
#[derive(Debug)]
pub struct Member<'a> {
    pub key: Cow<'a, str>,
    pub value: &'a [u8],
}

/// Which top-level keys a document keeps, when `prune_doc` keeps or drops each one whole: no `include_fields` or
/// `exclude_fields`, or only one of them, naming only top-level keys (a dotted name prunes inside a value, and
/// both lists together prune inside kept objects).
#[derive(Debug, Clone, Copy)]
pub enum Keep<'a> {
    All,
    Include(&'a BTreeSet<String>),
    Exclude(&'a BTreeSet<String>),
}

impl<'a> Keep<'a> {
    pub fn plan(include: &'a BTreeSet<String>, exclude: &'a BTreeSet<String>) -> Option<Self> {
        let flat = |s: &BTreeSet<String>| s.iter().all(|n| !n.contains('.'));
        match (include.is_empty(), exclude.is_empty()) {
            (true, true) => Some(Keep::All),
            (false, true) if flat(include) => Some(Keep::Include(include)),
            (true, false) if flat(exclude) => Some(Keep::Exclude(exclude)),
            _ => None,
        }
    }

    fn keeps(&self, key: &str) -> bool {
        match self {
            Keep::All => true,
            Keep::Include(i) => i.contains(key),
            Keep::Exclude(e) => !e.contains(key),
        }
    }
}

/// Writes the stored document `b` as an export writes it: the keys `.flat` and `.ref` list (and those two) left out,
/// `keep` applied, the rest in key order. False (nothing written) when `b` is not a JSON object.
pub fn write_document(b: &[u8], keep: Keep<'_>, out: &mut String) -> bool {
    let Some(members) = members(b) else { return false };
    let mut drop: Vec<String> = Vec::new();
    for m in &members {
        if (m.key == ".flat" || m.key == ts_schema::field::REFERENCE_HELPER_FIELDS)
            && let Ok(Value::Array(names)) = serde_json::from_slice::<Value>(m.value)
        {
            drop.extend(names.into_iter().filter_map(|n| match n {
                Value::String(s) => Some(s),
                _ => None,
            }));
        }
    }
    let mut kept: Vec<&Member<'_>> = members
        .iter()
        .filter(|m| {
            m.key != ".flat" && m.key != ts_schema::field::REFERENCE_HELPER_FIELDS && !drop.iter().any(|d| *d == m.key)
        })
        .filter(|m| keep.keeps(&m.key))
        .collect();
    // In key order (a stored document is already), a repeated key's last value kept (as a map would).
    if !kept.is_sorted_by(|a, b| a.key < b.key) {
        kept.sort_by(|a, b| a.key.cmp(&b.key));
        let mut deduped: Vec<&Member<'_>> = Vec::with_capacity(kept.len());
        for m in kept {
            match deduped.last_mut() {
                Some(last) if last.key == m.key => *last = m,
                _ => deduped.push(m),
            }
        }
        kept = deduped;
    }
    out.reserve(b.len());
    out.push('{');
    for (i, m) in kept.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        ts_json::write_str(out, &m.key);
        out.push(':');
        // Valid UTF-8: `members` checked the whole document.
        out.push_str(std::str::from_utf8(m.value).unwrap_or_default());
    }
    out.push('}');
    true
}

/// The members of the JSON object `b` in order, None when `b` is not one: the bytes must be UTF-8, strings end
/// and their escapes are JSON's, containers balance, and other values are numbers or literals.
pub fn members(b: &[u8]) -> Option<Vec<Member<'_>>> {
    std::str::from_utf8(b).ok()?;
    let mut out = Vec::new();
    let mut i = ws(b, 0);
    if b.get(i) != Some(&b'{') {
        return None;
    }
    i = ws(b, i + 1);
    if b.get(i) == Some(&b'}') {
        return (ws(b, i + 1) == b.len()).then_some(out);
    }
    loop {
        if b.get(i) != Some(&b'"') {
            return None;
        }
        let end = string_end(b, i)?;
        let raw = &b[i + 1..end - 1];
        let key: Cow<'_, str> = if raw.contains(&b'\\') {
            Cow::Owned(serde_json::from_slice::<String>(&b[i..end]).ok()?)
        } else {
            Cow::Borrowed(std::str::from_utf8(raw).ok()?)
        };
        i = ws(b, end);
        if b.get(i) != Some(&b':') {
            return None;
        }
        i = ws(b, i + 1);
        let v_end = value_end(b, i)?;
        out.push(Member { key, value: &b[i..v_end] });
        i = ws(b, v_end);
        match b.get(i) {
            Some(b',') => i = ws(b, i + 1),
            Some(b'}') => return (ws(b, i + 1) == b.len()).then_some(out),
            _ => return None,
        }
    }
}

fn ws(b: &[u8], mut i: usize) -> usize {
    while matches!(b.get(i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        i += 1;
    }
    i
}

/// The end (past the closing quote) of the string opening at `i`.
fn string_end(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    loop {
        match *b.get(j)? {
            b'"' => return Some(j + 1),
            b'\\' => match *b.get(j + 1)? {
                b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => j += 2,
                b'u' if b.get(j + 2..j + 6)?.iter().all(u8::is_ascii_hexdigit) => j += 6,
                _ => return None,
            },
            0x00..=0x1F => return None,
            _ => j += 1,
        }
    }
}

/// The end of the value starting at `i`.
fn value_end(b: &[u8], i: usize) -> Option<usize> {
    match *b.get(i)? {
        b'"' => string_end(b, i),
        b'{' | b'[' => {
            // Containers by a stack of their closers, strings skipped whole.
            let mut stack = vec![if b[i] == b'{' { b'}' } else { b']' }];
            let mut j = i + 1;
            while let Some(&close) = stack.last() {
                match *b.get(j)? {
                    b'"' => {
                        j = string_end(b, j)?;
                        continue;
                    }
                    b'{' => stack.push(b'}'),
                    b'[' => stack.push(b']'),
                    c @ (b'}' | b']') => {
                        if c != close {
                            return None;
                        }
                        stack.pop();
                    }
                    c if c.is_ascii_digit()
                        || matches!(
                            c,
                            b'-' | b'+' | b'.' | b'e' | b'E' | b',' | b':' | b' ' | b'\t' | b'\n' | b'\r'
                        ) => {}
                    b't' | b'f' | b'n' => {
                        let lit: &[u8] = match b[j] {
                            b't' => b"true",
                            b'f' => b"false",
                            _ => b"null",
                        };
                        if !b[j..].starts_with(lit) {
                            return None;
                        }
                        j += lit.len();
                        continue;
                    }
                    _ => return None,
                }
                j += 1;
            }
            Some(j)
        }
        b't' | b'f' | b'n' => {
            let lit: &[u8] = match b[i] {
                b't' => b"true",
                b'f' => b"false",
                _ => b"null",
            };
            b[i..].starts_with(lit).then_some(i + lit.len())
        }
        c if c.is_ascii_digit() || c == b'-' => {
            let mut j = i + 1;
            while b.get(j).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.' | b'e' | b'E')) {
                j += 1;
            }
            Some(j)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(std::string::ToString::to_string).collect()
    }

    /// What an export wrote for the document through a `Value` tree (`Collection::parse_stored`, the helper
    /// fields removed, `prune_doc`, `ts_json`).
    fn through_values(b: &[u8], include: &BTreeSet<String>, exclude: &BTreeSet<String>) -> Option<String> {
        let Ok(Value::Object(mut doc)) = serde_json::from_slice::<Value>(b) else { return None };
        ts_schema::remove_flat_fields(&mut doc);
        ts_schema::remove_reference_helper_fields(&mut doc);
        crate::prune::prune_doc(&mut doc, include, exclude, "");
        Some(ts_json::to_string(&Value::Object(doc)))
    }

    /// Stored documents (as `ts_json` writes them) give the bytes of the `Value` path for every plan: nested
    /// objects and arrays, escapes and other scripts in keys and values, floats, big integers, empty containers,
    /// dotted keys listed in `.flat`, reference helpers listed in `.ref`, an embedding.
    #[test]
    fn stored_documents_write_as_through_values() {
        let docs = vec![
            json!({"id": "1", "title": "Tuna \"cheese\" \\ burgers\n\t\u{1}", "text": "é€😀 \u{2028}", "n": 12, "f": 0.1,
                   "big": 18446744073709551615u64, "neg": -7, "e": 1e16, "small": 1e-5, "b": true, "z": null,
                   "author": {"id": 3, "name": "n", "tags": ["x", {"k": [1, 2.5]}]}, "author.id": 3, "author.name": "n",
                   ".flat": ["author.id", "author.name"], "embedding": (0..384).map(|i| (i as f64) * 0.001 - 0.19).collect::<Vec<_>>(),
                   "sector_sequence_id": 7, ".ref": ["sector_sequence_id"], "empty": {}, "none": [], "k\"ey": "v", "ключ": "значение"}),
            json!({"id": "2"}),
            json!({"id": "3", "nested": {"a": {"b": {"c": [[], [{}], "s"]}}}, ".flat": "not a list", ".ref": [1, "x"], "x": 1}),
        ];
        let plans: Vec<(BTreeSet<String>, BTreeSet<String>)> = vec![
            (set(&[]), set(&[])),
            (set(&["id", "title", "author", "f"]), set(&[])),
            (set(&[]), set(&["embedding", "text", "missing"])),
            (set(&["id", "k\"ey", "ключ", "empty", "none"]), set(&[])),
            (set(&["nope"]), set(&[])),
        ];
        for d in &docs {
            let b = ts_json::to_string(d);
            for (inc, exc) in &plans {
                let keep = Keep::plan(inc, exc).expect("a plan");
                let mut out = String::new();
                assert!(write_document(b.as_bytes(), keep, &mut out));
                assert_eq!(Some(out), through_values(b.as_bytes(), inc, exc), "{b} {inc:?} {exc:?}");
            }
        }
        // Spaces between tokens and keys out of order (not what the store holds) still read the same.
        let b = br#" { "b" : [ 1 , 2 ] , "a" : { "y" : 1 , "x" : 2 } , "a" : "last" } "#;
        let mut out = String::new();
        assert!(write_document(b, Keep::All, &mut out));
        assert_eq!(out, r#"{"a":"last","b":[ 1 , 2 ]}"#);
    }

    /// Dotted names, or both lists, leave the `Value` path to prune inside values.
    #[test]
    fn plans_only_for_whole_top_level_keys() {
        let (e, i, d) = (set(&[]), set(&["a"]), set(&["a.b"]));
        assert!(Keep::plan(&e, &e).is_some() && Keep::plan(&i, &e).is_some() && Keep::plan(&e, &i).is_some());
        assert!(Keep::plan(&d, &e).is_none() && Keep::plan(&e, &d).is_none() && Keep::plan(&i, &i).is_none());
    }

    /// Bytes that are not a JSON object are refused, as a parse refuses them.
    #[test]
    fn not_an_object_is_refused() {
        for bad in [
            &b""[..],
            b"[]",
            b"\"s\"",
            b"{",
            b"{\"a\"}",
            b"{\"a\":}",
            b"{\"a\":1,}",
            b"{\"a\":[1,2}",
            b"{\"a\":{]}",
            b"{\"a\":\"x}",
            b"{\"a\":\"\\q\"}",
            b"{\"a\":\"\\u12g4\"}",
            b"{\"a\":tru}",
            b"{\"a\":1}x",
            b"{\"a\":\"\x01\"}",
            b"{\"a\":\"\xff\"}",
            b"{a:1}",
        ] {
            let mut out = String::new();
            assert!(!write_document(bad, Keep::All, &mut out), "{:?}", String::from_utf8_lossy(bad));
            assert!(out.is_empty());
        }
        let mut out = String::new();
        assert!(write_document(b"{}", Keep::All, &mut out) && out == "{}");
    }
}
