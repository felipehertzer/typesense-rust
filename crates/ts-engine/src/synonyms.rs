//! Synonym sets (v31 `SynonymIndex` and `SynonymIndexManager`, src/synonym_index.cpp and
//! src/synonym_index_manager.cpp): named sets of synonym rules that a search expands its query with
//! (`synonym_reduction`), attached to a collection (`synonym_sets` in its schema) or named per search.
//!
//! Store layout (v31's, so a v31 data dir loads as is; the registry is `rule_sets::RuleSets`):
//! - `$SI_<set>` = the set name;
//! - `$NCY_<set>_<id>` = the rule as `to_view_json`;
//! - `$CY_<collection>_<id>`: a pre-v30 collection's own rule, moved into the set `<collection>_synonyms_index`
//!   when the collection loads.
//!
//! Deviations from v31:
//! - a rule key `$NCY_a_b_x` belongs to the set with the longest name it starts with (`rule_sets`);
//! - a removed rule's tokens leave the fuzzy matcher at once (v31's ART of a trie node keeps them, so they
//!   keep counting against the 10-candidate cap);
//! - sets are listed by name (v31: hash order); a search's sets are merged in a fixed order, the search's own
//!   first, then the collection's (v31: `std::unordered_set` order).

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, RwLock};
use ts_schema::{ApiError, ApiResult};
use ts_store::Store;

use crate::rule_sets::{RuleSet, RuleSets, item_key, page};

pub const SET_PREFIX: &str = "$SI";
pub const ITEM_PREFIX: &str = "$NCY";
pub const OLD_COLLECTION_PREFIX: &str = "$CY";

/// v31 `MAX_PREFIX_LEN` (art.h): the key bytes an ART node keeps.
const MAX_PREFIX_LEN: usize = 10;
/// v31 `get_matching_children`: at most this many children match a token by typo or prefix.
const MAX_MATCHING_CHILDREN: usize = 10;
/// v31 `synonym_reduction`'s `kMaxExpansionsPerCell`.
const MAX_EXPANSIONS_PER_CELL: usize = 200;

/// One rule (v31 `synonym_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Synonym {
    pub id: String,
    pub raw_root: String,
    pub root: Vec<String>,
    pub raw_synonyms: Vec<String>,
    pub synonyms: Vec<Vec<String>>,
    pub locale: String,
    pub symbols: Vec<u8>,
}

/// v31 `Tokenizer(text, true, false, locale, symbols).tokenize(tokens)`.
fn tokenize(text: &str, locale: &str, symbols: &[u8]) -> ApiResult<Vec<String>> {
    let opts = ts_text::TokenizerOptions { normalize: true, locale, symbols_to_index: symbols, ..Default::default() };
    ts_text::tokenize(text, opts).map_err(|e| ApiError::bad_request(e.to_string()))
}

impl Synonym {
    /// v31 `synonym_t::parse`. Deviations: a `symbols_to_index` or `id` that is not all strings is refused with
    /// a 400 (v31 throws from `get<>`).
    pub fn parse(j: &Value) -> ApiResult<Synonym> {
        let bad = |m: &str| Err(ApiError::bad_request(m));
        let Some(o) = j.as_object() else { return bad("Missing `id` field.") };
        if !o.contains_key("id") {
            return bad("Missing `id` field.");
        }
        let Some(syns) = o.get("synonyms") else { return bad("Could not find an array of `synonyms`") };
        let syns = match syns {
            Value::Array(a) if !a.is_empty() => a,
            _ => return bad("Could not find an array of `synonyms`"),
        };
        let mut syn = Synonym::default();
        if let Some(l) = o.get("locale") {
            match l {
                Value::String(s) => syn.locale.clone_from(s),
                _ => return bad("Synonym `locale` should be a string.`"),
            }
        }
        if let Some(s) = o.get("symbols_to_index") {
            let arr = match s {
                Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_string) => a,
                _ => return bad("Synonym `symbols_to_index` should be an array of strings."),
            };
            for sym in arr.iter().filter_map(Value::as_str) {
                if sym.len() != 1 {
                    return bad("Synonym `symbols_to_index` should be an array of single character symbols.");
                }
                syn.symbols.push(sym.as_bytes()[0]);
            }
        }
        if let Some(root) = o.get("root") {
            let tokens = match root {
                Value::String(s) => {
                    syn.raw_root.clone_from(s);
                    tokenize(s, &syn.locale, &syn.symbols)?
                }
                // Typesense 0.23.1 and below stored the root as an array of tokens.
                Value::Array(a) => {
                    let mut t = Vec::with_capacity(a.len());
                    for e in a {
                        match e.as_str() {
                            Some(s) => t.push(s.to_string()),
                            None => return bad("Synonym root is not valid."),
                        }
                    }
                    syn.raw_root = t.join(" ");
                    t
                }
                _ => return bad("Key `root` should be a string."),
            };
            syn.root = tokens;
        }
        for s in syns {
            let tokens = match s {
                Value::String(text) => {
                    syn.raw_synonyms.push(text.clone());
                    tokenize(text, &syn.locale, &syn.symbols)?
                }
                Value::Array(a) => {
                    if a.is_empty() || !a.iter().all(|e| e.as_str().is_some_and(|x| !x.is_empty())) {
                        return bad("Could not find a valid string array of `synonyms`");
                    }
                    let t: Vec<String> = a.iter().filter_map(Value::as_str).map(str::to_string).collect();
                    syn.raw_synonyms.push(t.join(" "));
                    t
                }
                _ => return bad("Could not find a valid string array of `synonyms`"),
            };
            syn.synonyms.push(tokens);
        }
        syn.id = match &o["id"] {
            Value::String(s) => s.clone(),
            _ => return bad("Synonym `id` should be a string."),
        };
        Ok(syn)
    }

    /// v31 `synonym_t::to_view_json` (keys in nlohmann's order).
    pub fn to_view_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), json!(self.id));
        if !self.locale.is_empty() {
            m.insert("locale".into(), json!(self.locale));
        }
        m.insert("root".into(), json!(self.raw_root));
        if !self.symbols.is_empty() {
            let s: Vec<String> = self.symbols.iter().map(|c| (*c as char).to_string()).collect();
            m.insert("symbols_to_index".into(), json!(s));
        }
        m.insert("synonyms".into(), json!(self.raw_synonyms));
        Value::Object(m)
    }
}

/// v31 `within_synonym_distance`: optimal-string-alignment distance of the whole keys (for a prefix, of any
/// prefix of `candidate`) within `max_distance`.
fn within_synonym_distance(token: &[u8], candidate: &[u8], max_distance: u32, prefix: bool) -> bool {
    let n = token.len();
    let mut pp = vec![0u32; n + 1];
    let mut prev: Vec<u32> = (0..=n as u32).collect();
    let mut cur = vec![0u32; n + 1];
    for ci in 1..=candidate.len() {
        cur[0] = ci as u32;
        for ti in 1..=n {
            cur[ti] =
                (prev[ti] + 1).min(cur[ti - 1] + 1).min(prev[ti - 1] + u32::from(candidate[ci - 1] != token[ti - 1]));
            if ci > 1 && ti > 1 && candidate[ci - 1] == token[ti - 2] && candidate[ci - 2] == token[ti - 1] {
                cur[ti] = cur[ti].min(pp[ti - 2] + 1);
            }
        }
        if prefix && cur[n] <= max_distance {
            return true;
        }
        std::mem::swap(&mut pp, &mut prev);
        std::mem::swap(&mut prev, &mut cur);
    }
    !prefix && prev[n] <= max_distance
}

/// A trie node of rule tokens (v31 `synonym_node_t`).
#[derive(Debug, Default)]
struct Node {
    children: BTreeMap<String, Node>,
    terminal_ids: Vec<String>,
}

/// v31 `synonym_match_t`.
struct SynMatch {
    id: String,
    start: usize,
    end: usize,
}

impl Node {
    fn add_path(&mut self, tokens: &[String], id: &str) {
        let mut node = self;
        for (i, t) in tokens.iter().enumerate() {
            node = node.children.entry(t.clone()).or_default();
            if i == tokens.len() - 1 {
                node.terminal_ids.push(id.to_string());
            }
        }
    }

    fn remove_path(&mut self, tokens: &[String], id: &str) {
        let mut node = self;
        for (i, t) in tokens.iter().enumerate() {
            let Some(child) = node.children.get_mut(t) else { return };
            if i == tokens.len() - 1
                && let Some(pos) = child.terminal_ids.iter().position(|x| x == id)
            {
                child.terminal_ids.remove(pos);
            }
            node = child;
        }
    }

    /// v31 `synonym_node_t::cleanup`: drops the nodes that end no rule and lead to none.
    fn cleanup(&mut self) {
        self.children.retain(|_, c| {
            c.cleanup();
            !(c.terminal_ids.is_empty() && c.children.is_empty())
        });
    }

    /// v31 `get_matching_children`: the child of `token` itself, else up to 10 within `num_typos` typos
    /// (or extending it, for `prefix`).
    fn matching_children(&self, token: &str, num_typos: u32, prefix: bool) -> Vec<(&str, &Node)> {
        if let Some((k, c)) = self.children.get_key_value(token) {
            return vec![(k.as_str(), c)];
        }
        if num_typos == 0 && !prefix {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (key, child) in &self.children {
            if num_typos == 0 {
                // A prefix search without typos: the keys starting with the token.
                if !key.starts_with(token) {
                    continue;
                }
            } else {
                if !ts_search::text::fuzzy_accepts(token, key, prefix, num_typos) {
                    continue;
                }
                if (token.len() > MAX_PREFIX_LEN || key.len() > MAX_PREFIX_LEN)
                    && !within_synonym_distance(token.as_bytes(), key.as_bytes(), num_typos, prefix)
                {
                    continue;
                }
            }
            out.push((key.as_str(), child));
            if out.len() == MAX_MATCHING_CHILDREN {
                break;
            }
        }
        out
    }

    /// v31 `synonym_node_t::get_synonyms`: the rules ending at this node or below, matched from `start`.
    fn matches(
        &self,
        tokens: &[String],
        out: &mut Vec<SynMatch>,
        num_typos: u32,
        prefix: bool,
        start: usize,
        current: usize,
    ) {
        if current > tokens.len() {
            return;
        }
        for id in &self.terminal_ids {
            out.push(SynMatch { id: id.clone(), start, end: current });
        }
        if current == tokens.len() {
            return;
        }
        for (_, child) in self.matching_children(&tokens[current], num_typos, prefix) {
            child.matches(tokens, out, num_typos, prefix, start, current + 1);
        }
    }
}

/// A rule trie on its own (v31 `synonym_node_t`), for tests of its matching.
#[derive(Debug, Default)]
pub struct SynonymNode(Node);

impl SynonymNode {
    /// v31 `synonym_node_t::add`.
    pub fn add(&mut self, syn: &Synonym) {
        if !syn.raw_root.is_empty() {
            self.0.add_path(&syn.root, &syn.id);
        }
        for s in &syn.synonyms {
            self.0.add_path(s, &syn.id);
        }
    }

    /// The tokens of v31 `get_matching_children`'s nodes.
    pub fn matching_children(&self, token: &str, num_typos: u32, prefix: bool) -> Vec<String> {
        self.0.matching_children(token, num_typos, prefix).into_iter().map(|(k, _)| k.to_string()).collect()
    }
}

#[derive(Debug, Default)]
struct Inner {
    ids: HashMap<String, u32>,
    next: u32,
    defs: BTreeMap<u32, Synonym>,
    root: Node,
}

/// One synonym set (v31 `SynonymIndex`).
pub struct SynonymIndex {
    name: String,
    store: Option<Arc<Store>>,
    inner: RwLock<Inner>,
}

impl SynonymIndex {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn len(&self) -> usize {
        self.inner.read().expect("synonyms").defs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// v31 `SynonymIndex::synonym_reduction`: every way of writing `tokens` with the set's rules, other than
    /// `tokens` itself, appended to `results` in sorted order.
    pub fn reduction(
        &self,
        tokens: &[String],
        locale: &str,
        prefix: bool,
        num_typos: u32,
        results: &mut Vec<Vec<String>>,
    ) {
        let inner = self.inner.read().expect("synonyms");
        if inner.defs.is_empty() {
            return;
        }
        let n = tokens.len();
        let mut dp: Vec<BTreeSet<Vec<String>>> = vec![BTreeSet::new(); n + 1];
        let mut matches: Vec<Vec<SynMatch>> = Vec::with_capacity(n);
        for i in 0..n {
            let mut m = Vec::new();
            inner.root.matches(tokens, &mut m, num_typos, prefix, i, i);
            matches.push(m);
        }
        let capped_insert = |cell: &mut BTreeSet<Vec<String>>, candidate: Vec<String>| {
            if cell.len() < MAX_EXPANSIONS_PER_CELL {
                cell.insert(candidate);
            }
        };
        dp[n].insert(Vec::new());
        for i in (0..n).rev() {
            let (head, tail) = dp.split_at_mut(i + 1);
            let cell = &mut head[i];
            for suffix in &tail[0] {
                let mut e = Vec::with_capacity(1 + suffix.len());
                e.push(tokens[i].clone());
                e.extend(suffix.iter().cloned());
                capped_insert(cell, e);
            }
            for sm in &matches[i] {
                let Some(def) = inner.ids.get(&sm.id).and_then(|x| inner.defs.get(x)) else { continue };
                if def.locale != locale {
                    continue;
                }
                if !def.root.is_empty() && def.root[..] != tokens[sm.start..sm.end] {
                    continue;
                }
                let end_cell = &tail[sm.end - i - 1];
                let mut add: Vec<Vec<String>> = Vec::new();
                for suffix in end_cell {
                    for syn_tokens in &def.synonyms {
                        let mut e = Vec::with_capacity(syn_tokens.len() + suffix.len());
                        e.extend(syn_tokens.iter().cloned());
                        e.extend(suffix.iter().cloned());
                        add.push(e);
                    }
                }
                for e in add {
                    capped_insert(cell, e);
                }
            }
        }
        for e in &dp[0] {
            if e[..] != tokens[..] {
                results.push(e.clone());
            }
        }
    }
}

impl RuleSet for SynonymIndex {
    type Rule = Synonym;
    type Parser = ();
    const KIND: &'static str = "synonym";
    const TITLE: &'static str = "Synonym";
    const SET_PREFIX: &'static str = SET_PREFIX;
    const ITEM_PREFIX: &'static str = ITEM_PREFIX;
    const OLD_COLLECTION_PREFIX: &'static str = OLD_COLLECTION_PREFIX;

    fn new(name: &str, store: Option<Arc<Store>>) -> Self {
        Self { name: name.to_string(), store, inner: RwLock::new(Inner::default()) }
    }

    /// v31 `add_synonym`: replaces a rule with the same id; `write_to_store` stores it under `$NCY_<set>_<id>`.
    fn add(&self, syn: Synonym, write_to_store: bool) -> ApiResult<()> {
        if self.inner.read().expect("synonyms").ids.contains_key(&syn.id) {
            self.remove(&syn.id)?;
        }
        let view = syn.to_view_json();
        let id = syn.id.clone();
        {
            let mut inner = self.inner.write().expect("synonyms");
            if !syn.raw_root.is_empty() {
                inner.root.add_path(&syn.root, &id);
            }
            for s in &syn.synonyms {
                inner.root.add_path(s, &id);
            }
            let index = inner.next;
            inner.defs.insert(index, syn);
            inner.ids.insert(id.clone(), index);
            inner.next += 1;
        }
        if write_to_store && let Some(store) = &self.store {
            store
                .insert(item_key::<Self>(&self.name, &id), ts_json::to_string(&view))
                .map_err(|_| ApiError::new(500, "Error while storing the synonym on disk."))?;
        }
        Ok(())
    }

    /// v31 `remove_synonym`.
    fn remove(&self, id: &str) -> ApiResult<()> {
        let mut inner = self.inner.write().expect("synonyms");
        let Some(&index) = inner.ids.get(id) else {
            return Err(ApiError::not_found("Could not find that `id`."));
        };
        if let Some(store) = &self.store {
            store
                .remove(item_key::<Self>(&self.name, id))
                .map_err(|_| ApiError::new(500, "Error while deleting the synonym from disk."))?;
        }
        let syn = inner.defs.remove(&index).expect("indexed rule");
        inner.ids.remove(id);
        if !syn.raw_root.is_empty() {
            inner.root.remove_path(&syn.root, id);
        }
        for s in &syn.synonyms {
            inner.root.remove_path(s, id);
        }
        inner.root.cleanup();
        Ok(())
    }

    fn get(&self, id: &str) -> Option<Synonym> {
        let inner = self.inner.read().expect("synonyms");
        inner.ids.get(id).and_then(|i| inner.defs.get(i)).cloned()
    }

    /// v31 `get_synonyms(limit, offset)`: the rules in the order they were added.
    fn list(&self, limit: u32, offset: u32) -> ApiResult<Vec<Synonym>> {
        page(self.inner.read().expect("synonyms").defs.values(), limit, offset)
    }

    /// v31 `SynonymIndex::to_view_json`.
    fn to_view_json(&self) -> Value {
        let inner = self.inner.read().expect("synonyms");
        let items: Vec<Value> = inner.defs.values().map(Synonym::to_view_json).collect();
        json!({ "items": items, "name": self.name })
    }

    fn rule_json(rule: &Synonym) -> Value {
        rule.to_view_json()
    }

    fn parse((): &(), j: &Value) -> ApiResult<Synonym> {
        Synonym::parse(j)
    }

    fn check(j: &Value) -> ApiResult<()> {
        Synonym::parse(j).map(drop)
    }
}

impl std::fmt::Debug for SynonymIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SynonymIndex").field("name", &self.name).field("rules", &self.len()).finish()
    }
}

/// The synonym sets of a server (v31 `SynonymIndexManager`).
pub type SynonymSets = RuleSets<SynonymIndex>;

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(j: Value) -> Synonym {
        Synonym::parse(&j).expect("valid rule")
    }

    fn reduce(set: &SynonymIndex, q: &[&str], prefix: bool, typos: u32) -> Vec<Vec<String>> {
        let tokens: Vec<String> = q.iter().map(std::string::ToString::to_string).collect();
        let mut out = Vec::new();
        set.reduction(&tokens, "", prefix, typos, &mut out);
        out
    }

    fn v(x: &[&[&str]]) -> Vec<Vec<String>> {
        x.iter().map(|e| e.iter().map(std::string::ToString::to_string).collect()).collect()
    }

    #[test]
    fn parse_like_v31() {
        let s = rule(json!({"id": "syn-1", "root": "Ocean", "synonyms": ["Sea"]}));
        assert_eq!((s.root.clone(), s.synonyms), (vec!["ocean".to_string()], v(&[&["sea"]])));
        let p = rule(json!({"id": "p", "root": "+", "synonyms": ["plus", "#"], "symbols_to_index": ["+", "#"]}));
        assert_eq!(p.root, vec!["+"]);
        assert_eq!(p.synonyms, v(&[&["plus"], &["#"]]));
        assert_eq!(p.to_view_json()["symbols_to_index"], json!(["+", "#"]));
        let err = |j: Value| Synonym::parse(&j).unwrap_err().message;
        assert_eq!(err(json!({"root": "a", "synonyms": ["b"]})), "Missing `id` field.");
        assert_eq!(err(json!({"id": "a"})), "Could not find an array of `synonyms`");
        assert_eq!(err(json!({"id": "a", "synonyms": []})), "Could not find an array of `synonyms`");
        assert_eq!(err(json!({"id": "a", "synonyms": ["b"], "root": 1})), "Key `root` should be a string.");
        assert_eq!(err(json!({"id": "a", "synonyms": [[]]})), "Could not find a valid string array of `synonyms`");
        assert_eq!(err(json!({"id": "a", "synonyms": ["b"], "locale": 1})), "Synonym `locale` should be a string.`");
        assert_eq!(
            err(json!({"id": "a", "synonyms": ["b"], "symbols_to_index": ["ab"]})),
            "Synonym `symbols_to_index` should be an array of single character symbols."
        );
    }

    #[test]
    fn one_way_and_multi_way_reduction() {
        let set = SynonymIndex::new("s", None);
        set.add(rule(json!({"id": "1", "root": "ocean", "synonyms": ["sea"]})), false).unwrap();
        set.add(rule(json!({"id": "2", "synonyms": ["ipod", "i pod", "pod"]})), false).unwrap();
        assert_eq!(reduce(&set, &["ocean"], false, 0), v(&[&["sea"]]));
        assert_eq!(reduce(&set, &["sea"], false, 0), Vec::<Vec<String>>::new());
        // v31's expansion table: each matched span is replaced on its own too (`i` + `pod` → `i ipod`, `i i pod`).
        assert_eq!(
            reduce(&set, &["i", "pod"], false, 0),
            v(&[&["i", "i", "pod"], &["i", "ipod"], &["ipod"], &["pod"]])
        );
        assert_eq!(
            reduce(&set, &["ipod", "ocean"], false, 0),
            v(&[&["i", "pod", "ocean"], &["i", "pod", "sea"], &["ipod", "sea"], &["pod", "ocean"], &["pod", "sea"]])
        );
        set.remove("2").unwrap();
        assert_eq!(reduce(&set, &["ipod"], false, 0), Vec::<Vec<String>>::new());
        assert_eq!(set.remove("2").unwrap_err().code, 404);
    }

    #[test]
    fn typos_and_prefix() {
        let set = SynonymIndex::new("s", None);
        set.add(rule(json!({"id": "1", "synonyms": ["television", "tv"]})), false).unwrap();
        assert_eq!(reduce(&set, &["televisoin"], false, 0), Vec::<Vec<String>>::new());
        // A typo match expands to every token list of the rule, the matched one written correctly too.
        assert_eq!(reduce(&set, &["televisoin"], false, 1), v(&[&["television"], &["tv"]]));
        assert_eq!(reduce(&set, &["telev"], true, 0), v(&[&["television"], &["tv"]]));
    }
}
