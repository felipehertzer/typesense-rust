//! Named sets of rules kept in the store: the registry v31 writes twice, as `SynonymIndexManager`
//! (src/synonym_index_manager.cpp) and `CurationIndexManager` (src/curation_index_manager.cpp), here once over
//! the kind of set (`RuleSet`: `synonyms::SynonymIndex`, `curation::CurationIndex`).
//!
//! Store layout (v31's): `<SET_PREFIX>_<set>` = the set name; `<ITEM_PREFIX>_<set>_<id>` = a rule;
//! `<OLD_COLLECTION_PREFIX>_<collection>_<id>`: a pre-v30 collection's own rule, moved into the set
//! `<collection>_<kind>s_index` when the collection loads (`migrate_collection`).
//!
//! Deviations from v31: a rule key belongs to the set with the longest name it starts with
//! (`$NCY_a_b_x` to `a_b`, not `a`; v31 loads, replaces and deletes a set `a` by the key range `$NCY_a_`…, which
//! takes in the rules of `a_b` too); sets are listed by name (v31: hash order).

use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};
use ts_schema::{ApiError, ApiResult};
use ts_store::Store;

/// One kind of rule set (a set of synonyms, a set of curations).
pub trait RuleSet: Send + Sync + Sized {
    type Rule;
    /// What parsing a rule needs from the registry (curation `stem` rules: the stemming dictionaries).
    type Parser: Default + Send + Sync;
    /// The rule kind in messages and migrated set names: `synonym`, `curation`.
    const KIND: &'static str;
    /// `KIND` starting a sentence.
    const TITLE: &'static str;
    const SET_PREFIX: &'static str;
    const ITEM_PREFIX: &'static str;
    const OLD_COLLECTION_PREFIX: &'static str;

    /// An empty set `name`, storing its rules in `store`.
    fn new(name: &str, store: Option<Arc<Store>>) -> Self;
    /// Adds `rule`, replacing the one with its id; `write_to_store` stores it under `item_key`.
    fn add(&self, rule: Self::Rule, write_to_store: bool) -> ApiResult<()>;
    /// Removes rule `id` (404 when unknown), from the store too.
    fn remove(&self, id: &str) -> ApiResult<()>;
    fn get(&self, id: &str) -> Option<Self::Rule>;
    /// `limit` rules (all when 0) from `offset` (`page`).
    fn list(&self, limit: u32, offset: u32) -> ApiResult<Vec<Self::Rule>>;
    /// The set as the API shows it: `{"items": […], "name": …}`.
    fn to_view_json(&self) -> Value;
    /// One rule as the API shows it.
    fn rule_json(rule: &Self::Rule) -> Value;
    /// A rule of a request or of the store.
    fn parse(parser: &Self::Parser, j: &Value) -> ApiResult<Self::Rule>;
    /// v31 `validate_*_index`'s check of one item.
    fn check(j: &Value) -> ApiResult<()>;
}

/// The store key of set `name` of kind `I`.
pub fn set_key<I: RuleSet>(name: &str) -> String {
    format!("{}_{name}", I::SET_PREFIX)
}

/// The store key of rule `id` of set `set` of kind `I`.
pub fn item_key<I: RuleSet>(set: &str, id: &str) -> String {
    format!("{}_{set}_{id}", I::ITEM_PREFIX)
}

/// v31 `get_synonyms` / `get_curations(limit, offset)`: `limit` items (all when 0) from `offset` (400 at or past
/// the end, but for offset 0).
pub fn page<'a, T: Clone + 'a>(
    items: impl ExactSizeIterator<Item = &'a T>,
    limit: u32,
    offset: u32,
) -> ApiResult<Vec<T>> {
    let n = items.len();
    let offset = offset as usize;
    if offset > 0 && offset >= n {
        return Err(ApiError::bad_request("Invalid offset param."));
    }
    let take = if limit > 0 && offset + (limit as usize) < n { limit as usize } else { n - offset };
    Ok(items.skip(offset).take(take).cloned().collect())
}

/// The set a rule key `<item_prefix>_<set>_<id>` belongs to: the longest known set name it starts with.
fn owner<'n>(item_prefix: &str, key: &str, names: &'n [String]) -> Option<&'n str> {
    let rest = key.strip_prefix(item_prefix)?.strip_prefix('_')?;
    names
        .iter()
        .filter(|n| rest.len() > n.len() && rest.starts_with(n.as_str()) && rest.as_bytes()[n.len()] == b'_')
        .max_by_key(|n| n.len())
        .map(String::as_str)
}

/// The rule sets of one kind of a server (v31 `SynonymIndexManager`, `CurationIndexManager`).
pub struct RuleSets<I: RuleSet> {
    store: Option<Arc<Store>>,
    map: RwLock<BTreeMap<String, Arc<I>>>,
    pub(crate) parser: I::Parser,
}

impl<I: RuleSet> RuleSets<I> {
    pub fn new(store: Option<Arc<Store>>) -> Self {
        Self { store, map: RwLock::new(BTreeMap::new()), parser: I::Parser::default() }
    }

    /// A rule as stored: its JSON, parsed.
    fn parse_stored(&self, v: &[u8]) -> Result<I::Rule, String> {
        let j: Value = serde_json::from_slice(v).map_err(|e| e.to_string())?;
        I::parse(&self.parser, &j).map_err(|e| e.message)
    }

    pub fn names(&self) -> Vec<String> {
        self.map.read().expect("rule sets").keys().cloned().collect()
    }

    /// v31 `load_synonym_indices` / `load_curation_indices`: every stored set with its rules (bad rules are
    /// skipped).
    pub fn load(&self) -> anyhow::Result<()> {
        let Some(store) = &self.store else { return Ok(()) };
        let mut names = Vec::new();
        for kv in store.scan_prefix(format!("{}_", I::SET_PREFIX)) {
            let (_, v) = kv?;
            names.push(String::from_utf8_lossy(&v).into_owned());
        }
        let sets: BTreeMap<String, I> = names.iter().map(|n| (n.clone(), I::new(n, Some(store.clone())))).collect();
        for kv in store.scan_prefix(format!("{}_", I::ITEM_PREFIX)) {
            let (k, v) = kv?;
            let key = String::from_utf8_lossy(&k).into_owned();
            let Some(set) = owner(I::ITEM_PREFIX, &key, &names).and_then(|n| sets.get(n)) else { continue };
            match self.parse_stored(&v) {
                Ok(rule) => set.add(rule, false).map_err(|e| anyhow::anyhow!(e.message))?,
                Err(e) => eprintln!("Failed to parse {} {key}: {e}", I::KIND),
            }
        }
        let mut map = self.map.write().expect("rule sets");
        for (n, s) in sets {
            map.insert(n, Arc::new(s));
        }
        Ok(())
    }

    /// v31 `get_synonym_index` / `get_curation_index`: 404 "… index not found".
    pub fn get(&self, name: &str) -> ApiResult<Arc<I>> {
        self.map
            .read()
            .expect("rule sets")
            .get(name)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("{} index not found", I::TITLE)))
    }

    pub fn exists(&self, name: &str) -> bool {
        self.map.read().expect("rule sets").contains_key(name)
    }

    /// v31 `add_synonym_index` / `add_curation_index`: puts `index` under `name`, replacing the set there.
    pub fn add_index(&self, name: &str, index: I, write_to_store: bool) -> ApiResult<Arc<I>> {
        let index = Arc::new(index);
        self.map.write().expect("rule sets").insert(name.to_string(), index.clone());
        if write_to_store && let Some(store) = &self.store {
            store.insert(set_key::<I>(name), name).map_err(|_| ApiError::new(500, "Unable to insert into store."))?;
        }
        Ok(index)
    }

    /// Removes the stored rules of the set `name`.
    fn remove_item_keys(&self, name: &str) -> ApiResult<()> {
        let Some(store) = &self.store else { return Ok(()) };
        let mut names = self.names();
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
        let err = || ApiError::new(500, format!("Error while removing existing {}s from disk.", I::KIND));
        // One write for them all (v31 writes each delete on its own: a set of 100 rules was 100 writes).
        let mut batch = ts_store::Batch::default();
        for kv in store.scan_prefix(format!("{}_{name}_", I::ITEM_PREFIX)) {
            let (k, _) = kv.map_err(|_| err())?;
            if owner(I::ITEM_PREFIX, &String::from_utf8_lossy(&k), &names) == Some(name) {
                batch.delete(&k);
            }
        }
        if batch.is_empty() {
            return Ok(());
        }
        store.write(batch).map_err(|_| err())
    }

    /// v31 `remove_synonym_index` / `remove_curation_index`.
    pub fn remove_index(&self, name: &str) -> ApiResult<()> {
        if !self.exists(name) {
            return Err(ApiError::not_found(format!("{} index not found", I::TITLE)));
        }
        self.remove_item_keys(name)?;
        self.map.write().expect("rule sets").remove(name);
        if let Some(store) = &self.store {
            store.remove(set_key::<I>(name)).map_err(|_| ApiError::new(500, "Unable to delete from store."))?;
        }
        Ok(())
    }

    /// v31 `get_all_synonym_indices_json` / `get_all_curation_indices_json`.
    pub fn all_json(&self) -> Value {
        let sets: Vec<Arc<I>> = self.map.read().expect("rule sets").values().cloned().collect();
        Value::Array(sets.iter().map(|s| s.to_view_json()).collect())
    }

    /// v31 `validate_synonym_index` / `validate_curation_index`.
    pub fn validate(payload: &Value) -> ApiResult<()> {
        let Some(o) = payload.as_object() else {
            return Err(ApiError::bad_request(format!("Invalid {} index format", I::KIND)));
        };
        if !o.get("name").is_some_and(Value::is_string) {
            return Err(ApiError::bad_request("Missing or invalid 'name' field"));
        }
        let Some(items) = o.get("items").and_then(Value::as_array) else {
            return Err(ApiError::bad_request("Missing or invalid 'items' field"));
        };
        items.iter().try_for_each(I::check)
    }

    /// v31 `upsert_synonym_set` / `upsert_curation_set`: the set `name` becomes `items`.
    pub fn upsert_set(&self, name: &str, items: &Value) -> ApiResult<Value> {
        let Some(items) = items.as_array() else {
            return Err(ApiError::bad_request("Invalid 'items' field; must be an array"));
        };
        let rules = items.iter().map(|i| I::parse(&self.parser, i)).collect::<ApiResult<Vec<_>>>()?;
        self.remove_item_keys(name)?;
        let index = I::new(name, self.store.clone());
        for r in rules {
            index.add(r, true)?;
        }
        Ok(self.add_index(name, index, true)?.to_view_json())
    }

    /// v31 `list_synonym_items` / `list_curation_items`.
    pub fn list_items(&self, name: &str, limit: u32, offset: u32) -> ApiResult<Value> {
        let rules = self.get(name)?.list(limit, offset)?;
        Ok(Value::Array(rules.iter().map(I::rule_json).collect()))
    }

    /// v31 `get_synonym_item` / `get_curation_item`.
    pub fn get_item(&self, name: &str, id: &str) -> ApiResult<Value> {
        self.get(name)?.get(id).map(|r| I::rule_json(&r)).ok_or_else(|| ApiError::not_found("Not Found"))
    }

    /// v31 `upsert_synonym_item` / `upsert_curation_item`.
    pub fn upsert_item(&self, name: &str, rule: &Value) -> ApiResult<()> {
        let set = self.get(name)?;
        set.add(I::parse(&self.parser, rule)?, true)
    }

    /// v31 `delete_synonym_item` / `delete_curation_item`.
    pub fn delete_item(&self, name: &str, id: &str) -> ApiResult<()> {
        self.get(name)?.remove(id)
    }

    /// v31 `load_collection`'s migration (collection_manager.cpp:3975 synonyms, :4019 curations): a pre-v30
    /// collection's rules (`<OLD_COLLECTION_PREFIX>_<collection>_<id>`) go into the set
    /// `<collection>_<kind>s_index`. Returns the set's name when the set was made now; the caller links the
    /// collection to it. Deviation: the caller also stores the link in the collection's meta (v31 keeps it in
    /// memory, so a second restart loses it: v31 bug 9).
    pub fn migrate_collection(&self, collection: &str) -> anyhow::Result<Option<String>> {
        let Some(store) = &self.store else { return Ok(None) };
        let mut rules = Vec::new();
        for kv in store.scan_prefix(format!("{}_{collection}_", I::OLD_COLLECTION_PREFIX)) {
            let (_, v) = kv?;
            rules.push(v);
        }
        if rules.is_empty() {
            return Ok(None);
        }
        let name = format!("{collection}_{}s_index", I::KIND);
        if self.exists(&name) {
            return Ok(None);
        }
        let set =
            self.add_index(&name, I::new(&name, Some(store.clone())), true).map_err(|e| anyhow::anyhow!(e.message))?;
        for v in rules {
            match self.parse_stored(&v) {
                Ok(rule) => {
                    if let Err(e) = set.add(rule, true) {
                        eprintln!("Error while adding {}: {}", I::KIND, e.message);
                    }
                }
                Err(e) => eprintln!("Skipping loading of {}: {e}", I::KIND),
            }
        }
        Ok(Some(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_owner_prefers_longest_set_name() {
        let names = vec!["a".to_string(), "a_b".to_string()];
        assert_eq!(owner("$NCY", "$NCY_a_b_x", &names), Some("a_b"));
        assert_eq!(owner("$NCY", "$NCY_a_x", &names), Some("a"));
        assert_eq!(owner("$NCY", "$NCY_c_x", &names), None);
    }

    #[test]
    fn a_page_starts_at_its_offset() {
        let items = [1, 2, 3, 4];
        assert_eq!(page(items.iter(), 0, 0).unwrap(), vec![1, 2, 3, 4]);
        assert_eq!(page(items.iter(), 2, 1).unwrap(), vec![2, 3]);
        assert_eq!(page(items.iter(), 9, 3).unwrap(), vec![4]);
        assert_eq!(page(items.iter(), 1, 4).unwrap_err().message, "Invalid offset param.");
        assert_eq!(page(std::iter::empty::<&i32>(), 0, 0).unwrap(), Vec::<i32>::new());
    }
}
