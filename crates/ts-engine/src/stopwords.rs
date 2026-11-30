//! Stopword sets (v31 `StopwordsManager`, src/stopwords_manager.cpp): named lists of words a search drops
//! from `q` when it names the set (`stopwords=<name>`). Stored as sent under `$SW_<name>`; the words are
//! kept tokenized as v31's tokenizer leaves them.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use ts_schema::{ApiError, ApiResult};

pub const PREFIX: &str = "$SW";

pub fn key(name: &str) -> String {
    format!("{PREFIX}_{name}")
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StopwordSet {
    pub id: String,
    /// The words as v31 keeps them: tokenized without transliteration (v31 a8da9aa7).
    pub stopwords: BTreeSet<String>,
    pub locale: String,
    /// What a query token is compared with: the words, and for a Cyrillic locale also their transliterated
    /// form, since a query in that locale is transliterated. Deviation: v31 compares the query's transliterated
    /// tokens with the untransliterated words only, so a Cyrillic stopword never drops a query word there.
    pub match_forms: BTreeSet<String>,
}

impl StopwordSet {
    /// v31 `upsert_stopword`'s checks and tokenization of a request body.
    pub fn parse(name: &str, body: &Value) -> ApiResult<Self> {
        let words = match body.get("stopwords") {
            None => return Err(ApiError::bad_request("Parameter `stopwords` is required")),
            // nlohmann `empty()`: null, [] and {} are empty.
            Some(Value::Null) => return Err(ApiError::bad_request("Parameter `stopwords` is empty")),
            Some(Value::Array(a)) if a.is_empty() => {
                return Err(ApiError::bad_request("Parameter `stopwords` is empty"));
            }
            Some(Value::Object(o)) if o.is_empty() => {
                return Err(ApiError::bad_request("Parameter `stopwords` is empty"));
            }
            // Deviation: every element must be a string (v31 checks the first and throws on a later one).
            Some(Value::Array(a)) if a.iter().all(Value::is_string) => a,
            Some(_) => return Err(ApiError::bad_request("Parameter `stopwords` is required as string array value")),
        };
        let locale = match body.get("locale") {
            None => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(_) => return Err(ApiError::bad_request("Parameter `locale` is required as string value")),
        };
        let mut stopwords = BTreeSet::new();
        let mut match_forms = BTreeSet::new();
        for w in words.iter().filter_map(Value::as_str) {
            let opts = ts_text::TokenizerOptions {
                normalize: true,
                locale: &locale,
                do_transliterate: false,
                ..Default::default()
            };
            stopwords.extend(ts_text::tokenize(w, opts).unwrap_or_default().into_iter().filter(|t| !t.is_empty()));
            let opts = ts_text::TokenizerOptions { normalize: true, locale: &locale, ..Default::default() };
            match_forms.extend(ts_text::tokenize(w, opts).unwrap_or_default().into_iter().filter(|t| !t.is_empty()));
        }
        match_forms.extend(stopwords.iter().cloned());
        Ok(Self { id: name.to_string(), stopwords, locale, match_forms })
    }

    /// v31 `stopword_struct_t::to_json`: no `locale` when empty, no `stopwords` when none is left. Deviation:
    /// the words in sorted order (v31: hash order).
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), json!(self.id));
        if !self.locale.is_empty() {
            m.insert("locale".into(), json!(self.locale));
        }
        if !self.stopwords.is_empty() {
            m.insert("stopwords".into(), json!(self.stopwords));
        }
        Value::Object(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_and_tokens_like_v31() {
        let s =
            StopwordSet::parse("en", &json!({"stopwords": ["The", "of the", "U.S."], "locale": ""})).expect("valid");
        assert_eq!(s.stopwords.iter().map(String::as_str).collect::<Vec<_>>(), vec!["of", "the", "us"]);
        assert_eq!(s.to_json(), json!({"id": "en", "stopwords": ["of", "the", "us"]}));
        let err = |b: Value| StopwordSet::parse("x", &b).unwrap_err().message;
        assert_eq!(err(json!({})), "Parameter `stopwords` is required");
        assert_eq!(err(json!({"stopwords": []})), "Parameter `stopwords` is empty");
        assert_eq!(err(json!({"stopwords": "the"})), "Parameter `stopwords` is required as string array value");
        assert_eq!(err(json!({"stopwords": [1]})), "Parameter `stopwords` is required as string array value");
        assert_eq!(err(json!({"stopwords": ["a"], "locale": 1})), "Parameter `locale` is required as string value");
    }

    #[test]
    fn cyrillic_words_kept_and_matched_transliterated() {
        if ts_text::icu::icu().is_none() {
            return;
        }
        let s = StopwordSet::parse("bg", &json!({"stopwords": ["България"], "locale": "bg"})).expect("valid");
        // v31's Cyrillic path does not case-fold: without transliteration the word keeps its case.
        assert_eq!(s.stopwords.iter().map(String::as_str).collect::<Vec<_>>(), vec!["България"]);
        let query: Vec<String> = ts_text::tokenize(
            "България",
            ts_text::TokenizerOptions { normalize: true, locale: "bg", ..Default::default() },
        )
        .expect("bg");
        assert!(query.iter().all(|t| s.match_forms.contains(t)), "{query:?} vs {:?}", s.match_forms);
        assert!(s.stopwords.is_subset(&s.match_forms));
    }
}
