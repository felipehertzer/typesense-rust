//! `include_fields` / `exclude_fields` on returned documents: v31 `StringUtils::split_include_exclude_fields`
//! (src/string_utils.cpp:377), `Collection::populate_include_exclude_fields` (collection.cpp:9012),
//! `extract_field_name` (:2527) and `prune_doc` (:7743).

use serde_json::{Map, Value};
use std::collections::BTreeSet;
use ts_schema::Field;

/// v31 `extract_field_name` with `handle_wildcard` and `include_id`; None when nothing matched (404).
fn extract_field_name(name: &str, fields: &[Field], enable_nested: bool) -> Option<Vec<String>> {
    if name.starts_with('$') || name == "id" {
        return Some(vec![name.to_string()]);
    }
    let is_wildcard = name.contains('*');
    let mut out = Vec::new();
    if is_wildcard && name.len() < 4 && (name == "*" || name == "i*" || name == "id*") {
        out.push("id".to_string());
    }
    let prefix = if is_wildcard { &name[..name.len() - 1] } else { name };
    // tsl::htrie_map `equal_prefix_range` walks keys in its trie order; sorted names are close enough
    // for membership, which is all include/exclude needs.
    let mut names: Vec<&Field> = fields.iter().filter(|f| f.name.starts_with(prefix)).collect();
    names.sort_by(|a, b| a.name.cmp(&b.name));
    let mut found = false;
    for f in names {
        let exact_key = f.name.len() == name.len();
        let exact_primitive = exact_key && !f.is_object();
        let text_embedding = f.type_ == ts_schema::types::FLOAT_ARRAY && f.num_dim > 0;
        if !exact_key && !is_wildcard && !f.nested {
            continue;
        }
        if exact_primitive
            || (is_wildcard && f.index)
            || text_embedding
            || (enable_nested && f.name.len() > name.len() && f.name.as_bytes()[name.len()] == b'.')
        {
            out.push(f.name.clone());
            found = true;
        }
    }
    if found { Some(out) } else { None }
}

/// v31 `populate_include_exclude_fields`: names expanded against the schema; unknown names kept as given.
pub fn expand(names: &[String], fields: &[Field], enable_nested: bool, is_exclude: bool) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for n in names {
        if is_exclude && (n == "out_of" || n == "conversation_history") {
            continue;
        }
        match extract_field_name(n, fields, enable_nested) {
            Some(v) => {
                out.extend(v);
                // An excluded parent goes as a whole, not only its expanded children: an object[]'s elements
                // stayed behind emptied (`[{},{}]`; typesense#3193).
                if is_exclude && !n.contains('*') {
                    out.insert(n.clone());
                }
            }
            None => {
                out.insert(n.clone());
            }
        }
    }
    out
}

fn has_prefix(set: &BTreeSet<String>, prefix: &str) -> bool {
    set.range(prefix.to_string()..).next().is_some_and(|s| s.starts_with(prefix))
}

/// The stored document's top-level keys a returned document can need, so the others are skipped unparsed (a
/// stored document's 384-float embedding and long texts were most of an export's or a search's time to parse).
/// A key goes only when `prune_doc` takes it out whatever it holds and nothing else reads it: no `include_fields`
/// entry starts with its root (nor, then, with the key), or `exclude_fields` names the key itself (a literal dotted
/// key survives its root's exclusion). `needed` names what else reads the stored document (highlighted, grouped
/// and reference fields): those keys and their roots stay, as do the id and the flat/reference helper keys.
pub struct StoredKeys<'a> {
    include: &'a BTreeSet<String>,
    exclude: &'a BTreeSet<String>,
    needed: BTreeSet<String>,
    /// Only the needed keys (`only`), not those the include/exclude lists keep.
    only: bool,
}

impl<'a> StoredKeys<'a> {
    pub fn new(
        include: &'a BTreeSet<String>,
        exclude: &'a BTreeSet<String>,
        needed: impl IntoIterator<Item = String>,
    ) -> Self {
        let mut set = BTreeSet::new();
        for n in needed {
            set.insert(root(&n).to_string());
            set.insert(n);
        }
        Self { include, exclude, needed: set, only: false }
    }

    /// The keys `needed` (and `id`, the flat and reference helper lists) alone: what a search reads of a hit whose
    /// document it writes from the stored text (`rawdoc`).
    pub fn only(needed: impl IntoIterator<Item = String>) -> StoredKeys<'static> {
        static NONE: BTreeSet<String> = BTreeSet::new();
        StoredKeys { only: true, ..StoredKeys::new(&NONE, &NONE, needed) }
    }

    /// No include or exclude list: every key stays (the plain parse).
    pub fn all(&self) -> bool {
        !self.only && self.include.is_empty() && self.exclude.is_empty()
    }

    pub fn keep(&self, key: &str) -> bool {
        let root = root(key);
        if key == "id"
            || key == ".flat"
            || key == ts_schema::field::REFERENCE_HELPER_FIELDS
            || key.ends_with(ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX)
            || self.needed.contains(key)
            || self.needed.contains(root)
        {
            return true;
        }
        if self.only {
            return false;
        }
        if !self.include.is_empty() && !has_prefix(self.include, root) {
            return false;
        }
        !self.exclude.contains(key)
    }
}

fn root(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

/// v31 `Collection::prune_doc` (without reference includes).
pub fn prune_doc(doc: &mut Map<String, Value>, include: &BTreeSet<String>, exclude: &BTreeSet<String>, parent: &str) {
    let keys: Vec<String> = doc.keys().cloned().collect();
    for key in keys {
        let nested = if parent.is_empty() { key.clone() } else { format!("{parent}.{key}") };
        if !include.is_empty() && !has_prefix(include, &nested) {
            doc.remove(&key);
            continue;
        }
        if exclude.contains(&nested) {
            doc.remove(&key);
            continue;
        }
        if exclude.is_empty() && !include.is_empty() && include.contains(&nested) {
            continue;
        }
        let v = doc.get_mut(&key).expect("key present");
        if let Value::Object(m) = v {
            let was_empty = m.is_empty();
            prune_doc(m, include, exclude, &nested);
            if !was_empty && m.is_empty() {
                doc.remove(&key);
            }
            continue;
        }
        if let Value::Array(a) = v {
            let was_empty = a.is_empty();
            let mut primitive = true;
            for x in a.iter_mut() {
                primitive = primitive && !x.is_object();
                if let Value::Object(m) = x {
                    prune_doc(m, include, exclude, &nested);
                }
            }
            if !was_empty && a.is_empty() {
                doc.remove(&key);
                continue;
            }
            if !primitive {
                continue;
            }
            // Deviation (v31 issue #2518): an array that was empty stays when `include_fields` names fields inside
            // it (`attributes` expands to its declared `attributes.id`); v31 dropped it, so the same document came
            // back with `attributes: []` without `include_fields` and without the key with it.
            if was_empty && has_prefix(include, &format!("{nested}.")) {
                continue;
            }
        }
        if !include.is_empty() && !include.contains(&nested) {
            doc.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(std::string::ToString::to_string).collect()
    }

    /// An empty array stays when `include_fields` names fields inside it (#2518); a non-empty one keeps only the
    /// included sub-fields, and an array with nothing included inside it goes.
    #[test]
    fn an_empty_array_with_included_sub_fields_stays() {
        let mut doc = json!({"product_id": "A", "attributes": [], "other": [], "parts": [{"id": "x", "name": "n"}]});
        let Value::Object(m) = &mut doc else { unreachable!() };
        prune_doc(m, &set(&["attributes.id", "parts.id", "product_id"]), &set(&[]), "");
        assert_eq!(doc, json!({"product_id": "A", "attributes": [], "parts": [{"id": "x"}]}));
    }

    /// Dropping the keys `StoredKeys` rejects never changes what `prune_doc` returns, and keeps what else is read.
    #[test]
    fn skipped_keys_are_ones_prune_drops() {
        let doc = json!({
            "id": "7", "title": "t", "title_alt": "a", "text": "long", "embedding": [0.1, 0.2],
            "author": {"id": 3, "name": "n"}, "author.id": 3, "original.title": "literal dotted",
            "original": {"title": "o", "text": "ot"}, "tags": [{"k": 1, "v": 2}], "type": "online",
            "publication_id": "p", "publication_id_sequence_id": 9, ".flat": ["author.id"], ".ref": ["publication_id_sequence_id"]
        });
        let Value::Object(doc) = doc else { unreachable!() };
        let cases: Vec<(BTreeSet<String>, BTreeSet<String>)> = vec![
            (set(&["id", "start_date", "author"]), set(&[])),
            (set(&["title"]), set(&[])),
            (set(&["author.id", "tags.k"]), set(&[])),
            (set(&["original.title"]), set(&[])),
            (set(&[]), set(&["embedding", "text"])),
            (set(&[]), set(&["original", "author.name"])),
            (set(&[]), set(&["original.title", "tags"])),
            (set(&["title", "text", "original"]), set(&["text", "original.text"])),
        ];
        for (include, exclude) in &cases {
            for needed in [vec![], vec!["text".to_string()], vec!["original.text".to_string(), "type".to_string()]] {
                let keys = StoredKeys::new(include, exclude, needed.clone());
                let mut full = doc.clone();
                prune_doc(&mut full, include, exclude, "");
                let mut partial: Map<String, Value> =
                    doc.iter().filter(|(k, _)| keys.keep(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
                prune_doc(&mut partial, include, exclude, "");
                assert_eq!(full, partial, "include {include:?} exclude {exclude:?} needed {needed:?}");
                for n in &needed {
                    let root = n.split('.').next().unwrap();
                    assert!(keys.keep(n) && keys.keep(root), "{n} needed");
                }
                for k in ["id", ".flat", ".ref", "publication_id_sequence_id"] {
                    assert!(keys.keep(k), "{k} always kept");
                }
            }
        }
        // Something is skipped at all: the excluded embedding, everything outside an include.
        let (inc, exc) = (set(&[]), set(&["embedding"]));
        assert!(!StoredKeys::new(&inc, &exc, vec![]).keep("embedding"));
        let (inc, exc) = (set(&["title"]), set(&[]));
        let keys = StoredKeys::new(&inc, &exc, vec![]);
        assert!(!keys.keep("text") && !keys.keep("original") && !keys.keep("title_alt") && keys.keep("title"));
    }
}
