//! v31 `AuthManager` (src/auth_manager.cpp): the key store and the per-key authorization checks.

use crate::key::{ApiKey, PREFIX_LEN, is_non_negative_int64, keys_match, parse_json};
use crate::scoped::{hmac_sha256_base64, split_scoped_key};
use crate::{
    AUTH_JOIN_POLICY_PARAM, AUTH_RESOLVED_COLLECTION_PARAM, DOCUMENTS_EXPORT_ACTION, DOCUMENTS_GET_ACTION,
    DOCUMENTS_SEARCH_ACTION,
};
use regex::bytes::{Regex, RegexBuilder};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use ts_schema::{ApiError, ApiResult};
use ts_store::{Batch, Store, keys};

/// Next key id: a 4-byte big-endian counter bumped with the store's `UInt64AddOperator` merge.
pub const API_KEY_NEXT_ID_KEY: &str = "$KN";
/// Keys are stored under `$KP_<id in decimal>`.
pub const API_KEYS_PREFIX: &str = "$KP";

pub fn api_key_store_key(id: u32) -> String {
    format!("{API_KEYS_PREFIX}_{id}")
}

/// A request's target collection and the key that must allow it (v31 `collection_key_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionKey {
    pub collection: String,
    pub api_key: String,
}

impl CollectionKey {
    pub fn new(collection: impl Into<String>, api_key: impl Into<String>) -> Self {
        Self { collection: collection.into(), api_key: api_key.into() }
    }
}

/// Stored search presets, by name (v31 `CollectionManager::preset_configs`).
pub trait Presets {
    fn preset(&self, name: &str) -> Option<&Value>;
}

impl<S: std::hash::BuildHasher> Presets for HashMap<String, Value, S> {
    fn preset(&self, name: &str) -> Option<&Value> {
        self.get(name)
    }
}

impl Presets for BTreeMap<String, Value> {
    fn preset(&self, name: &str) -> Option<&Value> {
        self.get(name)
    }
}

/// No presets.
impl Presets for () {
    fn preset(&self, _: &str) -> Option<&Value> {
        None
    }
}

/// A key in memory, with its collection patterns compiled once.
struct Entry {
    key: ApiKey,
    /// `std::regex_match(collection, std::regex(pattern))` per allowed collection; `None` where v31's
    /// `std::regex` constructor throws (src/auth_manager.cpp:299), which never matches.
    patterns: Vec<Option<Regex>>,
}

impl Entry {
    fn new(key: ApiKey) -> Self {
        let patterns = key.collections.iter().map(|p| compile_full_match(p)).collect();
        Self { key, patterns }
    }
}

/// A pattern matched against the whole collection name, like `std::regex_match` (ECMAScript grammar, on
/// bytes: `.`, `\d`, `\w` and `\s` are ASCII). The pattern is checked alone first, so wrapping it in a group
/// cannot repair an unbalanced `)`. Rust's regex dialect differs from ECMAScript at the edges: `(?` other than
/// `(?:` is refused, as libstdc++ refuses inline flags and named groups (so `(?i)books` grants nothing); the
/// lookaheads `(?=` `(?!` that v31 would run are refused too, since this engine has none.
fn compile_full_match(pattern: &str) -> Option<Regex> {
    if has_special_group(pattern.as_bytes()) {
        return None;
    }
    let build = |p: &str| RegexBuilder::new(p).unicode(false).build().ok();
    build(pattern)?;
    build(&format!(r"\A(?:{pattern})\z"))
}

/// Whether a `(` outside a bracket expression and not escaped is followed by `?` and then not by `:`.
fn has_special_group(p: &[u8]) -> bool {
    let mut i = 0;
    while i < p.len() {
        match p[i] {
            b'\\' => i += 1,
            b'[' => {
                // A `]` right after `[` or `[^` is a literal.
                i += 1;
                if p.get(i) == Some(&b'^') {
                    i += 1;
                }
                if p.get(i) == Some(&b']') {
                    i += 1;
                }
                while i < p.len() && p[i] != b']' {
                    i += if p[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'(' if p.get(i + 1) == Some(&b'?') && p.get(i + 2) != Some(&b':') => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

struct Inner {
    /// By key value (bytes, so a 4-byte scoped prefix that splits a character still finds its keys).
    keys: BTreeMap<Vec<u8>, Entry>,
    next_id: u32,
}

/// Key storage and request authorization.
pub struct AuthManager {
    store: Arc<Store>,
    bootstrap_auth_key: String,
    health_rusage_api_key: String,
    inner: RwLock<Inner>,
}

pub(crate) fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl AuthManager {
    /// `AuthManager::init`: loads the keys stored in a v31 data dir.
    pub fn open(store: Arc<Store>, bootstrap_auth_key: &str) -> ApiResult<Self> {
        let next_id = match store.get(API_KEY_NEXT_ID_KEY) {
            Ok(Some(v)) => keys::deserialize_u32(&v),
            Ok(None) => 0,
            Err(_) => return Err(ApiError::new(500, "Error while fetching the next API key id from the store.")),
        };
        let mut map = BTreeMap::new();
        for row in stored_rows(&store) {
            let key = ApiKey::load(&row)?;
            // `htrie_map::emplace` keeps the first key of a value.
            map.entry(key.value.as_bytes().to_vec()).or_insert_with(|| Entry::new(key));
        }
        Ok(Self {
            store,
            bootstrap_auth_key: bootstrap_auth_key.to_string(),
            health_rusage_api_key: String::new(),
            inner: RwLock::new(Inner { keys: map, next_id }),
        })
    }

    /// `--health-rusage-api-key`: also accepted by `GET /health_with_rusage`.
    pub fn with_health_rusage_api_key(mut self, key: impl Into<String>) -> Self {
        self.health_rusage_api_key = key.into();
        self
    }

    pub fn bootstrap_auth_key(&self) -> &str {
        &self.bootstrap_auth_key
    }

    pub(crate) fn health_rusage_api_key(&self) -> &str {
        &self.health_rusage_api_key
    }

    /// `list_keys`: every stored key in store order (`$KP_0`, `$KP_1`, `$KP_10`, `$KP_2`, ...). v31 truncates
    /// the values here; this returns them whole and leaves truncation to the listing JSON.
    pub fn list_keys(&self) -> ApiResult<Vec<ApiKey>> {
        let _r = self.inner.read().unwrap();
        stored_rows(&self.store).map(|row| ApiKey::load(&row)).collect()
    }

    /// `get_key`: from the store, value whole (see [`ApiKey::to_listing_json`]).
    pub fn get_key(&self, id: u32) -> ApiResult<ApiKey> {
        let _r = self.inner.read().unwrap();
        self.get_key_unlocked(id)
    }

    fn get_key_unlocked(&self, id: u32) -> ApiResult<ApiKey> {
        match self.store.get(api_key_store_key(id)) {
            Ok(Some(json)) => ApiKey::load(&json),
            Ok(None) => Err(ApiError::not_found("Not found.")),
            Err(_) => Err(ApiError::new(500, "Error while fetching key from store.")),
        }
    }

    /// `create_key`: assigns the next id and stores the key. 409 when the value is taken or is the bootstrap key.
    pub fn create_key(&self, mut api_key: ApiKey) -> ApiResult<ApiKey> {
        let mut inner = self.inner.write().unwrap();
        if inner.keys.contains_key(api_key.value.as_bytes()) || api_key.value == self.bootstrap_auth_key {
            return Err(ApiError::new(409, "API key generation conflict."));
        }
        // v31 bumps `$KN` and then writes the key; one batch keeps the two together.
        api_key.id = inner.next_id;
        inner.next_id = inner.next_id.wrapping_add(1);
        let mut batch = Batch::default();
        batch.merge(API_KEY_NEXT_ID_KEY, keys::serialize_u32(1));
        batch.put(api_key_store_key(api_key.id), ts_json::to_string(&api_key.to_json()));
        if self.store.write(batch).is_err() {
            return Err(ApiError::new(500, "Could not store generated API key."));
        }
        inner.keys.insert(api_key.value.as_bytes().to_vec(), Entry::new(api_key.clone()));
        Ok(api_key)
    }

    /// `remove_key`: the removed key.
    pub fn remove_key(&self, id: u32) -> ApiResult<ApiKey> {
        let mut inner = self.inner.write().unwrap();
        let key = self.get_key_unlocked(id)?;
        if self.store.remove(api_key_store_key(id)).is_err() {
            return Err(ApiError::new(500, "Could not delete API key."));
        }
        inner.keys.remove(key.value.as_bytes());
        Ok(key)
    }

    /// `update_key`: replaces key `id`, whose value cannot change.
    pub fn update_key(&self, id: u32, api_key: ApiKey) -> ApiResult<ApiKey> {
        let mut inner = self.inner.write().unwrap();
        let existing = self.get_key_unlocked(id)?;
        if existing.value != api_key.value {
            return Err(ApiError::bad_request("API key value cannot be updated."));
        }
        if self.store.insert(api_key_store_key(id), ts_json::to_string(&api_key.to_json())).is_err() {
            return Err(ApiError::new(500, "Could not update API key."));
        }
        inner.keys.insert(api_key.value.as_bytes().to_vec(), Entry::new(api_key.clone()));
        Ok(api_key)
    }

    /// `do_housekeeping` → `remove_expired_keys`: deletes keys with `autodelete` whose `expires_at` has
    /// passed. Returns the ids removed.
    pub fn do_housekeeping(&self) -> Vec<u32> {
        let now = now_secs();
        let Ok(keys) = self.list_keys() else { return Vec::new() };
        keys.into_iter()
            .filter(|k| k.autodelete && now > k.expires_at)
            .filter_map(|k| self.remove_key(k.id).ok().map(|k| k.id))
            .collect()
    }

    /// `get_api_key_collections`: the collections a (non-scoped) key allows, empty for an unknown key. v31's
    /// `GET /collections` lists only these.
    pub fn api_key_collections(&self, value: &str) -> Vec<String> {
        let inner = self.inner.read().unwrap();
        inner.keys.get(value.as_bytes()).map_or_default(|e| e.key.collections.clone())
    }

    /// `get_api_key_prefix`: the prefix written to the access log. For a scoped key it is the parent's prefix
    /// once the signature checks out.
    pub fn api_key_prefix(&self, value: &str) -> String {
        if value.is_empty() {
            return String::new();
        }
        let truncated = || lossy_prefix(value.as_bytes());
        let inner = self.inner.read().unwrap();
        if value == self.bootstrap_auth_key || inner.keys.contains_key(value.as_bytes()) {
            return truncated();
        }
        if let Some(p) = split_scoped_key(value)
            && parse_json(&p.params).is_ok_and(|v| v.is_object())
            && prefix_range(&inner.keys, &p.prefix)
                .any(|e| hmac_sha256_base64(e.key.value.as_bytes(), &p.params).as_bytes() == p.digest)
        {
            return String::from_utf8_lossy(&p.prefix).into_owned();
        }
        truncated()
    }

    /// `AuthManager::authenticate`: whether every `(collection, key)` pair may perform `action`. The bootstrap
    /// key passes at once (pairs after it are not checked). On success, the embedded parameters of each pair:
    /// a scoped key's search parameters plus the collection it was authorized for, or the parent key's join
    /// policy. Pairs not reached stay empty.
    pub fn authenticate(
        &self,
        action: &str,
        collection_keys: &[CollectionKey],
        presets: &dyn Presets,
    ) -> Option<Vec<Map<String, Value>>> {
        let inner = self.inner.read().unwrap();
        let now = now_secs();
        let mut out = vec![Map::new(); collection_keys.len()];
        for (i, ck) in collection_keys.iter().enumerate() {
            if ck.api_key.is_empty() {
                return None;
            }
            if keys_match(ck.api_key.as_bytes(), self.bootstrap_auth_key.as_bytes()) {
                return Some(out);
            }
            let mut embedded = Map::new();
            if let Some(entry) = inner.keys.get(ck.api_key.as_bytes()) {
                if !auth_against_key(&ck.collection, action, entry, false, now) {
                    return None;
                }
                let reads = [DOCUMENTS_SEARCH_ACTION, DOCUMENTS_GET_ACTION, DOCUMENTS_EXPORT_ACTION];
                if reads.contains(&action) && !entry.key.joins.is_null() {
                    embedded.insert(AUTH_JOIN_POLICY_PARAM.into(), entry.key.joins.clone());
                }
            } else {
                embedded = authenticate_scoped(&inner, ck, action, presets, now)?;
            }
            out[i] = embedded;
        }
        Some(out)
    }
}

fn stored_rows(store: &Store) -> impl Iterator<Item = Box<[u8]>> + '_ {
    // `scan_fill("$KP_", "$KP`")`; an iterator error ends the scan, as an invalid RocksDB iterator does.
    store.scan_prefix(format!("{API_KEYS_PREFIX}_")).map_while(Result::ok).map(|(_, v)| v)
}

fn lossy_prefix(b: &[u8]) -> String {
    String::from_utf8_lossy(b.get(..PREFIX_LEN).unwrap_or(b)).into_owned()
}

fn prefix_range<'a>(keys: &'a BTreeMap<Vec<u8>, Entry>, prefix: &'a [u8]) -> impl Iterator<Item = &'a Entry> + 'a {
    keys.range(prefix.to_vec()..).take_while(move |(k, _)| k.starts_with(prefix)).map(|(_, e)| e)
}

/// v31 `AuthManager::fmt_error`: the error with the key's prefix and SHA-256, so the log names the key without
/// holding it.
fn fmt_error(error: &str, key: &str) -> String {
    let prefix: String = key.chars().take(crate::PREFIX_LEN).collect();
    format!("{error} Key prefix: {prefix}, SHA256: {}", crate::hash_sha256(key))
}

/// `auth_against_key` (src/auth_manager.cpp:308). `search_only` is the scoped-key check: the parent must allow
/// exactly `documents:search`.
fn auth_against_key(req_collection: &str, action: &str, entry: &Entry, search_only: bool, now: u64) -> bool {
    let key = &entry.key;
    if now > key.expires_at {
        eprintln!("{}", fmt_error("Rejecting expired API key.", &key.value));
        return false;
    }
    if search_only {
        if key.actions.len() != 1 || key.actions[0] != DOCUMENTS_SEARCH_ACTION {
            eprintln!(
                "{}",
                fmt_error(&format!("Parent API key must allow only `{DOCUMENTS_SEARCH_ACTION}` action."), &key.value)
            );
            return false;
        }
    } else {
        let allowed = key.actions.iter().any(|allowed| {
            if allowed == "*" || (action != "*" && allowed == action) {
                return true;
            }
            // `resource:*`, compared with the first piece of `StringUtils::split(action, ":")`.
            allowed.len() >= 2
                && allowed.ends_with(":*")
                && ts_schema::split_trimmed(action, ':').first().is_some_and(|r| *r == allowed[..allowed.len() - 2])
        });
        if !allowed {
            return false;
        }
    }
    // One collection the key does not allow rejects the whole request.
    key.collections.iter().zip(&entry.patterns).any(|(allowed, pattern)| {
        allowed == "*"
            || allowed == req_collection
            || req_collection.is_empty()
            || pattern.as_ref().is_some_and(|re| re.is_match(req_collection.as_bytes()))
    })
}

/// `authenticate_parse_params` (src/auth_manager.cpp:367): a scoped key, accepted only for searches.
fn authenticate_scoped(
    inner: &Inner,
    ck: &CollectionKey,
    action: &str,
    presets: &dyn Presets,
    now: u64,
) -> Option<Map<String, Value>> {
    if action != DOCUMENTS_SEARCH_ACTION {
        return None;
    }
    let payload = split_scoped_key(&ck.api_key)?;
    // Several keys can share the 4-byte prefix; the signature picks the parent.
    let parent = prefix_range(&inner.keys, &payload.prefix).find(|e| {
        keys_match(&payload.digest, hmac_sha256_base64(e.key.value.as_bytes(), &payload.params).as_bytes())
    })?;

    let Ok(Value::Object(mut embedded)) = parse_json(&payload.params) else {
        return None;
    };
    // Reserved for the parent's policy: a payload cannot forge or widen it.
    embedded.remove(AUTH_JOIN_POLICY_PARAM);

    let effective_collection = resolve_scoped_search_collection(&ck.collection, &embedded, presets)?;
    if !auth_against_key(&effective_collection, action, parent, true, now) {
        return None;
    }
    if let Some(exp) = embedded.get("expires_at") {
        if !is_non_negative_int64(exp) {
            return None;
        }
        // The parent's expiry wins when it is earlier.
        let expiry = parent.key.expires_at.min(exp.as_u64().unwrap_or(0));
        if now > expiry {
            return None;
        }
    }
    if !parent.key.joins.is_null() {
        embedded.insert(AUTH_JOIN_POLICY_PARAM.into(), parent.key.joins.clone());
    }
    embedded.insert(AUTH_RESOLVED_COLLECTION_PARAM.into(), effective_collection.into());
    Some(embedded)
}

/// `resolve_scoped_search_collection` (src/auth_manager.cpp:255): the collection a scoped search really
/// targets. The key's own `collection` must agree with the request's; without one, an embedded single-search
/// preset can name it when the request does not. `None` is a conflict (or a non-string `collection`).
fn resolve_scoped_search_collection(
    request_collection: &str,
    embedded: &Map<String, Value>,
    presets: &dyn Presets,
) -> Option<String> {
    let Some(collection) = embedded.get("collection") else {
        if !request_collection.is_empty() {
            return Some(request_collection.to_string());
        }
        let preset_collection = embedded
            .get("preset")
            .and_then(Value::as_str)
            .and_then(|name| presets.preset(name))
            .and_then(Value::as_object)
            .filter(|config| !config.contains_key("searches"))
            .and_then(|config| config.get("collection"))
            .and_then(Value::as_str)
            .filter(|c| !c.is_empty());
        return Some(preset_collection.unwrap_or(request_collection).to_string());
    };
    let embedded_collection = collection.as_str()?;
    if embedded_collection.is_empty() {
        return Some(request_collection.to_string());
    }
    if request_collection.is_empty() {
        return Some(embedded_collection.to_string());
    }
    (request_collection == embedded_collection).then(|| request_collection.to_string())
}
