//! Curation sets (v31 `curation_t`, `CurationIndex` and `CurationIndexManager`, src/curation.cpp,
//! src/curation_index.cpp, src/curation_index_manager.cpp): named sets of rules that pin, hide, filter or sort
//! results when a query, a filter or tags match, attached to a collection (`curation_sets`).
//!
//! Store layout (v31's): `$OISET_<set>` = the set name; `$OI_<set>_<id>` = the rule as `to_json`;
//! `$CO_<collection>_<id>`: a pre-v30 collection override, moved into `<collection>_curations_index` on load.
//!
//! Deviations from v31: rule keys of sets whose names share a prefix belong to the longest
//! name, sets are listed by name (the registry is `rule_sets::RuleSets`, shared with synonym sets); the manager is guarded (v31's `CurationIndexManager`
//! has no lock: a set replaced while a search reads it is freed under the search).

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};
use ts_schema::{ApiError, ApiResult};
use ts_store::Store;

use crate::rule_sets::{RuleSet, RuleSets, item_key, page};

pub const SET_PREFIX: &str = "$OISET";
pub const ITEM_PREFIX: &str = "$OI";
pub const OLD_COLLECTION_PREFIX: &str = "$CO";
pub const MATCH_EXACT: &str = "exact";
pub const MATCH_CONTAINS: &str = "contains";

/// v31 `curation_t::rule_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rule {
    pub query: String,
    /// Lowercased tokens joined by spaces, placeholders kept (`{brand}`).
    pub normalized_query: String,
    pub match_: String,
    pub dynamic_query: bool,
    pub dynamic_filter: bool,
    pub filter_by: String,
    pub tags: BTreeSet<String>,
    pub locale: String,
    pub stemming_dictionary: String,
    pub stem: bool,
    pub synonyms: bool,
}

/// v31 `curation_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Curation {
    pub id: String,
    pub rule: Rule,
    /// (document id, position).
    pub add_hits: Vec<(String, u32)>,
    pub drop_hits: Vec<String>,
    pub filter_by: String,
    pub remove_matched_tokens: bool,
    pub filter_curated_hits: bool,
    pub stop_processing: bool,
    pub sort_by: String,
    pub replace_query: String,
    pub metadata: Value,
    pub effective_from_ts: i64,
    pub effective_to_ts: i64,
    /// The `diversity` object as given (`similarity_metric`), checked by `parse`.
    pub diversity: Value,
}

/// v31 `StringUtils::trim_curly_spaces`: no spaces just inside `{ … }`.
pub fn trim_curly_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    let mut inside = false;
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                inside = true;
                out.push(c);
                while chars.peek() == Some(&' ') {
                    chars.next();
                }
            }
            '}' => {
                inside = false;
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push(c);
            }
            _ => {
                let _ = inside;
                out.push(c);
            }
        }
    }
    out
}

/// Whether `s` holds a `{…}` placeholder (v31's scan in `curation_t::parse`).
fn has_placeholder(s: &str) -> bool {
    match s.find('{') {
        Some(i) => s[i + 1..].contains('}'),
        None => false,
    }
}

/// v31 `normalize_curation_rule_query` (collection.cpp:1492): the rule query tokenized like a query, with
/// `{ } * .` kept and placeholders left as they are.
pub fn normalize_rule_query(
    query: &str,
    locale: &str,
    symbols: &[u8],
    separators: &[u8],
    stemmer: Option<&dyn ts_text::Stemmer>,
) -> String {
    let mut sym = symbols.to_vec();
    sym.extend_from_slice(b"{}*.");
    let opts = ts_text::TokenizerOptions {
        normalize: true,
        locale,
        symbols_to_index: &sym,
        separators,
        is_placeholder: true,
        stemmer,
        ..Default::default()
    };
    ts_text::tokenize(query, opts).unwrap_or_default().join(" ")
}

/// A `stem` rule's stemmer (v31 `get_stemmer(rule.locale, rule.stemming_dictionary)`): its dictionary's, else
/// Snowball's for the rule's locale.
fn rule_stemmer(
    c: &Curation,
    stemming: Option<&Arc<crate::stemming::StemDictionaries>>,
) -> Option<Arc<dyn ts_text::Stemmer>> {
    if !c.rule.stem {
        return None;
    }
    if c.rule.stemming_dictionary.is_empty() {
        return crate::stemming::snowball(&c.rule.locale);
    }
    crate::stemming::dictionary_stemmer(&c.rule.stemming_dictionary, stemming?)
}

impl Curation {
    /// v31 `curation_t::parse`. `id` overrides the body's `id`.
    pub fn parse(j: &Value, id: &str, locale: &str, symbols: &[u8], separators: &[u8]) -> ApiResult<Curation> {
        Self::parse_stemmed(j, id, locale, symbols, separators, None)
    }

    /// `parse` where a `stem` rule's query is stemmed through `stemming`'s dictionaries.
    pub fn parse_stemmed(
        j: &Value,
        id: &str,
        locale: &str,
        symbols: &[u8],
        separators: &[u8],
        stemming: Option<&Arc<crate::stemming::StemDictionaries>>,
    ) -> ApiResult<Curation> {
        let bad = |m: &str| Err(ApiError::bad_request(m));
        let Some(o) = j.as_object() else { return bad("Bad JSON.") };
        let Some(rule) = o.get("rule").and_then(Value::as_object) else { return bad("Missing `rule` definition.") };
        if !rule.contains_key("filter_by")
            && !rule.contains_key("tags")
            && (!rule.contains_key("query") || !rule.contains_key("match"))
        {
            return bad("The `rule` definition must contain either a `tags` or a `query` and `match`.");
        }
        if rule.contains_key("match") && !rule.contains_key("query") {
            return bad("The `match` field requires a `query` field to be present.");
        }
        if ![
            "includes",
            "excludes",
            "filter_by",
            "sort_by",
            "remove_matched_tokens",
            "metadata",
            "replace_query",
            "diversity",
        ]
        .iter()
        .any(|k| o.contains_key(*k))
        {
            return bad(
                "Must contain one of: `includes`, `excludes`, `metadata`, `filter_by`, `sort_by`, `remove_matched_tokens`, `replace_query`.",
            );
        }
        let mut c = Curation {
            stop_processing: true,
            effective_from_ts: -1,
            effective_to_ts: -1,
            metadata: Value::Null,
            ..Default::default()
        };
        if let Some(tags) = rule.get("tags") {
            let Some(arr) = tags.as_array() else { return bad("The `tags` value must be an array of strings.") };
            for t in arr {
                let Some(t) = t.as_str() else { return bad("The `tags` value must be an array of strings.") };
                c.rule.tags.insert(t.to_string());
            }
        }
        if let Some(inc) = o.get("includes") {
            let Some(arr) = inc.as_array() else { return bad("The `includes` value must be an array.") };
            for x in arr {
                let Some(x) = x.as_object() else { return bad("The `includes` value must be an array of objects.") };
                if !x.contains_key("id") || !x.contains_key("position") {
                    return bad("Inclusion definition must define both `id` and `position` keys.");
                }
                if !x["id"].is_string() {
                    return bad("Inclusion `id` must be a string.");
                }
                if !(x["position"].is_i64() || x["position"].is_u64()) {
                    return bad("Inclusion `position` must be an integer.");
                }
            }
        }
        if let Some(exc) = o.get("excludes") {
            let Some(arr) = exc.as_array() else { return bad("The `excludes` value must be an array.") };
            for x in arr {
                let Some(x) = x.as_object() else { return bad("The `excludes` value must be an array of objects.") };
                if !x.contains_key("id") {
                    return bad("Exclusion definition must define an `id`.");
                }
                if !x["id"].is_string() {
                    return bad("Exclusion `id` must be a string.");
                }
            }
        }
        if let Some(f) = o.get("filter_by") {
            match f.as_str() {
                None => return bad("The `filter_by` must be a string."),
                Some("") => return bad("The `filter_by` must be a non-empty string."),
                Some(_) => {}
            }
        }
        for (key, msg) in [
            ("remove_matched_tokens", "The `remove_matched_tokens` must be a boolean."),
            ("filter_curated_hits", "The `filter_curated_hits` must be a boolean."),
            ("stop_processing", "The `stop_processing` must be a boolean."),
        ] {
            if o.get(key).is_some_and(|v| !v.is_boolean()) {
                return bad(msg);
            }
        }
        c.id = if !id.is_empty() {
            id.to_string()
        } else if let Some(v) = o.get("id") {
            match v.as_str() {
                Some(s) => s.to_string(),
                None => return bad("Curation `id` must be a string."),
            }
        } else {
            return bad("Curation `id` not provided.");
        };
        let str_of = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or("").to_string();
        c.rule.query = str_of(rule.get("query"));
        c.rule.match_ = str_of(rule.get("match"));
        if let Some(Value::Bool(stem)) = rule.get("stem") {
            c.rule.stem = *stem;
            c.rule.locale = locale.to_string();
            c.rule.stemming_dictionary = str_of(rule.get("stemming_dictionary"));
        }
        if let Some(Value::Bool(s)) = rule.get("synonyms") {
            c.rule.synonyms = *s;
        }
        if !c.rule.query.is_empty() {
            let stemmer = rule_stemmer(&c, stemming);
            c.rule.normalized_query =
                normalize_rule_query(&c.rule.query, locale, symbols, separators, stemmer.as_deref());
        }
        if let Some(f) = rule.get("filter_by") {
            let Some(f) = f.as_str() else { return bad("Curation `rule.filter_by` must be a string.") };
            c.rule.filter_by = f.to_string();
            if has_placeholder(f) {
                c.rule.dynamic_filter = true;
                c.rule.filter_by = trim_curly_spaces(f);
            }
        }
        if let Some(Value::Array(inc)) = o.get("includes") {
            for x in inc {
                c.add_hits.push((str_of(x.get("id")), x["position"].as_u64().unwrap_or(0) as u32));
            }
        }
        if let Some(Value::Array(exc)) = o.get("excludes") {
            for x in exc {
                c.drop_hits.push(str_of(x.get("id")));
            }
        }
        c.filter_by = str_of(o.get("filter_by"));
        c.sort_by = str_of(o.get("sort_by"));
        if let Some(rq) = o.get("replace_query") {
            if o.get("remove_matched_tokens").and_then(Value::as_bool) == Some(true) {
                return bad("Only one of `replace_query` or `remove_matched_tokens` can be specified.");
            }
            c.replace_query = rq.as_str().unwrap_or("").to_string();
        }
        if let Some(m) = o.get("metadata") {
            if !m.is_object() {
                return bad("The `metadata` must be a JSON object.");
            }
            c.metadata = m.clone();
        }
        c.remove_matched_tokens = match o.get("remove_matched_tokens") {
            Some(v) => v.as_bool().unwrap_or(false),
            None => o.contains_key("filter_by"),
        };
        c.filter_curated_hits = o.get("filter_curated_hits").and_then(Value::as_bool).unwrap_or(false);
        c.stop_processing = o.get("stop_processing").and_then(Value::as_bool).unwrap_or(true);
        c.effective_from_ts = o.get("effective_from_ts").and_then(Value::as_i64).unwrap_or(-1);
        c.effective_to_ts = o.get("effective_to_ts").and_then(Value::as_i64).unwrap_or(-1);
        if has_placeholder(&c.rule.normalized_query) {
            c.rule.dynamic_query = true;
            c.rule.normalized_query = trim_curly_spaces(&c.rule.normalized_query);
        }
        if let Some(d) = o.get("diversity") {
            c.diversity = parse_diversity(d)?;
        }
        Ok(c)
    }

    /// v31 `curation_t::to_json` (keys in nlohmann's order).
    pub fn to_json(&self) -> Value {
        let mut rule = Map::new();
        if !self.rule.filter_by.is_empty() {
            rule.insert("filter_by".into(), json!(self.rule.filter_by));
        }
        if !self.rule.match_.is_empty() {
            rule.insert("match".into(), json!(self.rule.match_));
        }
        if !self.rule.query.is_empty() {
            rule.insert("query".into(), json!(self.rule.query));
        }
        rule.insert("stem".into(), json!(self.rule.stem));
        if !self.rule.stemming_dictionary.is_empty() {
            rule.insert("stemming_dictionary".into(), json!(self.rule.stemming_dictionary));
        }
        rule.insert("synonyms".into(), json!(self.rule.synonyms));
        if !self.rule.tags.is_empty() {
            rule.insert("tags".into(), json!(self.rule.tags));
        }
        let mut m = Map::new();
        if !self.diversity.is_null() {
            m.insert("diversity".into(), self.diversity.clone());
        }
        if self.effective_from_ts != -1 {
            m.insert("effective_from_ts".into(), json!(self.effective_from_ts));
        }
        if self.effective_to_ts != -1 {
            m.insert("effective_to_ts".into(), json!(self.effective_to_ts));
        }
        m.insert("excludes".into(), Value::Array(self.drop_hits.iter().map(|id| json!({"id": id})).collect()));
        m.insert("filter_by".into(), json!(self.filter_by));
        if self.filter_by.is_empty() {
            m.remove("filter_by");
        }
        m.insert("filter_curated_hits".into(), json!(self.filter_curated_hits));
        m.insert("id".into(), json!(self.id));
        m.insert(
            "includes".into(),
            Value::Array(self.add_hits.iter().map(|(id, p)| json!({"id": id, "position": p})).collect()),
        );
        if self.metadata.as_object().is_some_and(|o| !o.is_empty()) {
            m.insert("metadata".into(), self.metadata.clone());
        }
        m.insert("remove_matched_tokens".into(), json!(self.remove_matched_tokens));
        if !self.replace_query.is_empty() {
            m.insert("replace_query".into(), json!(self.replace_query));
        }
        m.insert("rule".into(), Value::Object(rule));
        if !self.sort_by.is_empty() {
            m.insert("sort_by".into(), json!(self.sort_by));
        }
        m.insert("stop_processing".into(), json!(self.stop_processing));
        Value::Object(m)
    }
}

/// v31 `diversity_t::similarity_methods`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimilarityMethod {
    Equality,
    Jaccard,
    VectorDistance,
}

impl SimilarityMethod {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "equality" => Some(Self::Equality),
            "jaccard" => Some(Self::Jaccard),
            "vector_distance" => Some(Self::VectorDistance),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Equality => "equality",
            Self::Jaccard => "jaccard",
            Self::VectorDistance => "vector_distance",
        }
    }
}

/// v31 `diversity_t::similarity_metric_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct SimilarityMetric {
    pub field: String,
    pub method: SimilarityMethod,
    pub weight: f32,
    pub is_field_array: bool,
}

/// v31 `diversity_t`: a matched rule's similarity equation, with the search's `diversity_lambda` and
/// `diversity_limit`.
#[derive(Debug, Clone, PartialEq)]
pub struct Diversity {
    pub lambda: f32,
    pub limit: usize,
    pub metrics: Vec<SimilarityMetric>,
}

/// The similarity metrics of a stored `diversity` object (as `parse_diversity` normalized it).
pub fn diversity_metrics(d: &Value) -> Vec<SimilarityMetric> {
    let mut out = Vec::new();
    for m in d.get("similarity_metric").and_then(Value::as_array).into_iter().flatten() {
        let field = m.get("field").and_then(Value::as_str).unwrap_or_default().to_string();
        let Some(method) = m.get("method").and_then(Value::as_str).and_then(SimilarityMethod::parse) else { continue };
        let weight = m.get("weight").and_then(Value::as_f64).unwrap_or(1.0) as f32;
        out.push(SimilarityMetric { field, method, weight, is_field_array: false });
    }
    out
}

/// v31 `diversity_t::parse` on a rule's JSON: its `diversity` object's similarity equation.
pub fn diversity_from_rule(rule: &Value) -> ApiResult<Vec<SimilarityMetric>> {
    let Some(d) = rule.get("diversity") else {
        return Err(ApiError::bad_request(format!("`diversity` not found: {}", ts_json::to_string(rule))));
    };
    Ok(diversity_metrics(&parse_diversity(d)?))
}

/// v31 `diversity_t::parse` (src/diversity.cpp:7) and `to_json`: the `diversity` object checked, kept as v31
/// writes it back (`method` lower-cased, `weight` a float, an empty object dropped).
fn parse_diversity(d: &Value) -> ApiResult<Value> {
    let bad = |m: String| Err(ApiError::bad_request(m));
    let Some(o) = d.as_object() else { return bad(format!("Invalid `diversity` format: {}", ts_json::to_string(d))) };
    if o.is_empty() {
        return Ok(Value::Null);
    }
    let Some(sm) = o.get("similarity_metric") else {
        return bad(format!("`similarity_metric` not found: {}", ts_json::to_string(d)));
    };
    let Some(arr) = sm.as_array().filter(|a| !a.is_empty()) else {
        return bad(format!("Invalid `similarity_metric` format: {}", ts_json::to_string(sm)));
    };
    let mut metrics = Vec::new();
    for m in arr {
        let Some(mo) = m.as_object().filter(|o| !o.is_empty()) else {
            return bad(format!("Invalid `similarity_metric` format, expected an object: {}", ts_json::to_string(m)));
        };
        let field = match mo.get("field") {
            None => return bad(format!("`field` not found: {}", ts_json::to_string(m))),
            Some(Value::String(s)) if !s.is_empty() => s.clone(),
            Some(v) => return bad(format!("Invalid `field` format: {}", ts_json::to_string(v))),
        };
        let method = match mo.get("method") {
            None => return bad(format!("`method` not found: {}", ts_json::to_string(m))),
            Some(Value::String(s)) if !s.is_empty() => match SimilarityMethod::parse(&s.to_lowercase()) {
                Some(method) => method,
                None => return bad(format!("`method` not found: {}", ts_json::to_string(m))),
            },
            Some(v) => return bad(format!("Invalid `method` format: {}", ts_json::to_string(v))),
        };
        let weight = match mo.get("weight") {
            None => 1.0f32,
            Some(v) if v.is_number() => v.as_f64().unwrap_or(1.0) as f32,
            Some(v) => return bad(format!("Invalid `weight` format: `{}`. Expected a number.", ts_json::to_string(v))),
        };
        metrics.push(json!({"field": field, "method": method.name(), "weight": f64::from(weight)}));
    }
    Ok(json!({"similarity_metric": metrics}))
}

/// One curation set (v31 `CurationIndex`): rules by id.
pub struct CurationIndex {
    name: String,
    store: Option<Arc<Store>>,
    defs: RwLock<BTreeMap<String, Curation>>,
    /// `to_view_json` written out, kept until the set changes: a GET of a set built every rule's JSON tree again.
    view: RwLock<Option<Arc<str>>>,
}

impl std::fmt::Debug for CurationIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CurationIndex").field("name", &self.name).finish()
    }
}

impl CurationIndex {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `to_view_json` as JSON text, written once per version of the set.
    pub fn view_text(&self) -> Arc<str> {
        if let Some(v) = self.view.read().expect("curation view").as_ref() {
            return v.clone();
        }
        // Built under the rules' read lock, so a change made meanwhile (which clears the view after its write lock)
        // cannot be left out of a view stored after it.
        let defs = self.defs.read().expect("curations");
        let items: Vec<Value> = defs.values().map(Curation::to_json).collect();
        let text: Arc<str> = ts_json::to_string(&json!({ "items": items, "name": self.name })).into();
        *self.view.write().expect("curation view") = Some(text.clone());
        text
    }
}

impl RuleSet for CurationIndex {
    type Rule = Curation;
    /// The stemming dictionaries `stem` rules stem through.
    type Parser = RwLock<Option<Arc<crate::stemming::StemDictionaries>>>;
    const KIND: &'static str = "curation";
    const TITLE: &'static str = "Curation";
    const SET_PREFIX: &'static str = SET_PREFIX;
    const ITEM_PREFIX: &'static str = ITEM_PREFIX;
    const OLD_COLLECTION_PREFIX: &'static str = OLD_COLLECTION_PREFIX;

    fn new(name: &str, store: Option<Arc<Store>>) -> Self {
        Self { name: name.to_string(), store, defs: RwLock::new(BTreeMap::new()), view: RwLock::new(None) }
    }

    /// v31 `add_curation`: replaces a rule with the same id.
    fn add(&self, c: Curation, write_to_store: bool) -> ApiResult<()> {
        let body = ts_json::to_string(&c.to_json());
        let id = c.id.clone();
        self.defs.write().expect("curations").insert(id.clone(), c);
        *self.view.write().expect("curation view") = None;
        if write_to_store && let Some(store) = &self.store {
            store
                .insert(item_key::<Self>(&self.name, &id), body)
                .map_err(|_| ApiError::new(500, "Error while storing the curation on disk."))?;
        }
        Ok(())
    }

    /// v31 `remove_curation`.
    fn remove(&self, id: &str) -> ApiResult<()> {
        let mut defs = self.defs.write().expect("curations");
        if !defs.contains_key(id) {
            return Err(ApiError::not_found("Could not find that `id`."));
        }
        if let Some(store) = &self.store {
            store
                .remove(item_key::<Self>(&self.name, id))
                .map_err(|_| ApiError::new(500, "Error while deleting the curation from disk."))?;
        }
        defs.remove(id);
        *self.view.write().expect("curation view") = None;
        Ok(())
    }

    fn get(&self, id: &str) -> Option<Curation> {
        self.defs.read().expect("curations").get(id).cloned()
    }

    /// v31 `get_curations(limit, offset)`: by id.
    fn list(&self, limit: u32, offset: u32) -> ApiResult<Vec<Curation>> {
        page(self.defs.read().expect("curations").values(), limit, offset)
    }

    /// v31 `CurationIndex::to_view_json`.
    fn to_view_json(&self) -> Value {
        let items: Vec<Value> = self.defs.read().expect("curations").values().map(Curation::to_json).collect();
        json!({ "items": items, "name": self.name })
    }

    fn rule_json(rule: &Curation) -> Value {
        rule.to_json()
    }

    fn parse(parser: &Self::Parser, j: &Value) -> ApiResult<Curation> {
        let id = j.get("id").and_then(Value::as_str).unwrap_or("");
        let stemming = parser.read().expect("curation stemming").clone();
        Curation::parse_stemmed(j, id, "", &[], &[], stemming.as_ref())
    }

    fn check(j: &Value) -> ApiResult<()> {
        let id = j.get("id").and_then(Value::as_str).unwrap_or("");
        Curation::parse(j, id, "", &[], &[]).map(drop)
    }
}

/// The curation sets of a server (v31 `CurationIndexManager`).
pub type CurationSets = RuleSets<CurationIndex>;

impl CurationSets {
    /// The stemming dictionaries `stem` rules use.
    pub fn set_stemming(&self, stemming: Arc<crate::stemming::StemDictionaries>) {
        *self.parser.write().expect("curation stemming") = Some(stemming);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_hits_as_v31_parses_them() {
        let p = parse_pinned_hits("6:1, 8:1,13:3,id:with:colon:2").unwrap();
        assert_eq!(p[&1], vec!["6".to_string(), "8".to_string()]);
        assert_eq!(p[&3], vec!["13".to_string()]);
        assert_eq!(p[&2], vec!["id:with:colon".to_string()]);
        // No `:`: the part is the id and the position.
        assert_eq!(parse_pinned_hits("11").unwrap()[&11], vec!["11".to_string()]);
        assert_eq!(parse_pinned_hits(":5").unwrap_err().message, "Pinned hits are not in expected format.");
        assert_eq!(parse_pinned_hits("a:b").unwrap_err().message, "Pinned hits are not in expected format.");
        assert_eq!(parse_pinned_hits("abc").unwrap_err().message, "Pinned hits are not in expected format.");
        assert_eq!(parse_pinned_hits("a:0").unwrap_err().message, "Pinned hits must start from position 1.");
        // Past INT_MAX (v31 bug 10): kept.
        assert!(parse_pinned_hits("a:99999999999").unwrap().contains_key(&99999999999));
        assert!(parse_pinned_hits("a:999999999999999999999999").is_err());
    }

    #[test]
    fn parse_like_v31() {
        let c = Curation::parse(
            &json!({"rule": {"query": "Nike Shoes", "match": "exact"}, "includes": [{"id": "1", "position": 1}]}),
            "ov-1",
            "",
            &[],
            &[],
        )
        .expect("valid");
        assert_eq!(c.rule.normalized_query, "nike shoes");
        assert!(c.stop_processing);
        assert_eq!(c.add_hits, vec![("1".to_string(), 1)]);
        let d = Curation::parse(
            &json!({"rule": {"query": "{brand} shoes", "match": "contains"}, "filter_by": "brand: {brand}"}),
            "d",
            "",
            &[],
            &[],
        )
        .expect("dynamic");
        assert!(d.rule.dynamic_query);
        assert!(d.remove_matched_tokens);
        let err = |j: Value| Curation::parse(&j, "x", "", &[], &[]).unwrap_err().message;
        assert_eq!(err(json!({})), "Missing `rule` definition.");
        assert_eq!(
            err(json!({"rule": {"query": "a"}, "includes": []})),
            "The `rule` definition must contain either a `tags` or a `query` and `match`."
        );
        assert_eq!(
            err(json!({"rule": {"query": "a", "match": "exact"}})),
            "Must contain one of: `includes`, `excludes`, `metadata`, `filter_by`, `sort_by`, `remove_matched_tokens`, `replace_query`."
        );
        assert_eq!(
            err(json!({"rule": {"tags": ["a"]}, "includes": [{"id": "1"}]})),
            "Inclusion definition must define both `id` and `position` keys."
        );
    }
}

// ---------------------------------------------------------------------------------------------------
// Curation in a search (v31 `Collection::curate_results`, `does_curation_match`, collection.cpp:1505-1830,
// and `process_filter_sort_curations`, collection.cpp:5257 / index.cpp).

/// v31 `StringUtils::contains_word`: `needle` in `haystack` between spaces (or the ends).
pub fn contains_word(haystack: &str, needle: &str) -> bool {
    let Some(pos) = haystack.find(needle) else { return false };
    if pos == 0 && haystack.len() == needle.len() {
        return true;
    }
    if pos != 0 && haystack.as_bytes()[pos - 1] != b' ' {
        return false;
    }
    let end = pos + needle.len();
    !(end < haystack.len() && haystack.as_bytes()[end] != b' ')
}

/// v31 `Collection::parse_pinned_hits` (collection.cpp:5096): `id:position,…` → position → ids. As v31, a part
/// without `:` is both the id and the position (`11` pins document 11 at position 11).
///
/// Deviation: a position past `INT_MAX` is kept (the hit goes after the others); v31's `std::stoi` throws there
/// and the request is never answered (v31 bug 10).
pub fn parse_pinned_hits(s: &str) -> ApiResult<BTreeMap<usize, Vec<String>>> {
    let mut out: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let bad = || ApiError::bad_request("Pinned hits are not in expected format.");
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (id, pos) = match part.rfind(':') {
            Some(0) => return Err(bad()),
            Some(i) => (&part[..i], &part[i + 1..]),
            None => (part, part),
        };
        if pos.is_empty() || !pos.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        let position: usize = pos.parse().map_err(|_| bad())?;
        if position == 0 {
            return Err(ApiError::bad_request("Pinned hits must start from position 1."));
        }
        out.entry(position).or_default().push(id.to_string());
    }
    Ok(out)
}

/// What the curation of a search decided (v31's `curate_results` out-parameters).
#[derive(Debug, Default)]
pub struct Curated {
    /// The query to search (`replace_query`, or the query with a rule's tokens removed).
    pub actual_query: String,
    /// (seq_id, position), positions from 1.
    pub included: Vec<(u32, u32)>,
    pub excluded: Vec<u32>,
    /// Rules with a `filter_by` or `sort_by`, in the order they matched (`filter_sort_curations`).
    pub filter_sort: Vec<Curation>,
    /// Ids (in `filter_sort`) of the static filter rules that matched (`matched_filter_curations`).
    pub matched_filter: BTreeSet<usize>,
    pub filter_curated_hits: bool,
    pub sort_by: String,
    pub metadata: Value,
    /// The similarity equation of each matched rule that has one, in match order (the last one applies;
    /// each is checked against the schema, as v31 does when the rule matches).
    pub diversities: Vec<Vec<SimilarityMetric>>,
}

/// A token list's synonym variants in a locale (the search's synonym sets).
pub type SynonymVariants<'a> = dyn Fn(&[String], &str) -> Vec<Vec<String>> + 'a;

/// Inputs of `curate_results` from the search and its collection.
pub struct CurateInput<'a> {
    pub raw_query: &'a str,
    pub filter_query: &'a str,
    pub enable_curations: bool,
    pub tags: BTreeSet<String>,
    pub hidden: &'a [String],
    pub symbols: &'a [u8],
    pub separators: &'a [u8],
    pub synonym_prefix: bool,
    pub synonym_num_typos: u32,
    /// The dictionaries `stem` rules stem the query through.
    pub stemming: Option<&'a Arc<crate::stemming::StemDictionaries>>,
}

/// v31 `Collection::curate_results` over the rules of `sets` (the collection's `curation_sets`, in order).
/// `seq_of` maps a document id to its sequence id; `synonyms` gives a token list's synonym variants in a locale.
pub fn curate_results(
    inp: &CurateInput<'_>,
    sets: &[Arc<CurationIndex>],
    seq_of: &dyn Fn(&str) -> Option<u32>,
    synonyms: &SynonymVariants,
) -> Curated {
    let mut c = Curated { actual_query: inp.raw_query.to_string(), ..Default::default() };
    let mut excluded_set: BTreeSet<u32> = BTreeSet::new();
    for h in inp.hidden {
        if let Some(s) = seq_of(h) {
            c.excluded.push(s);
            excluded_set.insert(s);
        }
    }
    if inp.enable_curations {
        let rules: Vec<Curation> = sets.iter().flat_map(|s| s.list(0, 0).unwrap_or_default()).collect();
        if !rules.is_empty() {
            let tokenize_query = |q: &str| -> String {
                let opts = ts_text::TokenizerOptions {
                    normalize: true,
                    symbols_to_index: inp.symbols,
                    separators: inp.separators,
                    ..Default::default()
                };
                ts_text::tokenize(q, opts).unwrap_or_default().join(" ")
            };
            let base_of = |q: &str| if q == "*" { "*".to_string() } else { tokenize_query(q) };
            let mut base_query = base_of(&c.actual_query);
            let mut try_rule = |ov: &Curation,
                                tags_matched: bool,
                                wildcard_tag: bool,
                                c: &mut Curated,
                                base_query: &mut String|
             -> bool {
                // A `stem` rule matches the query stemmed with its stemmer (collection.cpp:1781).
                let mut query = match rule_stemmer(ov, inp.stemming) {
                    Some(stemmer) if c.actual_query != "*" => {
                        let opts = ts_text::TokenizerOptions {
                            normalize: true,
                            symbols_to_index: inp.symbols,
                            separators: inp.separators,
                            stemmer: Some(stemmer.as_ref()),
                            ..Default::default()
                        };
                        ts_text::tokenize(&c.actual_query, opts).unwrap_or_default().join(" ")
                    }
                    _ => base_query.clone(),
                };
                let matched = does_curation_match(
                    ov,
                    &mut query,
                    &mut excluded_set,
                    c,
                    inp,
                    tags_matched,
                    wildcard_tag,
                    seq_of,
                    synonyms,
                );
                if matched {
                    *base_query = base_of(&c.actual_query);
                    // v31 takes a matched rule's diversity only on the partial-tag path (collection.cpp:1754);
                    // here on every path (deviation).
                    let metrics = diversity_metrics(&ov.diversity);
                    if !metrics.is_empty() {
                        c.diversities.push(metrics);
                    }
                }
                matched
            };
            if !inp.tags.is_empty() {
                let mut all_tags_found = false;
                if inp.tags.len() > 1 {
                    for ov in rules.iter().filter(|ov| ov.rule.tags == inp.tags) {
                        if try_rule(ov, true, false, &mut c, &mut base_query) {
                            all_tags_found = true;
                            if ov.stop_processing {
                                break;
                            }
                        }
                    }
                }
                if !all_tags_found {
                    for ov in rules.iter().filter(|ov| ov.rule.tags.intersection(&inp.tags).next().is_some()) {
                        if try_rule(ov, true, false, &mut c, &mut base_query) && ov.stop_processing {
                            break;
                        }
                    }
                }
            } else {
                for ov in &rules {
                    let wildcard_tag = ov.rule.tags.len() == 1 && ov.rule.tags.contains("*");
                    if try_rule(ov, false, wildcard_tag, &mut c, &mut base_query) && ov.stop_processing {
                        break;
                    }
                }
            }
        }
    }
    c
}

/// The end of v31 `curate_results` (collection.cpp:1800): `pinned_hits` join the included hits unless hidden or
/// dropped. Kept apart so that a malformed `pinned_hits` is reported where v31 parses it.
pub fn add_pinned(c: &mut Curated, pinned: &BTreeMap<usize, Vec<String>>, seq_of: &dyn Fn(&str) -> Option<u32>) {
    let excluded: BTreeSet<u32> = c.excluded.iter().copied().collect();
    for (pos, ids) in pinned {
        for id in ids {
            if let Some(s) = seq_of(id)
                && !excluded.contains(&s)
            {
                c.included.push((s, u32::try_from(*pos).unwrap_or(u32::MAX)));
            }
        }
    }
}

/// v31 `Collection::does_curation_match` (collection.cpp:1505).
#[allow(clippy::too_many_arguments)]
fn does_curation_match(
    ov: &Curation,
    query: &mut String,
    excluded_set: &mut BTreeSet<u32>,
    c: &mut Curated,
    inp: &CurateInput<'_>,
    tags_matched: bool,
    wildcard_tag_matched: bool,
    seq_of: &dyn Fn(&str) -> Option<u32>,
    synonyms: &SynonymVariants,
) -> bool {
    if !wildcard_tag_matched && !tags_matched && !ov.rule.tags.is_empty() {
        return false;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    if ov.effective_from_ts != -1 && now < ov.effective_from_ts {
        return false;
    }
    if ov.effective_to_ts != -1 && now > ov.effective_to_ts {
        return false;
    }
    // A rule with a filter or sort is taken up after the query is parsed (whether or not it matches here).
    let fs_index = if !ov.filter_by.is_empty() || !ov.sort_by.is_empty() {
        c.filter_sort.push(ov.clone());
        Some(c.filter_sort.len() - 1)
    } else {
        None
    };
    if !((wildcard_tag_matched || tags_matched) && ov.rule.query.is_empty() && ov.rule.filter_by.is_empty()) {
        let filter_by_match = ov.rule.query.is_empty()
            && ov.rule.match_.is_empty()
            && !ov.rule.filter_by.is_empty()
            && ov.rule.filter_by == inp.filter_query;
        let q_match = |q: &str| {
            (ov.rule.match_ == MATCH_EXACT && ov.rule.normalized_query == q)
                || (ov.rule.match_ == MATCH_CONTAINS && contains_word(q, &ov.rule.normalized_query))
        };
        let mut query_match = q_match(query);
        if !query_match && ov.rule.synonyms {
            let tokens: Vec<String> = query.split(' ').filter(|t| !t.is_empty()).map(str::to_string).collect();
            for variant in synonyms(&tokens, &ov.rule.locale) {
                if q_match(&variant.join(" ")) {
                    query_match = true;
                    break;
                }
            }
        }
        if !filter_by_match && !query_match {
            return false;
        }
        if !ov.rule.filter_by.is_empty() && ov.rule.filter_by != inp.filter_query {
            return false;
        }
    }
    // Dropped hits take precedence over added ones.
    for id in &ov.drop_hits {
        if let Some(s) = seq_of(id) {
            c.excluded.push(s);
            excluded_set.insert(s);
        }
    }
    for (id, pos) in &ov.add_hits {
        if let Some(s) = seq_of(id)
            && !excluded_set.contains(&s)
        {
            c.included.push((s, *pos));
        }
    }
    if !ov.replace_query.is_empty() {
        c.actual_query.clone_from(&ov.replace_query);
    } else if ov.remove_matched_tokens && ov.filter_by.is_empty() {
        let replaced = query.replace(&ov.rule.normalized_query, "");
        let mut trimmed = replaced.trim().to_string();
        if trimmed.is_empty() {
            trimmed = "*".to_string();
        }
        query.clone_from(&trimmed);
        c.actual_query = trimmed;
    }
    c.filter_curated_hits = ov.filter_curated_hits;
    c.sort_by.clone_from(&ov.sort_by);
    if c.metadata.is_null() || c.metadata.as_object().is_some_and(serde_json::Map::is_empty) {
        c.metadata = ov.metadata.clone();
    }
    if !ov.rule.dynamic_query
        && !ov.rule.dynamic_filter
        && !ov.filter_by.is_empty()
        && let Some(i) = fs_index
    {
        c.matched_filter.insert(i);
    }
    true
}

/// v31 `Index::remove_matched_tokens`: the tokens not in `rule_tokens`; `*` when none is left.
pub fn remove_matched_tokens(tokens: &mut Vec<String>, rule_tokens: &BTreeSet<String>) {
    tokens.retain(|t| !rule_tokens.contains(t));
    if tokens.is_empty() {
        tokens.push("*".to_string());
    }
}

/// v31 `substitute_rule_stemmed_query_tokens` (collection.cpp:5212): a rule token the query lacks becomes the
/// query token that stems (with the rule's stemmer) to the rule token's stem, so that removing the rule's
/// tokens removes what the query holds.
fn substitute_rule_stemmed_query_tokens(
    ov: &Curation,
    query_tokens: &[String],
    env: &FilterSortEnv<'_>,
    rule_tokens: &mut [String],
) {
    let missing: Vec<usize> = (0..rule_tokens.len()).filter(|j| !query_tokens.contains(&rule_tokens[*j])).collect();
    if missing.is_empty() {
        return;
    }
    let Some(stemmer) = rule_stemmer(ov, env.stemming) else { return };
    let stemmed_rule =
        normalize_rule_query(&ov.rule.query, env.locale, env.symbols, env.separators, Some(stemmer.as_ref()));
    let stemmed_rule_tokens: Vec<&str> = stemmed_rule.split(' ').filter(|t| !t.is_empty()).collect();
    if stemmed_rule_tokens.len() != rule_tokens.len() {
        return;
    }
    for j in missing {
        if let Some(q) = query_tokens.iter().find(|q| stemmer.stem(q) == stemmed_rule_tokens[j]) {
            rule_tokens[j].clone_from(q);
        }
    }
}

/// What a search's curation needs from its collection for the filter/sort rules.
pub struct FilterSortEnv<'a> {
    /// The most weighted `query_by` field's locale, symbols and separators.
    pub locale: &'a str,
    /// The most weighted `query_by` field's stemmer.
    pub stemmer: Option<&'a dyn ts_text::Stemmer>,
    /// The dictionaries `stem` rules stem through.
    pub stemming: Option<&'a Arc<crate::stemming::StemDictionaries>>,
    pub symbols: &'a [u8],
    pub separators: &'a [u8],
    /// The search's stopword set.
    pub stopwords: Option<&'a BTreeSet<String>>,
    /// Whether a `filter_by` parses against the collection's schema (v31 drops a rule whose filter does not).
    pub parses: &'a dyn Fn(&str) -> bool,
    /// v31 `check_for_curations` match: some document whose field is exactly these tokens.
    pub field_match: &'a dyn Fn(&str, &[String]) -> bool,
    pub seq_of: &'a dyn Fn(&str) -> Option<u32>,
}

/// v31 `Collection::process_filter_sort_curations` + `Index::process_filter_sort_curations` (collection.cpp:5257,
/// index.cpp:2950): the rules with a `filter_by` or `sort_by`, against the parsed query `include_tokens`.
/// `user_filter` is the search's `filter_by` (empty when none). Returns the filters to AND with it; updates the
/// query tokens, the curated sort, the metadata and the hits of matched dynamic rules.
pub fn process_filter_sort(
    c: &mut Curated,
    include_tokens: &mut Vec<String>,
    user_filter: &str,
    env: &FilterSortEnv<'_>,
) -> Vec<String> {
    let mut filters: Vec<String> = Vec::new();
    // The filter tree root's `filter_query`: the search's filter, a curation's when it was the first one, empty
    // once two are ANDed (a new root); None without a filter.
    let mut root_query: Option<String> = (!user_filter.trim().is_empty()).then(|| user_filter.to_string());
    let and_filter = |f: &str, filters: &mut Vec<String>, root_query: &mut Option<String>| {
        if f.is_empty() {
            return;
        }
        *root_query = Some(if root_query.is_none() { f.to_string() } else { String::new() });
        filters.push(f.to_string());
    };
    let rules = c.filter_sort.clone();
    let mut normalized_queries: Vec<String> = Vec::with_capacity(rules.len());
    let mut rule_token_sets: Vec<BTreeSet<String>> = Vec::with_capacity(rules.len());
    for (i, ov) in rules.iter().enumerate() {
        // A static rule's query is normalized with the search field's stemmer (collection.cpp:5277).
        let field_stemmer = if !ov.rule.dynamic_query && !ov.rule.dynamic_filter { env.stemmer } else { None };
        let mut normalized =
            normalize_rule_query(&ov.rule.query, env.locale, env.symbols, env.separators, field_stemmer);
        if has_placeholder(&normalized) {
            normalized = trim_curly_spaces(&normalized);
        }
        let mut rule_tokens: Vec<String> =
            normalized.split(' ').filter(|t| !t.is_empty()).map(str::to_string).collect();
        if c.matched_filter.contains(&i) {
            if ov.rule.stem {
                substitute_rule_stemmed_query_tokens(ov, include_tokens, env, &mut rule_tokens);
            }
            if let Some(sw) = env.stopwords.filter(|s| !s.is_empty()) {
                let kept: Vec<String> = rule_tokens.iter().filter(|t| !sw.contains(*t)).cloned().collect();
                if !kept.is_empty() {
                    rule_tokens = kept;
                }
            }
            normalized = rule_tokens.join(" ");
        }
        normalized_queries.push(normalized);
        rule_token_sets.push(rule_tokens.into_iter().collect());
    }
    let mut matched_dynamic: Vec<&Curation> = Vec::new();
    for (i, ov) in rules.iter().enumerate() {
        if !ov.rule.dynamic_query && !ov.rule.dynamic_filter {
            // v31 `static_filter_query_eval` (index.cpp:2813).
            let replaced_query = !ov.replace_query.is_empty() && c.matched_filter.contains(&i);
            let query = include_tokens.join(" ");
            let tag_matched = !ov.rule.tags.is_empty() && ov.rule.filter_by.is_empty() && ov.rule.query.is_empty();
            let wildcard_tag = ov.rule.tags.len() == 1 && ov.rule.tags.contains("*");
            let nq = &normalized_queries[i];
            let applies = replaced_query
                || tag_matched
                || wildcard_tag
                || (ov.rule.match_ == MATCH_EXACT && *nq == query)
                || (ov.rule.match_ == MATCH_CONTAINS && contains_word(&query, nq));
            if !applies || !(env.parses)(&ov.filter_by) {
                continue;
            }
            and_filter(&ov.filter_by, &mut filters, &mut root_query);
            if c.metadata.is_null() || c.metadata.as_object().is_some_and(serde_json::Map::is_empty) {
                c.metadata = ov.metadata.clone();
            }
            if ov.remove_matched_tokens && !replaced_query {
                remove_matched_tokens(include_tokens, &rule_token_sets[i]);
            }
            if ov.stop_processing {
                break;
            }
            continue;
        }
        // Placeholders in the rule's query (or filter) name fields; the query tokens (or the search's filter
        // values) they stand for fill the rule's `filter_by` and `sort_by`.
        let (rule_parts, processed): (Vec<String>, Vec<String>) = if ov.rule.dynamic_query {
            (
                normalized_queries[i].split(' ').filter(|t| !t.is_empty()).map(str::to_string).collect(),
                include_tokens.clone(),
            )
        } else if let Some(root) = &root_query {
            let rp = filter_tokens(&ov.rule.filter_by);
            let pt = filter_tokens(root);
            if rp.len() != pt.len() {
                continue;
            }
            (rp, pt)
        } else {
            (Vec::new(), Vec::new())
        };
        let exact = ov.rule.match_ == MATCH_EXACT;
        let mut filter_by = ov.filter_by.clone();
        let mut absorbed: BTreeSet<String> = BTreeSet::new();
        c.sort_by.clone_from(&ov.sort_by);
        if resolve_curation(
            &rule_parts,
            exact,
            &processed,
            &mut absorbed,
            &mut filter_by,
            &mut c.sort_by,
            env.field_match,
        ) {
            if c.metadata.is_null() || c.metadata.as_object().is_some_and(serde_json::Map::is_empty) {
                c.metadata = ov.metadata.clone();
            }
            if (env.parses)(&filter_by) {
                matched_dynamic.push(ov);
                if ov.remove_matched_tokens {
                    remove_matched_tokens(include_tokens, &absorbed);
                }
                and_filter(&filter_by, &mut filters, &mut root_query);
            }
            if ov.stop_processing {
                break;
            }
        } else {
            c.sort_by.clear();
        }
    }
    // Dropped hits of the matched dynamic rules take precedence over their added ones.
    let mut excluded_set: BTreeSet<u32> = BTreeSet::new();
    for ov in matched_dynamic {
        for id in &ov.drop_hits {
            if let Some(s) = (env.seq_of)(id) {
                c.excluded.push(s);
                excluded_set.insert(s);
            }
        }
        for (id, pos) in &ov.add_hits {
            if let Some(s) = (env.seq_of)(id)
                && !excluded_set.contains(&s)
            {
                c.included.push((s, *pos));
            }
        }
    }
    filters
}

/// The operands of a filter split at `:` with their operators and brackets trimmed (the tokenizer of v31's
/// dynamic filter rules, index.cpp:2978).
fn filter_tokens(filter: &str) -> Vec<String> {
    let tokens = ts_query::filter::tokenize_filter_query(filter).unwrap_or_default();
    let mut out = Vec::new();
    for t in tokens.iter().filter(|t| *t != "&&" && *t != "||") {
        for part in t.split(':').map(str::trim).filter(|p| !p.is_empty()) {
            let b = part.as_bytes();
            let Some(start) = b.iter().position(|&ch| ch.is_ascii_alphanumeric() || ch == b'{') else { continue };
            let mut end = b.len();
            while end > start && !(b[end - 1].is_ascii_alphanumeric() || b[end - 1] == b'}' || b[end - 1] == b'`') {
                end -= 1;
            }
            if end > start {
                out.push(String::from_utf8_lossy(&b[start..end]).into_owned());
            }
        }
    }
    out
}

fn is_placeholder_token(t: &str) -> bool {
    t.len() >= 2 && t.starts_with('{') && t.ends_with('}')
}

/// v31 `Index::resolve_curation` (index.cpp:2848): maps the rule's `{field}` placeholders to the query tokens
/// that match a field value exactly, then fills them into `filter_by` and `sort_by`.
fn resolve_curation(
    rule_tokens: &[String],
    exact: bool,
    query_tokens: &[String],
    absorbed: &mut BTreeSet<String>,
    filter_by: &mut String,
    sort_by: &mut String,
    field_match: &dyn Fn(&str, &[String]) -> bool,
) -> bool {
    let mut resolved = false;
    let (mut i, mut j) = (0, 0);
    let mut placeholders: Vec<(String, Vec<String>)> = Vec::new();
    'outer: while i < rule_tokens.len() {
        if is_placeholder_token(&rule_tokens[i]) {
            let mut field_names = vec![rule_tokens[i][1..rule_tokens[i].len() - 1].to_string()];
            i += 1;
            while i < rule_tokens.len() && is_placeholder_token(&rule_tokens[i]) {
                field_names.push(rule_tokens[i][1..rule_tokens[i].len() - 1].to_string());
                i += 1;
            }
            let mut matched: Vec<String> = Vec::new();
            while j < query_tokens.len() && (i == rule_tokens.len() || rule_tokens[i] != query_tokens[j]) {
                matched.push(query_tokens[j].clone());
                j += 1;
            }
            resolved = true;
            for (findex, field) in field_names.iter().enumerate() {
                let mut field_absorbed = Vec::new();
                resolved &=
                    check_for_curations(field, findex == 0, &mut matched, absorbed, &mut field_absorbed, field_match);
                if !resolved {
                    break 'outer;
                }
                match placeholders.iter_mut().find(|(f, _)| f == field) {
                    Some(p) => p.1 = field_absorbed,
                    None => placeholders.push((field.clone(), field_absorbed)),
                }
            }
        } else {
            while j < query_tokens.len() && query_tokens[j] != rule_tokens[i] {
                if exact {
                    return false;
                }
                j += 1;
            }
            if j == query_tokens.len() {
                return false;
            }
            i += 1;
            j += 1;
        }
    }
    if !resolved || (exact && query_tokens.len() != absorbed.len()) {
        return false;
    }
    for (field, tokens) in placeholders {
        let pattern = format!("{{{field}}}");
        let replacement = tokens.join(" ");
        if !filter_by.is_empty() {
            *filter_by = filter_by.replace(&pattern, &replacement);
        }
        if !sort_by.is_empty() {
            *sort_by = sort_by.replace(&pattern, &replacement);
        }
    }
    true
}

/// v31 `Index::check_for_curations` (index.cpp:3132): the longest window of `tokens` (anchored at the start
/// unless `slide_window`) that some document's `field` equals; its tokens leave `tokens` (with those before it).
fn check_for_curations(
    field: &str,
    slide_window: bool,
    tokens: &mut Vec<String>,
    absorbed: &mut BTreeSet<String>,
    field_absorbed: &mut Vec<String>,
    field_match: &dyn Fn(&str, &[String]) -> bool,
) -> bool {
    for window_len in (1..=tokens.len()).rev() {
        let mut start = 0;
        while start + window_len <= tokens.len() {
            let window = &tokens[start..start + window_len];
            if field_match(field, window) {
                let window_set: BTreeSet<&String> = window.iter().collect();
                let mut new_tokens = Vec::new();
                for t in &tokens[start..] {
                    if window_set.contains(t) {
                        absorbed.insert(t.clone());
                        field_absorbed.push(t.clone());
                    } else {
                        new_tokens.push(t.clone());
                    }
                }
                *tokens = new_tokens;
                return true;
            }
            if !slide_window {
                break;
            }
            start += 1;
        }
    }
    false
}
