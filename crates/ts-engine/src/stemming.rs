//! v31 `StemmerManager`'s stemming dictionaries (src/stemmer_manager.cpp) and the stemmer each field uses
//! (`field::stemmer`, include/field.h:180).
//!
//! A dictionary maps words to roots (`$SD_<name>` in the store: `{"id", "words": [{"word", "root"}]}`). A
//! field with `stem_dictionary` stems its tokens through it, at indexing and in queries: a word in the
//! dictionary becomes its root, any other stays as it is. The listings follow v31's `spp::sparse_hash_map`
//! order ([`SppHashMap`]).
//!
//! Where v31 is wrong the Rust manager does it right:
//! - v31 keeps one stemmer per locale, made by the first field that asks: fields of one locale share the first
//!   one's dictionary (or its lack of one). Here each field gets its own dictionary's stemmer.
//! - v31 caches the last 20 stems of a stemmer, so a word whose root an import changed keeps the old root
//!   for a while. Here a lookup always reads the dictionary.
//! - an import whose line N is bad leaves lines 1..N-1 in memory but not in the store (gone at the next
//!   restart); here a bad import changes nothing. A non-string `word` or `root` throws in v31; here it is a 400.
//! - an import is an upsert: a word imported again takes its new root (v31 kept the first one: typesense#2594).
//!   Documents indexed before keep the stems they were indexed with until written again, as after any analyzer
//!   change.

use crate::sparsepp::SppHashMap;
use serde_json::{Value, json};
use std::sync::{Arc, RwLock};
use ts_schema::{ApiError, ApiResult, Field, StemmerRef};
use ts_store::Store;

/// v31 `StemmerManager::STEMMING_DICTIONARY_PREFIX`.
pub const STEMMING_DICTIONARY_PREFIX: &str = "$SD";

fn key(name: &str) -> String {
    format!("{STEMMING_DICTIONARY_PREFIX}_{name}")
}

/// The stemming dictionaries (v31 `StemmerManager::stem_dictionaries`).
pub struct StemDictionaries {
    store: Option<Arc<Store>>,
    dicts: RwLock<SppHashMap<SppHashMap<String>>>,
    /// Per dictionary, each word as the tokenizer normalizes it (lowercased, transliterated: `mjólkina` → `mjolkina`)
    /// → its root normalized so too, None when two of its words normalize alike with different roots. The tokens a
    /// dictionary stems are normalized before, so a word with accents never matched as written (typesense#3118).
    normalized: RwLock<std::collections::HashMap<String, std::collections::HashMap<String, Option<String>>>>,
}

/// A dictionary spelling as the default tokenizer normalizes it; None when it is not one token.
fn normalized_word(word: &str) -> Option<String> {
    let opts = ts_text::TokenizerOptions { normalize: true, ..Default::default() };
    let mut tokens = ts_text::Tokenizer::new(word, opts).ok()?.map(|t| t.text);
    let first = tokens.next()?;
    tokens.next().is_none().then_some(first)
}

impl StemDictionaries {
    /// The dictionaries in the store (v31 `CollectionManager::load`, collection_manager.cpp:670).
    pub fn open(store: Arc<Store>) -> ApiResult<Self> {
        let me =
            Self { store: Some(store.clone()), dicts: RwLock::new(SppHashMap::new()), normalized: RwLock::default() };
        for kv in store.scan_prefix(format!("{STEMMING_DICTIONARY_PREFIX}_")) {
            let (_, v) = kv.map_err(|e| ApiError::new(500, e.to_string()))?;
            let Ok(dict) = serde_json::from_slice::<Value>(&v) else { continue };
            let Some(name) = dict.get("id").and_then(Value::as_str) else { continue };
            let lines: Vec<String> =
                dict["words"].as_array().map_or_default(|w| w.iter().map(ts_json::to_string).collect());
            let _ = me.upsert_inner(name, &lines, false);
        }
        Ok(me)
    }

    /// Dictionaries kept in memory only.
    pub fn in_memory() -> Self {
        Self { store: None, dicts: RwLock::new(SppHashMap::new()), normalized: RwLock::default() }
    }

    /// v31 `upsert_stemming_dictionary`: the lines (`{"word", "root"}`) upserted into the dictionary: a word it has
    /// takes the new root in its place (typesense#2594; v31 kept the old root), the other words stay.
    pub fn upsert(&self, name: &str, lines: &[String]) -> ApiResult<()> {
        self.upsert_inner(name, lines, true)
    }

    fn upsert_inner(&self, name: &str, lines: &[String], write_to_store: bool) -> ApiResult<()> {
        if lines.is_empty() {
            return Err(ApiError::bad_request("Invalid dictionary format."));
        }
        let mut pairs = Vec::with_capacity(lines.len());
        for line in lines {
            let Ok(v) = ts_json::nl::parse(line.as_bytes()) else {
                return Err(ApiError::bad_request("Invalid dictionary format."));
            };
            let (Some(word), Some(root)) = (v.get("word"), v.get("root")) else {
                return Err(ApiError::bad_request("dictionary lines should contain `word` and `root` values."));
            };
            let (Some(word), Some(root)) = (word.as_str(), root.as_str()) else {
                return Err(ApiError::bad_request("dictionary `word` and `root` values should be strings."));
            };
            pairs.push((word.to_string(), root.to_string()));
        }
        let mut dicts = self.dicts.write().expect("stemming dictionaries");
        let dict = dicts.get_or_insert_with(name, SppHashMap::new);
        for (word, root) in pairs {
            match dict.get_mut(&word) {
                Some(r) => *r = root,
                None => {
                    dict.emplace(word, root);
                }
            }
        }
        let mut norm: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
        for (word, root) in dict.iter() {
            let (Some(w), Some(r)) = (normalized_word(word), normalized_word(root)) else { continue };
            norm.entry(w)
                .and_modify(|e| {
                    if e.as_ref() != Some(&r) {
                        *e = None;
                    }
                })
                .or_insert(Some(r));
        }
        self.normalized.write().expect("stemming dictionaries").insert(name.to_string(), norm);
        if write_to_store && let Some(store) = &self.store {
            let words: Vec<Value> = dict.iter().map(|(w, r)| json!({"word": w, "root": r})).collect();
            store
                .insert(key(name), ts_json::to_string(&json!({"id": name, "words": words})))
                .map_err(|_| ApiError::new(500, "Unable to insert into store."))?;
        }
        Ok(())
    }

    /// v31 `get_normalized_word`: the word's root, if the dictionary has the word; else, the word being a normalized
    /// token, the root of the dictionary word it normalizes from (typesense#3118).
    pub fn root(&self, name: &str, word: &str) -> Option<String> {
        if let Some(r) = self.dicts.read().expect("stemming dictionaries").get(name)?.get(word) {
            return Some(r.clone());
        }
        self.normalized.read().expect("stemming dictionaries").get(name)?.get(word).cloned().flatten()
    }

    /// v31 `get_stemming_dictionaries`: `{"dictionaries": [names]}`.
    pub fn list(&self) -> Value {
        let dicts = self.dicts.read().expect("stemming dictionaries");
        let names: Vec<&String> = dicts.iter().map(|(k, _)| k).collect();
        json!({"dictionaries": names})
    }

    /// v31 `get_stemming_dictionary`: `{"id", "words": [{"word", "root"}]}`.
    /// `{"id": …, "words": [{"root": …, "word": …}, …]}` as JSON text (keys sorted, as v31 writes them), written as it
    /// is read (a `Value` tree of every word was most of the request).
    pub fn get(&self, name: &str) -> Option<String> {
        let dicts = self.dicts.read().expect("stemming dictionaries");
        let dict = dicts.get(name)?;
        let mut out = String::with_capacity(32 + dict.len() * 40);
        out.push_str("{\"id\":");
        ts_json::write_str(&mut out, name);
        out.push_str(",\"words\":[");
        for (i, (w, r)) in dict.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"root\":");
            ts_json::write_str(&mut out, r);
            out.push_str(",\"word\":");
            ts_json::write_str(&mut out, w);
            out.push('}');
        }
        out.push_str("]}");
        Some(out)
    }

    /// v31 `del_stemming_dictionary`: nothing to do for an unknown name.
    pub fn delete(&self, name: &str) -> ApiResult<()> {
        let mut dicts = self.dicts.write().expect("stemming dictionaries");
        self.normalized.write().expect("stemming dictionaries").remove(name);
        if dicts.remove(name).is_some()
            && let Some(store) = &self.store
            && store.remove(key(name)).is_err()
        {
            return Err(ApiError::new(500, "Unable to delete from store."));
        }
        Ok(())
    }

    /// v31 `delete_all_stemming_dictionaries`.
    pub fn delete_all(&self) {
        let mut dicts = self.dicts.write().expect("stemming dictionaries");
        if let Some(store) = &self.store {
            for (name, _) in dicts.iter() {
                let _ = store.remove(key(name));
            }
        }
        dicts.clear();
        self.normalized.write().expect("stemming dictionaries").clear();
    }
}

/// v31 `Stemmer` built with a dictionary name: the word's root, else the word.
struct DictionaryStemmer {
    dicts: Arc<StemDictionaries>,
    name: String,
}

impl ts_text::Stemmer for DictionaryStemmer {
    fn stem(&self, word: &str) -> String {
        self.dicts.root(&self.name, word).unwrap_or_else(|| word.to_string())
    }
}

/// v31 `Stemmer` without a dictionary: libstemmer's for the locale (`ts_snowball`).
struct SnowballStemmer(ts_snowball::Stemmer);

impl ts_text::Stemmer for SnowballStemmer {
    fn stem(&self, word: &str) -> String {
        self.0.stem(word)
    }
}

/// v31 `StemmerManager::get_stemmer(language, "")`: Snowball for the locale, "" and "de_en" meaning English.
pub fn snowball(locale: &str) -> Option<Arc<dyn ts_text::Stemmer>> {
    let language = if locale.is_empty() || locale == "de_en" { "english" } else { locale };
    ts_snowball::Stemmer::new(language).map(|s| Arc::new(SnowballStemmer(s)) as Arc<dyn ts_text::Stemmer>)
}

/// The stemmer of a field (v31 `field` constructor, field.h:180): its dictionary's when it names one, else
/// with `stem: true` Snowball's for its locale.
pub fn stemmer_for(field: &Field, dicts: &Arc<StemDictionaries>) -> StemmerRef {
    if !field.stem_dictionary.is_empty() {
        return StemmerRef(Some(Arc::new(DictionaryStemmer {
            dicts: dicts.clone(),
            name: field.stem_dictionary.clone(),
        })));
    }
    if field.stem {
        return StemmerRef(snowball(&field.locale));
    }
    StemmerRef::default()
}

/// A stemmer for a dictionary name (curation rules' `stemming_dictionary`).
pub fn dictionary_stemmer(name: &str, dicts: &Arc<StemDictionaries>) -> Option<Arc<dyn ts_text::Stemmer>> {
    (!name.is_empty()).then(|| {
        Arc::new(DictionaryStemmer { dicts: dicts.clone(), name: name.to_string() }) as Arc<dyn ts_text::Stemmer>
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dictionary_is_written_as_its_value_tree_would_be() {
        let d = StemDictionaries::in_memory();
        let lines: Vec<String> = [("mice", "mouse"), ("geese \"x\"", "goose\\"), ("€uro", "e")]
            .iter()
            .map(|(w, r)| json!({"word": w, "root": r}).to_string())
            .collect();
        d.upsert("plurals", &lines).unwrap();
        let words: Vec<Value> = d
            .dicts
            .read()
            .unwrap()
            .get("plurals")
            .unwrap()
            .iter()
            .map(|(w, r)| json!({"word": w, "root": r}))
            .collect();
        assert_eq!(d.get("plurals").unwrap(), ts_json::to_string(&json!({"id": "plurals", "words": words})));
        assert_eq!(d.get("nope"), None);
    }

    #[test]
    fn upsert_replaces_roots_and_refuses_bad_imports_whole() {
        let d = StemDictionaries::in_memory();
        d.upsert("s", &[r#"{"word": "people", "root": "person"}"#.to_string()]).unwrap();
        d.upsert(
            "s",
            &[r#"{"word": "people", "root": "folk"}"#.to_string(), r#"{"word": "geese", "root": "goose"}"#.to_string()],
        )
        .unwrap();
        // typesense#2594: the word imported again takes its new root (v31 kept "person").
        assert_eq!(d.root("s", "people").as_deref(), Some("folk"));
        assert_eq!(d.root("s", "geese").as_deref(), Some("goose"));
        let err = d.upsert("s", &[r#"{"word": "mice", "root": "mouse"}"#.to_string(), "{bad".to_string()]).unwrap_err();
        assert_eq!(err.message, "Invalid dictionary format.");
        assert_eq!(d.root("s", "mice"), None);
        assert_eq!(d.upsert("s", &[]).unwrap_err().message, "Invalid dictionary format.");
        assert_eq!(
            d.upsert("s", &[r#"{"word": "x"}"#.to_string()]).unwrap_err().message,
            "dictionary lines should contain `word` and `root` values."
        );
    }
}
