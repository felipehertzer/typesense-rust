//! v31 analytics (src/analytics_manager.cpp, search_analytics.cpp, doc_analytics.cpp): rules that count or log
//! search and document events, the `/analytics/*` answers, the search capture, and what a flush persists.
//!
//! - **Search rules** (`event_type: search`): `popular_queries` and `nohits_queries` count queries (by `q`, and
//!   `filter_by` / `analytics_tag` when they are `meta_fields`) into a destination collection (`count`, kept to
//!   the rule's `limit`); `log` keeps the events. Searches feed them when `capture_search_requests` (and the
//!   server runs with `enable-search-analytics`): each user's queries are kept apart and, at a flush, only the
//!   last of each typing burst counts (a query followed by the next within 4 s is a prefix of it).
//! - **Document rules** (`click`, `conversion`, `visit`, `custom`): `counter` adds the rule's `weight` to a
//!   counter field of the documents; `log` keeps the events.
//! - A flush (`analytics-flush-interval`, or `POST /analytics/flush`) writes the logged events to the events
//!   store (`analytics-dir`, `<user>%<rule>%<timestamp>` keys) and the counts into the destination collections.
//!
//! Lists come out in the order of v31's `std::unordered_map`s. Where v31 is wrong the Rust manager does it right:
//! the per-IP event limit answers 429 (v31: 500).

use crate::cxx_unordered::{CxxHashMap, CxxUnorderedMap};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use ts_schema::{ApiError, ApiResult};
use ts_store::Store;

/// v31 `AnalyticsManager::ANALYTICS_RULE_PREFIX` / `OLD_ANALYTICS_RULE_PREFIX`.
pub const RULE_PREFIX: &str = "$NAR";
pub const OLD_RULE_PREFIX: &str = "$AR";
pub const POPULAR_QUERIES: &str = "popular_queries";
pub const NOHITS_QUERIES: &str = "nohits_queries";
pub const LOG: &str = "log";
pub const COUNTER: &str = "counter";
/// v31 `SearchAnalytics::QUERY_FINALIZATION_INTERVAL_MICROS`.
pub const QUERY_FINALIZATION_INTERVAL_MICROS: u64 = 4_000_000;
const MAX_QUERY_LENGTH: usize = 1024;
/// v31 `DELAY_WRITE_RULE_SIZE`: with more rules a scheduled flush spreads its writes over the interval.
pub const DELAY_WRITE_RULE_SIZE: usize = 4;
const EVENTS_RATE_LIMIT_SEC: u64 = 60;

fn now_us() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)
}

fn bad(m: impl Into<String>) -> ApiError {
    ApiError::bad_request(m)
}

/// v31 `search_event_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchEvent {
    pub query: String,
    pub event_type: String,
    pub timestamp: u64,
    pub user_id: String,
    pub filter_str: String,
    pub tag_str: String,
}

impl SearchEvent {
    /// v31 `search_event_t::to_json`.
    pub fn to_json(&self, collection: &str, name: &str) -> Value {
        let mut o = Map::new();
        o.insert("query".into(), json!(self.query));
        o.insert("event_type".into(), json!(self.event_type));
        o.insert("timestamp".into(), json!(self.timestamp));
        o.insert("user_id".into(), json!(self.user_id));
        if !self.filter_str.is_empty() {
            o.insert("filter_by".into(), json!(self.filter_str));
        }
        if !self.tag_str.is_empty() {
            o.insert("analytics_tag".into(), json!(self.tag_str));
        }
        o.insert("collection".into(), json!(collection));
        o.insert("name".into(), json!(name));
        Value::Object(o)
    }

    /// The counting key (v31 `search_event_t::operator==`): query, filter and tag.
    fn key(&self) -> SearchKey {
        SearchKey { query: self.query.clone(), filter: self.filter_str.clone(), tag: self.tag_str.clone() }
    }
}

/// v31 `search_event_t` as a `query_counts` key: equal on query, filter and tag, hashed (`search_event_t::Hash`)
/// as `std::hash<std::string>` of the three joined with nothing between them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SearchKey {
    pub query: String,
    pub filter: String,
    pub tag: String,
}

impl crate::cxx_unordered::CxxHash for SearchKey {
    fn cxx_hash(&self) -> u64 {
        crate::cxx_unordered::std_hash(&format!("{}{}{}", self.query, self.filter, self.tag))
    }
}

/// v31 `doc_event_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct DocEvent {
    pub query: String,
    pub event_type: String,
    pub timestamp: u64,
    pub user_id: String,
    pub doc_id: String,
    pub doc_ids: Vec<String>,
    pub name: String,
    pub data: Vec<(String, String)>,
}

impl DocEvent {
    /// v31 `doc_event_t::to_json`.
    pub fn to_json(&self, collection: &str) -> Value {
        let mut o = Map::new();
        o.insert("query".into(), json!(self.query));
        o.insert("event_type".into(), json!(self.event_type));
        o.insert("timestamp".into(), json!(self.timestamp));
        o.insert("user_id".into(), json!(self.user_id));
        if !self.doc_ids.is_empty() {
            o.insert("doc_ids".into(), json!(self.doc_ids));
        } else if !self.doc_id.is_empty() {
            o.insert("doc_id".into(), json!(self.doc_id));
        }
        o.insert("name".into(), json!(self.name));
        o.insert("collection".into(), json!(collection));
        if self.event_type == "custom" {
            for (k, v) in &self.data {
                o.insert(k.clone(), json!(v));
            }
        }
        Value::Object(o)
    }
}

/// v31 `doc_rule_config_t`.
#[derive(Debug, Clone)]
struct DocRule {
    name: String,
    type_: String,
    collection: String,
    event_type: String,
    counter_field: String,
    rule_tag: String,
    weight: u32,
    destination_collection: String,
}

impl DocRule {
    fn to_json(&self) -> Value {
        let mut o = json!({"name": self.name, "type": self.type_, "collection": self.collection, "event_type": self.event_type, "rule_tag": self.rule_tag});
        if !self.counter_field.is_empty() {
            o["params"]["counter_field"] = json!(self.counter_field);
        }
        if !self.destination_collection.is_empty() {
            o["params"]["destination_collection"] = json!(self.destination_collection);
        }
        if self.weight > 0 {
            o["params"]["weight"] = json!(self.weight);
        }
        o
    }
}

/// v31 `doc_counter_event_t`.
#[derive(Debug, Clone, Default)]
pub struct DocCounter {
    pub counter_field: String,
    pub docid_counts: BTreeMap<String, u64>,
    pub weight: u64,
    pub destination_collection: String,
}

impl DocCounter {
    /// v31 `doc_counter_event_t::serialize_as_docs`: one update line per document.
    fn serialize_as_docs(&self) -> Vec<String> {
        self.docid_counts
            .iter()
            .map(|(id, n)| {
                ts_json::to_string(&json!({"id": id, "$operations": {"increment": {(self.counter_field.clone()): n}}}))
            })
            .collect()
    }
}

/// v31 `search_rule_config_t`.
#[derive(Debug, Clone)]
struct SearchRule {
    name: String,
    type_: String,
    collection: String,
    event_type: String,
    rule_tag: String,
    limit: u32,
    destination_collection: String,
    expand_query: bool,
    capture_search_requests: bool,
    meta_fields: BTreeSet<String>,
}

impl SearchRule {
    fn to_json(&self) -> Value {
        let mut o = json!({"name": self.name, "type": self.type_, "collection": self.collection, "event_type": self.event_type, "rule_tag": self.rule_tag});
        if self.limit > 0 {
            o["params"]["limit"] = json!(self.limit);
        }
        if !self.destination_collection.is_empty() {
            o["params"]["destination_collection"] = json!(self.destination_collection);
        }
        if !self.meta_fields.is_empty() {
            o["params"]["meta_fields"] = json!(self.meta_fields);
        }
        o["params"]["expand_query"] = json!(self.expand_query);
        o["params"]["capture_search_requests"] = json!(self.capture_search_requests);
        o
    }
}

/// v31 `search_counter_event_t`: the counts in a `std::unordered_map<search_event_t, uint64_t>`, whose order is the
/// order the flush imports them in (and so the order equal counts come back in from the destination).
#[derive(Debug, Clone, Default)]
pub struct SearchCounter {
    pub query_counts: CxxHashMap<SearchKey, (SearchEvent, u64)>,
    pub destination_collection: String,
    pub meta_fields: BTreeSet<String>,
    pub limit: u32,
}

impl SearchCounter {
    /// v31 `search_counter_event_t::serialize_as_docs`: one emplace line per query, its id the wyhash of the
    /// query (and its filter and tag when they are meta fields).
    pub fn serialize_as_docs(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.query_counts.len());
        for (_, (ev, n)) in self.query_counts.iter() {
            let mut id_source = ev.query.clone();
            let with_filter = self.meta_fields.contains("filter_by") && !ev.filter_str.is_empty();
            let with_tag = self.meta_fields.contains("analytics_tag") && !ev.tag_str.is_empty();
            if with_filter {
                let _ = write!(id_source, "|filter:{}", ev.filter_str);
            }
            if with_tag {
                let _ = write!(id_source, "|tag:{}", ev.tag_str);
            }
            let mut doc = Map::new();
            doc.insert("id".into(), json!(crate::wyhash::hash_wy(id_source.as_bytes()).to_string()));
            doc.insert("q".into(), json!(ev.query));
            if with_filter {
                doc.insert("filter_by".into(), json!(ev.filter_str));
            }
            if with_tag {
                doc.insert("analytics_tag".into(), json!(ev.tag_str));
            }
            doc.insert("$operations".into(), json!({"increment": {"count": n}}));
            out.push(ts_json::to_string(&Value::Object(doc)));
        }
        out
    }

    fn clear(&mut self) {
        self.query_counts.clear();
    }
}

/// v31 `search_internal_event_t`: a search, for the capturing rules.
#[derive(Debug, Clone)]
pub struct InternalEvent {
    pub type_: &'static str,
    pub collection: String,
    pub q: String,
    pub expanded_q: String,
    pub user_id: String,
    pub filter_by: String,
    pub analytics_tag: String,
}

type PrefixQueues = CxxUnorderedMap<CxxUnorderedMap<Vec<SearchEvent>>>;

#[derive(Default)]
struct Inner {
    rules_map: HashMap<String, &'static str>,
    rules: HashMap<String, Value>,
    // DocAnalytics
    doc_rules: CxxUnorderedMap<DocRule>,
    doc_log_events: CxxUnorderedMap<Vec<DocEvent>>,
    doc_counter_events: CxxUnorderedMap<DocCounter>,
    // SearchAnalytics
    search_rules: CxxUnorderedMap<SearchRule>,
    collection_rules_map: HashMap<String, Vec<String>>,
    search_log_events: CxxUnorderedMap<Vec<SearchEvent>>,
    search_counter_events: CxxUnorderedMap<SearchCounter>,
    popular_prefix: PrefixQueues,
    nohits_prefix: PrefixQueues,
    log_prefix: PrefixQueues,
    /// v31 `external_events_cache`: per client IP, the minute's start and its events.
    events_cache: HashMap<String, (u64, u64)>,
    events_cache_order: Vec<String>,
}

/// What a flush writes (v31 `persist_analytics_db_events`, `persist_db_events`).
#[derive(Debug, Default)]
pub struct FlushWork {
    /// The logged events, one batch per rule, for the events store.
    pub log_payloads: Vec<Value>,
    /// (destination collection, update lines) of the document counters.
    pub doc_counters: Vec<(String, Vec<String>)>,
    /// (destination collection, emplace lines, limit) of the query counters.
    pub search_counters: Vec<(String, Vec<String>, u32)>,
    /// Rules held (more than `DELAY_WRITE_RULE_SIZE`: a scheduled flush spreads its writes).
    pub num_rules: usize,
}

/// v31 `AnalyticsManager`.
pub struct Analytics {
    store: Option<Arc<Store>>,
    events_store: RwLock<Option<Arc<Store>>>,
    minute_rate_limit: AtomicU32,
    rate_limit_enabled: AtomicBool,
    events_cache_capacity: AtomicU32,
    inner: Mutex<Inner>,
    flush_requested: Mutex<bool>,
    flush_cv: Condvar,
}

/// The JSON number `v` as v31's `get<uint64_t>()` reads it (a float truncated).
fn as_u64_like(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_i64().map(|i| i as u64)).or_else(|| v.as_f64().map(|f| f as u64)).unwrap_or(0)
}

fn str_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

impl Analytics {
    /// The manager on the main store (rules as `$NAR_<name>`); `None` keeps the rules in memory.
    pub fn new(store: Option<Arc<Store>>) -> Self {
        Self {
            store,
            events_store: RwLock::new(None),
            minute_rate_limit: AtomicU32::new(5),
            rate_limit_enabled: AtomicBool::new(true),
            events_cache_capacity: AtomicU32::new(128),
            inner: Mutex::new(Inner::default()),
            flush_requested: Mutex::new(false),
            flush_cv: Condvar::new(),
        }
    }

    /// v31 `AnalyticsManager::init`: the events store (`analytics-dir`) and the per-IP event limit.
    pub fn init(&self, events_store: Option<Arc<Store>>, minute_rate_limit: u32) {
        self.events_cache_capacity.store(if events_store.is_some() { 1024 } else { 128 }, Ordering::Relaxed);
        *self.events_store.write().expect("events store") = events_store;
        self.minute_rate_limit.store(minute_rate_limit, Ordering::Relaxed);
    }

    /// The events store (`analytics-dir`), when there is one.
    pub fn events_store(&self) -> Option<Arc<Store>> {
        self.events_store.read().expect("events store").clone()
    }

    /// v31 `resetToggleRateLimit` (test builds): the per-IP limit on or off, its counts cleared.
    pub fn set_rate_limit_enabled(&self, on: bool) {
        let mut g = self.lock();
        g.events_cache.clear();
        g.events_cache_order.clear();
        self.rate_limit_enabled.store(on, Ordering::Relaxed);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// v31 `AnalyticsManager::create_rule`. `collection_exists` checks the named collections for a live
    /// request (`is_live_req`); `None` skips the checks (rules loaded from the store).
    pub fn create_rule(
        &self,
        payload: &mut Value,
        upsert: bool,
        write_to_disk: bool,
        collection_exists: Option<&dyn Fn(&str) -> bool>,
    ) -> ApiResult<Value> {
        let mut g = self.lock();
        self.create_rule_locked(&mut g, payload, upsert, write_to_disk, collection_exists)
    }

    fn create_rule_locked(
        &self,
        g: &mut Inner,
        payload: &mut Value,
        upsert: bool,
        write_to_disk: bool,
        collection_exists: Option<&dyn Fn(&str) -> bool>,
    ) -> ApiResult<Value> {
        let Some(name) = payload.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).map(str::to_string)
        else {
            return Err(bad("Name is required when creating an analytics rule"));
        };
        let update = match g.rules_map.contains_key(&name) {
            true if upsert => true,
            true => return Err(bad("Rule already exists")),
            false => false,
        };
        let response;
        if !update {
            let Some(event_type) = payload.get("event_type").and_then(Value::as_str).map(str::to_string) else {
                return Err(bad("Event type is required when creating a new analytics rule"));
            };
            let Some(type_) = payload.get("type").and_then(Value::as_str).map(str::to_string) else {
                return Err(bad("Type is required when creating a new analytics rule"));
            };
            let Some(collection) = payload.get("collection").and_then(Value::as_str).map(str::to_string) else {
                return Err(bad("Collection is required when creating a new analytics rule"));
            };
            if let Some(exists) = collection_exists
                && !exists(&collection)
            {
                return Err(bad(format!("Collection {collection} does not exist")));
            }
            if payload.get("rule_tag").is_some_and(|t| !t.is_string()) {
                return Err(bad("Rule tag should be a string"));
            }
            let is_doc = doc_rule_type_ok(&event_type, &type_);
            let is_search = search_rule_type_ok(&event_type, &type_);
            if !is_doc && !is_search {
                return Err(bad("Event type or type is invalid (or) combination of both is invalid"));
            }
            response = if is_doc {
                doc_create_rule(g, payload, false, collection_exists)?
            } else {
                search_create_rule(g, payload, false, collection_exists)?
            };
            self.write_rule(&name, &response, write_to_disk)?;
            g.rules_map.insert(name.clone(), if is_doc { "doc" } else { "search" });
            g.rules.insert(name, response.clone());
        } else {
            let existing = g.rules.get(&name).cloned().unwrap_or(Value::Null);
            for (k, what) in [
                ("type", "Rule type cannot be changed"),
                ("collection", "Rule collection cannot be changed"),
                ("event_type", "Rule event type cannot be changed"),
            ] {
                if let Some(v) = payload.get(k)
                    && v.as_str() != existing.get(k).and_then(Value::as_str)
                {
                    return Err(bad(what));
                }
            }
            if payload.get("rule_tag").is_some_and(|t| !t.is_string()) {
                return Err(bad("Rule tag should be a string"));
            }
            response = match g.rules_map.get(&name).copied() {
                Some("doc") => doc_create_rule(g, payload, true, collection_exists)?,
                Some(_) => search_create_rule(g, payload, true, collection_exists)?,
                None => return Err(bad("Rule not found")),
            };
            self.write_rule(&name, &response, write_to_disk)?;
            g.rules.insert(name, response.clone());
        }
        Ok(response)
    }

    fn write_rule(&self, name: &str, rule: &Value, write_to_disk: bool) -> ApiResult<()> {
        if write_to_disk
            && let Some(store) = &self.store
            && store.insert(format!("{RULE_PREFIX}_{name}"), ts_json::to_string(rule)).is_err()
        {
            return Err(ApiError::new(500, "Error while storing the config to disk."));
        }
        Ok(())
    }

    /// v31 `process_create_rule_request` (`POST /analytics/rules`): one rule, or an array answered item by item.
    pub fn process_create_rule_request(
        &self,
        payload: &mut Value,
        collection_exists: Option<&dyn Fn(&str) -> bool>,
    ) -> ApiResult<Value> {
        if let Some(rules) = payload.as_array_mut() {
            let mut out = Vec::with_capacity(rules.len());
            for rule in rules.iter_mut() {
                match self.create_rule(rule, false, true, collection_exists) {
                    Ok(v) => out.push(v),
                    Err(e) => out.push(json!({"error": e.message})),
                }
            }
            return Ok(Value::Array(out));
        }
        self.create_rule(payload, false, true, collection_exists).map_err(|e| bad(e.message))
    }

    /// v31 `create_old_rule`: a v30 rule (`$AR_`) as the rules it becomes (409 when the name exists).
    pub fn create_old_rule(&self, payload: &Value, collection_exists: Option<&dyn Fn(&str) -> bool>) -> ApiResult<()> {
        let fail = |m: String| Err(bad(format!("Rule Migration failed. {m}")));
        let Some(name) = payload.get("name").and_then(Value::as_str) else { return fail("name is required".into()) };
        if self.lock().rules_map.contains_key(name) {
            return Err(ApiError::new(409, "Rule already exists"));
        }
        let Some(type_) = payload.get("type").and_then(Value::as_str) else { return fail("type is required".into()) };
        if ![COUNTER, POPULAR_QUERIES, NOHITS_QUERIES].contains(&type_) {
            return fail(format!("{type_} is invalid"));
        }
        let Some(params) = payload.get("params").filter(|p| p.is_object()) else {
            return fail("params is required".into());
        };
        let destination = params.get("destination").cloned().unwrap_or(Value::Null);
        if json_empty(&destination) {
            return fail("params.destination is empty".into());
        }
        let Some(destination_collection) = destination.get("collection").and_then(Value::as_str) else {
            return fail("params.destination.collection is required".into());
        };
        if destination_collection.is_empty() {
            return fail("params.destination.collection is empty".into());
        }
        let source = params.get("source").cloned().unwrap_or(Value::Null);
        if json_empty(&source) {
            return fail("params.source is empty".into());
        }
        let collections: Vec<String> =
            match source.get("collections").and_then(Value::as_array).filter(|a| !a.is_empty()) {
                Some(a) => a.iter().map(|c| c.as_str().unwrap_or("").to_string()).collect(),
                None => return fail("params.collections is required".into()),
            };
        let duplicate_name = collections.len() != 1;
        if type_ == POPULAR_QUERIES || type_ == NOHITS_QUERIES {
            let limit = params.get("limit").filter(|l| l.is_i64() || l.is_u64()).map_or(0, as_u64_like);
            let enable_auto_aggregation =
                source.get("enable_auto_aggregation").and_then(Value::as_bool).unwrap_or(true);
            let meta_fields: Vec<Value> =
                params.get("meta_fields").and_then(Value::as_array).cloned().unwrap_or_default();
            let events: Vec<Value> = source.get("events").and_then(Value::as_array).cloned().unwrap_or_default();
            if events.len() > 1 {
                return fail("params.events should have only one event".into());
            }
            let mut event_name = name.to_string();
            if let Some(ev) = events.first() {
                event_name = str_of(ev, "name");
                if event_name.is_empty() {
                    return fail("params.events.name is empty".into());
                }
            }
            let expand_query = params.get("expand_query").and_then(Value::as_bool).unwrap_or(false);
            for collection in &collections {
                let mut rule = json!({
                    "name": if duplicate_name { format!("{event_name}_{collection}") } else { event_name.clone() },
                    "type": type_, "collection": collection, "event_type": "search", "rule_tag": name,
                    "params": {"destination_collection": destination_collection, "source": source, "limit": limit,
                               "capture_search_requests": enable_auto_aggregation, "expand_query": expand_query,
                               "meta_fields": meta_fields},
                });
                self.create_rule(&mut rule, false, true, collection_exists).map_err(|e| bad(e.message))?;
            }
        } else {
            let Some(counter_field) = destination.get("counter_field").and_then(Value::as_str) else {
                return fail("params.destination.counter_field is required".into());
            };
            if counter_field.is_empty() {
                return fail("params.destination.counter_field is empty".into());
            }
            let Some(events) = source.get("events").and_then(Value::as_array) else {
                return fail("params.events is required".into());
            };
            if events.is_empty() {
                return fail("params.events is empty".into());
            }
            for ev in events {
                let Some(event_name) = ev.get("name").and_then(Value::as_str) else {
                    return fail("params.events.name is required".into());
                };
                if event_name.is_empty() {
                    return fail("params.events.name is empty".into());
                }
                let weight = ev.get("weight").filter(|w| w.is_i64() || w.is_u64()).map_or(1, as_u64_like);
                let Some(event_type) = ev.get("type").and_then(Value::as_str) else {
                    return fail("params.events.type is required".into());
                };
                if event_type.is_empty() {
                    return fail("params.events.type is empty".into());
                }
                for collection in &collections {
                    let mut rule = json!({
                        "name": if duplicate_name { format!("{event_name}_{collection}") } else { event_name.to_string() },
                        "type": type_, "collection": collection, "event_type": event_type, "rule_tag": name,
                        "params": {"destination_collection": destination_collection, "counter_field": counter_field, "weight": weight},
                    });
                    self.create_rule(&mut rule, false, true, collection_exists).map_err(|e| bad(e.message))?;
                }
            }
        }
        Ok(())
    }

    /// v31 `remove_rule`: the rule as it was.
    pub fn remove_rule(&self, name: &str) -> ApiResult<Value> {
        let mut g = self.lock();
        match g.rules_map.get(name).copied() {
            Some("doc") => {
                if g.doc_rules.remove(name).is_none() {
                    return Err(bad("Rule does not exist"));
                }
                g.doc_counter_events.remove(name);
                g.doc_log_events.remove(name);
            }
            Some(_) => {
                let Some(rule) = g.search_rules.remove(name) else { return Err(bad("Rule does not exist")) };
                if let Some(names) = g.collection_rules_map.get_mut(&rule.collection)
                    && let Some(i) = names.iter().position(|n| n == name)
                {
                    names.remove(i);
                }
                g.search_counter_events.remove(name);
                g.search_log_events.remove(name);
            }
            None => return Err(bad("Rule not found")),
        }
        if let Some(store) = &self.store
            && store.remove(format!("{RULE_PREFIX}_{name}")).is_err()
        {
            return Err(ApiError::new(500, "Error while removing the config from disk."));
        }
        g.rules_map.remove(name);
        g.rules.remove(name).ok_or_else(|| ApiError::new(500, "Internal rules registry out of sync"))
    }

    /// v31 `remove_all_rules` (tests): the rules and their events, not the stored copies.
    pub fn remove_all_rules(&self) {
        let mut g = self.lock();
        let cache = std::mem::take(&mut g.events_cache);
        let order = std::mem::take(&mut g.events_cache_order);
        *g = Inner { events_cache: cache, events_cache_order: order, ..Inner::default() };
    }

    /// v31 `list_rules`: the document rules, then the search rules, those of `rule_tag` when given.
    pub fn list_rules(&self, rule_tag: &str) -> Value {
        let g = self.lock();
        let mut out = Vec::new();
        out.extend(
            g.doc_rules.iter().filter(|(_, r)| rule_tag.is_empty() || r.rule_tag == rule_tag).map(|(_, r)| r.to_json()),
        );
        out.extend(
            g.search_rules
                .iter()
                .filter(|(_, r)| rule_tag.is_empty() || r.rule_tag == rule_tag)
                .map(|(_, r)| r.to_json()),
        );
        Value::Array(out)
    }

    /// v31 `get_rule`.
    pub fn get_rule(&self, name: &str) -> ApiResult<Value> {
        let g = self.lock();
        match g.rules_map.get(name).copied() {
            Some("doc") => g.doc_rules.get(name).map(DocRule::to_json).ok_or_else(|| bad("Rule does not exist")),
            Some(_) => g.search_rules.get(name).map(SearchRule::to_json).ok_or_else(|| bad("Rule does not exist")),
            None => Err(bad("Rule not found")),
        }
    }

    /// The per-IP limit of external events (v31: `analytics-minute-rate-limit` events a minute).
    fn rate_limited(&self, g: &mut Inner, client_ip: &str) -> bool {
        if !self.rate_limit_enabled.load(Ordering::Relaxed) {
            return false;
        }
        let now = now_us() / 1_000_000;
        let limit = u64::from(self.minute_rate_limit.load(Ordering::Relaxed));
        match g.events_cache.get_mut(client_ip) {
            Some((since, count)) if now.saturating_sub(*since) < EVENTS_RATE_LIMIT_SEC => {
                if *count >= limit {
                    return true;
                }
                *count += 1;
            }
            Some(entry) => *entry = (now, 1),
            None => {
                let capacity = self.events_cache_capacity.load(Ordering::Relaxed) as usize;
                if g.events_cache.len() >= capacity && !g.events_cache_order.is_empty() {
                    let oldest = g.events_cache_order.remove(0);
                    g.events_cache.remove(&oldest);
                }
                g.events_cache.insert(client_ip.to_string(), (now, 1));
                g.events_cache_order.push(client_ip.to_string());
            }
        }
        false
    }

    /// v31 `add_external_event` (`POST /analytics/events`).
    pub fn add_external_event(&self, client_ip: &str, event: &Value) -> ApiResult<()> {
        let mut g = self.lock();
        if self.rate_limited(&mut g, client_ip) {
            return Err(ApiError::new(429, "event rate limit reached."));
        }
        let Some(name) = event.get("name").and_then(Value::as_str) else { return Err(bad("name is required")) };
        let Some(data) = event.get("data").filter(|d| d.is_object()) else { return Err(bad("data is required")) };
        if data.get("user_id").is_some_and(|u| !u.is_string()) {
            return Err(bad("user_id should be a string"));
        }
        match g.rules_map.get(name).copied() {
            Some("doc") => doc_add_event(&mut g, name, data),
            Some(_) => search_add_event(&mut g, name, data, None),
            None => Err(bad("Rule not found")),
        }
    }

    /// v31 `SearchAnalytics::add_internal_event`: a search queued for the user's capturing rules.
    pub fn add_internal_event(&self, ev: &InternalEvent) {
        let mut g = self.lock();
        let Some(names) = g.collection_rules_map.get(&ev.collection).cloned() else { return };
        let ts = now_us();
        for name in names {
            let Some(rule) = g.search_rules.get(name.as_str()).cloned() else { continue };
            if rule.type_ != ev.type_ || !rule.capture_search_requests || ev.q.len() > MAX_QUERY_LENGTH {
                continue;
            }
            let queues = match ev.type_ {
                POPULAR_QUERIES => &mut g.popular_prefix,
                NOHITS_QUERIES => &mut g.nohits_prefix,
                _ => &mut g.log_prefix,
            };
            if !queues.contains_key(ev.user_id.as_str()) {
                queues.insert(ev.user_id.clone(), CxxUnorderedMap::new());
            }
            let user = queues.get_mut(ev.user_id.as_str()).expect("inserted");
            if !user.contains_key(ev.collection.as_str()) {
                user.insert(ev.collection.clone(), Vec::new());
            }
            let queue = user.get_mut(ev.collection.as_str()).expect("inserted");
            if queue.len() < 100 {
                queue.push(SearchEvent {
                    query: if rule.expand_query { ev.expanded_q.clone() } else { ev.q.clone() },
                    event_type: "search".into(),
                    timestamp: ts,
                    user_id: ev.user_id.clone(),
                    filter_str: ev.filter_by.clone(),
                    tag_str: ev.analytics_tag.clone(),
                });
            }
        }
    }

    /// v31 `compact_all_user_queries`: of each user's queued searches, the last of each burst (the next one
    /// more than 4 s later, or none) becomes an event of the capturing rules; the queues are emptied.
    pub fn compact_all_user_queries(&self, now_ts_us: u64) {
        let mut g = self.lock();
        compact_all(&mut g, now_ts_us);
    }

    /// v31 `get_events` (`GET /analytics/events`): the user's last `n` logged events of the rule, in memory
    /// and in the events store, newest first.
    pub fn get_events(&self, user_id: &str, name: &str, n: u32) -> ApiResult<Value> {
        if n > 1000 {
            return Err(bad("N cannot be greater than 1000"));
        }
        let mut in_memory: Vec<Value> = Vec::new();
        {
            let g = self.lock();
            match g.rules_map.get(name).copied() {
                Some("doc") => {
                    if let (Some(events), Some(rule)) = (g.doc_log_events.get(name), g.doc_rules.get(name)) {
                        in_memory.extend(
                            events.iter().filter(|e| e.user_id == user_id).map(|e| e.to_json(&rule.collection)),
                        );
                    }
                }
                Some(_) => {
                    if let (Some(events), Some(rule)) = (g.search_log_events.get(name), g.search_rules.get(name)) {
                        in_memory.extend(
                            events.iter().filter(|e| e.user_id == user_id).map(|e| e.to_json(&rule.collection, name)),
                        );
                    }
                }
                None => return Err(bad("Rule not found")),
            }
        }
        in_memory.reverse();
        in_memory.truncate(n as usize);
        if in_memory.len() >= n as usize {
            return Ok(json!({"events": in_memory}));
        }
        let mut db_values: Vec<Value> = Vec::new();
        if let Some(store) = self.events_store.read().expect("events store").clone() {
            let prefix = format!("{}%{name}", user_id.replace('%', ""));
            let remaining = n as usize - in_memory.len();
            for v in store.last_n_values(&prefix, remaining).unwrap_or_default() {
                if let Ok(j) = serde_json::from_slice::<Value>(&v) {
                    db_values.push(j);
                }
            }
        }
        if db_values.is_empty() {
            return Ok(json!({"events": in_memory}));
        }
        let mut all: Vec<(u64, Value)> =
            in_memory.into_iter().chain(db_values).map(|e| (as_u64_like(&e["timestamp"]), e)).collect();
        all.sort_by_key(|e| std::cmp::Reverse(e.0));
        all.truncate(n as usize);
        let mut seen = HashSet::new();
        let events: Vec<Value> = all
            .into_iter()
            .filter(|(ts, e)| seen.insert(format!("{ts}{}", e["user_id"].as_str().unwrap_or(""))))
            .map(|(_, e)| e)
            .collect();
        Ok(json!({"events": events}))
    }

    /// v31 `get_analytics_events` (core_api.cpp:3905): the parameters checked, then `get_events`.
    pub fn events_request(&self, user_id: Option<&str>, name: Option<&str>, n: Option<&str>) -> ApiResult<Value> {
        let Some(user_id) = user_id.filter(|u| !u.is_empty()) else {
            return Err(bad("Missing required parameter 'user_id'."));
        };
        let Some(name) = name.filter(|n| !n.is_empty()) else { return Err(bad("Missing required parameter 'name'.")) };
        let Some(n) = n.filter(|n| !n.is_empty()) else { return Err(bad("Missing required parameter 'n'.")) };
        if n.contains('-') || n.contains('\0') || !crate::cnum::is_uint32(n) {
            return Err(bad("Parameter 'n' must be a non-negative integer within the uint32 range."));
        }
        self.get_events(user_id, name, crate::cnum::atoll(n) as u32)
    }

    /// v31 `write_to_db` (`POST /analytics/aggregate_events`): each event under
    /// `<user_id without %>%<name>%<timestamp, 8 bytes big-endian>`.
    pub fn write_to_db(&self, payload: &Value) -> bool {
        let Some(store) = self.events_store.read().expect("events store").clone() else {
            eprintln!("Analytics DB not initialized!!");
            return false;
        };
        for ev in payload.as_array().map_or_default(Vec::as_slice) {
            let (Some(user), Some(name)) =
                (ev.get("user_id").and_then(Value::as_str), ev.get("name").and_then(Value::as_str))
            else {
                return false;
            };
            let mut key = format!("{}%{name}%", user.replace('%', "")).into_bytes();
            key.extend_from_slice(&as_u64_like(&ev["timestamp"]).to_be_bytes());
            if store.insert(key, ts_json::to_string(ev)).is_err() {
                eprintln!("Error while dumping events to analytics db.");
                return false;
            }
        }
        true
    }

    /// v31 `get_status` (`GET /analytics/status`).
    pub fn status(&self) -> Value {
        let g = self.lock();
        let queued =
            |q: &PrefixQueues| -> usize { q.iter().map(|(_, u)| u.iter().map(|(_, v)| v.len()).sum::<usize>()).sum() };
        json!({
            "popular_prefix_queries": queued(&g.popular_prefix),
            "nohits_prefix_queries": queued(&g.nohits_prefix),
            "log_prefix_queries": queued(&g.log_prefix),
            "query_log_events": g.search_log_events.iter().map(|(_, v)| v.len()).sum::<usize>(),
            "query_counter_events": g.search_counter_events.iter().map(|(_, c)| c.query_counts.len()).sum::<usize>(),
            "doc_log_events": g.doc_log_events.iter().map(|(_, v)| v.len()).sum::<usize>(),
            "doc_counter_events": g.doc_counter_events.iter().map(|(_, c)| c.docid_counts.len()).sum::<usize>(),
        })
    }

    /// The queued searches per kind: (popular, nohits, log) entries and users (v31's `get_*_prefix_queries_*`).
    pub fn prefix_queue_sizes(&self) -> [(usize, usize); 3] {
        let g = self.lock();
        let size = |q: &PrefixQueues| -> (usize, usize) {
            (q.iter().map(|(_, u)| u.iter().map(|(_, v)| v.len()).sum::<usize>()).sum(), q.len())
        };
        [size(&g.popular_prefix), size(&g.nohits_prefix), size(&g.log_prefix)]
    }

    /// The query counters by rule (v31 `get_search_counter_events`).
    pub fn search_counter_events(&self) -> Vec<(String, SearchCounter)> {
        self.lock().search_counter_events.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// The logged search events by rule (v31 `get_search_log_events`).
    pub fn search_log_events(&self) -> Vec<(String, Vec<SearchEvent>)> {
        self.lock().search_log_events.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// The logged document events by rule (v31 `get_doc_log_events`).
    pub fn doc_log_events(&self) -> Vec<(String, Vec<DocEvent>)> {
        self.lock().doc_log_events.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// The document counters by rule (v31 `get_doc_counter_events`).
    pub fn doc_counter_events(&self) -> Vec<(String, DocCounter)> {
        self.lock().doc_counter_events.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// What a flush writes, taken out of memory: the searches compacted, the logged events by rule (then
    /// cleared), the counters as import lines (then cleared).
    pub fn take_flush_work(&self) -> FlushWork {
        let mut g = self.lock();
        compact_all(&mut g, now_us());
        let mut work = FlushWork { num_rules: g.rules_map.len(), ..FlushWork::default() };
        let doc_names: Vec<String> = g.doc_log_events.iter().map(|(k, _)| k.clone()).collect();
        for name in doc_names {
            let collection = g.doc_rules.get(name.as_str()).map_or_default(|r| r.collection.clone());
            let events = g.doc_log_events.get_mut(name.as_str()).expect("listed");
            if !events.is_empty() {
                work.log_payloads.push(Value::Array(events.iter().map(|e| e.to_json(&collection)).collect()));
                events.clear();
            }
        }
        let search_names: Vec<String> = g.search_log_events.iter().map(|(k, _)| k.clone()).collect();
        for name in search_names {
            let collection = g.search_rules.get(name.as_str()).map_or_default(|r| r.collection.clone());
            let events = g.search_log_events.get_mut(name.as_str()).expect("listed");
            if !events.is_empty() {
                work.log_payloads.push(Value::Array(events.iter().map(|e| e.to_json(&collection, &name)).collect()));
                events.clear();
            }
        }
        let doc_counters: Vec<String> = g.doc_counter_events.iter().map(|(k, _)| k.clone()).collect();
        for name in doc_counters {
            let c = g.doc_counter_events.get_mut(name.as_str()).expect("listed");
            let lines = c.serialize_as_docs();
            if !lines.is_empty() {
                work.doc_counters.push((c.destination_collection.clone(), lines));
                c.docid_counts.clear();
            }
        }
        let search_counters: Vec<String> = g.search_counter_events.iter().map(|(k, _)| k.clone()).collect();
        for name in search_counters {
            let c = g.search_counter_events.get_mut(name.as_str()).expect("listed");
            let lines = c.serialize_as_docs();
            if !lines.is_empty() {
                work.search_counters.push((c.destination_collection.clone(), lines, c.limit));
                c.clear();
            }
        }
        work
    }

    /// The rules held.
    pub fn num_rules(&self) -> usize {
        self.lock().rules_map.len()
    }

    /// v31 `trigger_flush` (`POST /analytics/flush`).
    pub fn trigger_flush(&self) {
        *self.flush_requested.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        self.flush_cv.notify_all();
    }

    /// Waits up to `timeout` for a flush request; whether one came (and clears it).
    pub fn wait_for_flush(&self, timeout: std::time::Duration) -> bool {
        let g = self.flush_requested.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (mut g, _) = self
            .flush_cv
            .wait_timeout_while(g, timeout, |requested| !*requested)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::take(&mut *g)
    }

    /// The rules in the store (v31 `CollectionManager::load`: `$NAR_`, then the old `$AR_` ones migrated).
    pub fn load_rules(&self) {
        let Some(store) = self.store.clone() else { return };
        for kv in store.scan_prefix(RULE_PREFIX) {
            let Ok((_, v)) = kv else { continue };
            if let Ok(mut rule) = serde_json::from_slice::<Value>(&v)
                && let Err(e) = self.create_rule(&mut rule, false, false, None)
            {
                eprintln!("Error while loading analytics rule: {}", e.message);
            }
        }
        for kv in store.scan_prefix(OLD_RULE_PREFIX) {
            let Ok((_, v)) = kv else { continue };
            if let Ok(rule) = serde_json::from_slice::<Value>(&v)
                && let Err(e) = self.create_old_rule(&rule, None)
                && e.code != 409
            {
                eprintln!("Error while creating old analytics config. {}", e.message);
            }
        }
    }
}

/// nlohmann `empty()`: null, or an empty array or object (a scalar is not empty).
fn json_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

/// v31 `DocAnalytics::check_rule_type`.
fn doc_rule_type_ok(event_type: &str, type_: &str) -> bool {
    matches!(event_type, "click" | "conversion" | "visit" | "custom") && (type_ == COUNTER || type_ == LOG)
}

/// v31 `SearchAnalytics::check_rule_type`.
fn search_rule_type_ok(event_type: &str, type_: &str) -> bool {
    event_type == "search" && matches!(type_, LOG | NOHITS_QUERIES | POPULAR_QUERIES)
}

/// v31 `DocAnalytics::create_rule`.
fn doc_create_rule(
    g: &mut Inner,
    payload: &mut Value,
    update: bool,
    collection_exists: Option<&dyn Fn(&str) -> bool>,
) -> ApiResult<Value> {
    let name = str_of(payload, "name");
    if update {
        let Some(existing) = g.doc_rules.get(name.as_str()) else { return Err(bad("Rule does not exist")) };
        let mut rule = existing.to_json();
        if let Some(t) = payload.get("rule_tag") {
            rule["rule_tag"] = t.clone();
        }
        if let Some(p) = payload.get("params") {
            for k in ["counter_field", "destination_collection", "weight"] {
                if let Some(v) = p.get(k) {
                    rule["params"][k] = v.clone();
                }
            }
        }
        *payload = rule;
    }
    let type_ = str_of(payload, "type");
    let collection = str_of(payload, "collection");
    let event_type = str_of(payload, "event_type");
    let rule_tag = str_of(payload, "rule_tag");
    if type_ == COUNTER {
        let params = payload.get("params").cloned().unwrap_or(Value::Null);
        let Some(counter_field) = params.get("counter_field").and_then(Value::as_str).filter(|c| !c.is_empty()) else {
            return Err(bad("Counter field is required when creating a counter type rule"));
        };
        if params.get("destination_collection").is_some_and(|d| d.as_str().is_none_or(str::is_empty)) {
            return Err(bad("Destination collection should be a string"));
        }
        let weight = match params.get("weight") {
            Some(w) if w.is_u64() && w.as_u64().is_some_and(|n| n as u32 != 0) => w.as_u64().unwrap_or(0) as u32,
            _ => return Err(bad("Weight should be a number greater than 0")),
        };
        let destination = params
            .get("destination_collection")
            .and_then(Value::as_str)
            .map_or_else(|| collection.clone(), str::to_string);
        if let Some(exists) = collection_exists
            && params.get("destination_collection").is_some()
            && !exists(&destination)
        {
            return Err(bad("Destination collection does not exist"));
        }
        let mut counter = DocCounter {
            counter_field: counter_field.to_string(),
            weight: u64::from(weight),
            destination_collection: destination.clone(),
            ..DocCounter::default()
        };
        if update && let Some(old) = g.doc_counter_events.remove(name.as_str()) {
            counter.docid_counts = old.docid_counts;
        }
        if update {
            g.doc_rules.remove(name.as_str());
        }
        g.doc_counter_events.insert(name.clone(), counter);
        g.doc_rules.insert(
            name.clone(),
            DocRule {
                name: name.clone(),
                type_,
                collection,
                event_type,
                counter_field: counter_field.to_string(),
                rule_tag,
                weight,
                destination_collection: destination,
            },
        );
    } else if type_ == LOG {
        if !update {
            g.doc_log_events.insert(name.clone(), Vec::new());
        } else {
            g.doc_rules.remove(name.as_str());
        }
        g.doc_rules.insert(
            name.clone(),
            DocRule {
                name: name.clone(),
                type_,
                collection,
                event_type,
                counter_field: String::new(),
                rule_tag,
                weight: 0,
                destination_collection: String::new(),
            },
        );
    }
    Ok(payload.clone())
}

/// v31 `SearchAnalytics::create_rule`.
fn search_create_rule(
    g: &mut Inner,
    payload: &mut Value,
    update: bool,
    collection_exists: Option<&dyn Fn(&str) -> bool>,
) -> ApiResult<Value> {
    let name = str_of(payload, "name");
    if update {
        let Some(existing) = g.search_rules.get(name.as_str()) else { return Err(bad("Rule does not exist")) };
        let mut rule = existing.to_json();
        if let Some(t) = payload.get("rule_tag") {
            rule["rule_tag"] = t.clone();
        }
        if let Some(p) = payload.get("params") {
            for k in ["limit", "destination_collection", "expand_query", "capture_search_requests", "meta_fields"] {
                if let Some(v) = p.get(k) {
                    rule["params"][k] = v.clone();
                }
            }
        }
        *payload = rule;
    }
    let params = payload.get("params").cloned().unwrap_or(Value::Null);
    if params.get("expand_query").is_some_and(|v| !v.is_boolean()) {
        return Err(bad("Expand query should be a boolean"));
    }
    if params.get("capture_search_requests").is_some_and(|v| !v.is_boolean()) {
        return Err(bad("Capture search requests should be a boolean"));
    }
    if params.get("meta_fields").is_some_and(|v| !v.is_array()) {
        return Err(bad("Meta fields should be an array of strings"));
    }
    let mut meta_fields = BTreeSet::new();
    for m in params.get("meta_fields").and_then(Value::as_array).map_or_default(Vec::as_slice) {
        match m.as_str().filter(|s| !s.is_empty()) {
            Some(s) if s == "filter_by" || s == "analytics_tag" => {
                meta_fields.insert(s.to_string());
            }
            Some(_) => return Err(bad("Meta field should be either filter_by or analytics_tag")),
            None => return Err(bad("Meta field should a non-empty string")),
        }
    }
    let type_ = str_of(payload, "type");
    let collection = str_of(payload, "collection");
    let event_type = str_of(payload, "event_type");
    let rule_tag = str_of(payload, "rule_tag");
    let expand_query = params.get("expand_query").and_then(Value::as_bool).unwrap_or(false);
    let capture = params.get("capture_search_requests").and_then(Value::as_bool).unwrap_or(true);
    if type_ == NOHITS_QUERIES || type_ == POPULAR_QUERIES {
        let Some(destination) = params.get("destination_collection").and_then(Value::as_str).filter(|d| !d.is_empty())
        else {
            return Err(bad(
                "Destination collection is required when creating a no hit queries or popular queries type rule",
            ));
        };
        if let Some(exists) = collection_exists
            && !exists(destination)
        {
            return Err(bad("Destination collection does not exist"));
        }
        let limit = match params.get("limit") {
            Some(l) if l.is_u64() && l.as_u64().is_some_and(|n| n as u32 != 0) => l.as_u64().unwrap_or(0) as u32,
            _ => return Err(bad("Limit should be a number greater than 0")),
        };
        let mut counter = SearchCounter {
            destination_collection: destination.to_string(),
            meta_fields: meta_fields.clone(),
            limit,
            ..SearchCounter::default()
        };
        if update && let Some(old) = g.search_counter_events.remove(name.as_str()) {
            counter.query_counts = old.query_counts;
        }
        g.search_counter_events.insert(name.clone(), counter);
        g.search_rules.insert(
            name.clone(),
            SearchRule {
                name: name.clone(),
                type_,
                collection: collection.clone(),
                event_type,
                rule_tag,
                limit,
                destination_collection: destination.to_string(),
                expand_query,
                capture_search_requests: capture,
                meta_fields,
            },
        );
    } else if type_ == LOG {
        if !update {
            g.search_log_events.insert(name.clone(), Vec::new());
        } else {
            g.search_rules.remove(name.as_str());
        }
        g.search_rules.insert(
            name.clone(),
            SearchRule {
                name: name.clone(),
                type_,
                collection: collection.clone(),
                event_type,
                rule_tag,
                limit: 0,
                destination_collection: String::new(),
                expand_query,
                capture_search_requests: capture,
                meta_fields,
            },
        );
    } else {
        return Ok(payload.clone());
    }
    if !update {
        g.collection_rules_map.entry(collection).or_default().push(name);
    }
    Ok(payload.clone())
}

/// v31 `DocAnalytics::add_event`.
fn doc_add_event(g: &mut Inner, name: &str, data: &Value) -> ApiResult<()> {
    let ts = now_us();
    let (has_ids, has_id) = (data.get("doc_ids").is_some(), data.get("doc_id").is_some());
    if has_ids && has_id {
        return Err(bad("doc_ids and doc_id cannot both be present"));
    }
    if !has_ids && !has_id {
        return Err(bad("doc_ids or doc_id is required"));
    }
    if let Some(ids) = data.get("doc_ids") {
        let Some(ids) = ids.as_array() else { return Err(bad("doc_ids should be an array")) };
        if ids.iter().any(|i| !i.is_string()) {
            return Err(bad("doc_ids should contain only strings"));
        }
    }
    if data.get("doc_id").is_some_and(|i| !i.is_string()) {
        return Err(bad("doc_id should be a string"));
    }
    let Some(rule) = g.doc_rules.get(name).cloned() else { return Err(bad("Rule does not exist")) };
    let doc_ids: Vec<String> = data
        .get("doc_ids")
        .and_then(Value::as_array)
        .map_or_default(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
    let doc_id = str_of(data, "doc_id");
    if rule.type_ == COUNTER {
        let Some(counter) = g.doc_counter_events.get_mut(name) else { return Err(bad("Rule does not exist")) };
        let w = counter.weight;
        if has_ids {
            for id in doc_ids {
                *counter.docid_counts.entry(id).or_insert(0) += w;
            }
        } else {
            *counter.docid_counts.entry(doc_id).or_insert(0) += w;
        }
    } else if rule.type_ == LOG {
        if data.get("user_id").is_none() {
            return Err(bad("user_id is required"));
        }
        if data.get("query").is_some_and(|q| !q.is_string()) {
            return Err(bad("query should be a string"));
        }
        if !g.doc_log_events.contains_key(name) {
            return Err(bad("Rule does not exist"));
        }
        let mut fields = Vec::new();
        if rule.event_type == "custom" {
            for (k, v) in data.as_object().expect("checked object") {
                if matches!(k.as_str(), "doc_ids" | "timestamp" | "name" | "collection" | "event_type") {
                    continue;
                }
                let Some(s) = v.as_str() else {
                    return Err(bad(format!("Custom event field '{k}' should be a string")));
                };
                fields.push((k.clone(), s.to_string()));
            }
        }
        let ev = DocEvent {
            query: str_of(data, "query"),
            event_type: rule.event_type,
            timestamp: ts,
            user_id: str_of(data, "user_id"),
            doc_id: if has_ids { String::new() } else { doc_id },
            doc_ids: if has_ids { doc_ids } else { Vec::new() },
            name: name.to_string(),
            data: fields,
        };
        g.doc_log_events.get_mut(name).expect("checked").push(ev);
    }
    Ok(())
}

/// v31 `SearchAnalytics::add_event`. `ts_override` is unused by external events (they carry `timestamp` in
/// `data`, or get the time of arrival).
fn search_add_event(g: &mut Inner, name: &str, data: &Value, ts_override: Option<u64>) -> ApiResult<()> {
    let now = ts_override.unwrap_or_else(now_us);
    if !data.get("q").is_some_and(Value::is_string) {
        return Err(bad("'q' should be a string and is required"));
    }
    if data.get("filter_by").is_some_and(|v| !v.is_string()) {
        return Err(bad("'filter_by' should be a string"));
    }
    if data.get("analytics_tag").is_some_and(|v| !v.is_string()) {
        return Err(bad("'analytics_tag' should be a string"));
    }
    if let Some(t) = data.get("timestamp") {
        if !t.is_number() {
            return Err(bad("'timestamp' should be a number"));
        }
        let invalid = match (t.as_u64(), t.as_i64(), t.as_f64()) {
            (Some(_), _, _) => false,
            (None, Some(i), _) => i < 0,
            (None, None, Some(f)) => !f.is_finite() || f < 0.0 || f >= 18_446_744_073_709_551_616.0,
            _ => true,
        };
        if invalid {
            return Err(bad("'timestamp' must be non-negative and less than 2^64"));
        }
    }
    if data.get("user_id").is_none() {
        return Err(bad("user_id is required"));
    }
    let Some(rule) = g.search_rules.get(name).cloned() else { return Err(bad("Rule does not exist")) };
    let timestamp = data.get("timestamp").map_or(now, as_u64_like);
    if rule.type_ == POPULAR_QUERIES || rule.type_ == NOHITS_QUERIES {
        let Some(counter) = g.search_counter_events.get_mut(name) else { return Err(bad("Rule does not exist")) };
        let ev = SearchEvent {
            query: str_of(data, "q"),
            event_type: rule.event_type,
            timestamp,
            user_id: str_of(data, "user_id"),
            filter_str: str_of(data, "filter_by"),
            tag_str: str_of(data, "analytics_tag"),
        };
        let key = ev.key();
        if let Some(entry) = counter.query_counts.get_mut(&key) {
            entry.1 += 1;
        } else if counter.query_counts.len() < counter.limit as usize * 2 {
            // Past twice the limit new queries are dropped (v31: against abuse).
            counter.query_counts.insert(key, (ev, 1));
        }
    } else if rule.type_ == LOG {
        let Some(events) = g.search_log_events.get_mut(name) else { return Err(bad("Rule does not exist")) };
        events.push(SearchEvent {
            query: str_of(data, "q"),
            event_type: rule.event_type.clone(),
            timestamp,
            user_id: str_of(data, "user_id"),
            filter_str: if rule.meta_fields.contains("filter_by") { str_of(data, "filter_by") } else { String::new() },
            tag_str: if rule.meta_fields.contains("analytics_tag") {
                str_of(data, "analytics_tag")
            } else {
                String::new()
            },
        });
    }
    Ok(())
}

/// v31 `compact_single_user_queries` over every user of each kind, then the queues emptied.
fn compact_all(g: &mut Inner, now_ts_us: u64) {
    for (kind, which) in [(POPULAR_QUERIES, 0), (NOHITS_QUERIES, 1), (LOG, 2)] {
        let queues = std::mem::take(match which {
            0 => &mut g.popular_prefix,
            1 => &mut g.nohits_prefix,
            _ => &mut g.log_prefix,
        });
        for (user_id, collections) in queues.into_ordered() {
            for (collection, prefix_queries) in collections.into_ordered() {
                let Some(rules) = g.collection_rules_map.get(&collection).cloned() else { continue };
                for (i, q) in prefix_queries.iter().enumerate() {
                    let last = i + 1 == prefix_queries.len();
                    let diff = if last {
                        now_ts_us.saturating_sub(q.timestamp)
                    } else {
                        prefix_queries[i + 1].timestamp.saturating_sub(q.timestamp)
                    };
                    if !(diff > QUERY_FINALIZATION_INTERVAL_MICROS || last) {
                        continue;
                    }
                    for rule in &rules {
                        let Some(cfg) = g.search_rules.get(rule.as_str()) else { continue };
                        if cfg.type_ != kind || !cfg.capture_search_requests {
                            continue;
                        }
                        let data = json!({"q": q.query, "user_id": user_id, "filter_by": q.filter_str, "analytics_tag": q.tag_str});
                        let _ = search_add_event(g, rule, &data, None);
                    }
                }
            }
        }
    }
}

/// v31 `Tokenizer::normalize_ascii_no_spaces`: trimmed, ASCII lowercased (the query an event records).
pub fn normalize_query(q: &str) -> String {
    q.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']).to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Past `analytics-minute-rate-limit` events in a minute an IP gets 429 (v31: 500); another IP is not held.
    #[test]
    fn event_limit_answers_429_per_ip() {
        let am = Analytics::new(None);
        am.init(None, 2);
        let rule = |name: &str| json!({"name": name, "type": "log", "collection": "c", "event_type": "click"});
        am.create_rule(&mut rule("clicks"), false, false, None).expect("rule");
        let ev = json!({"name": "clicks", "data": {"doc_id": "1", "user_id": "u"}});
        assert!(am.add_external_event("10.0.0.1", &ev).is_ok());
        assert!(am.add_external_event("10.0.0.1", &ev).is_ok());
        let err = am.add_external_event("10.0.0.1", &ev).expect_err("third event in the minute");
        assert_eq!((err.code, err.message.as_str()), (429, "event rate limit reached."));
        assert!(am.add_external_event("10.0.0.2", &ev).is_ok());
        am.set_rate_limit_enabled(false);
        assert!(am.add_external_event("10.0.0.1", &ev).is_ok());
    }

    /// A count's key hashes like v31's `search_event_t::Hash` (`std::hash<std::string>` of query+filter+tag, so
    /// keys whose parts join to the same text share a hash but stay apart), and the flush's lines follow the map's
    /// libstdc++ order, not the order the queries came in.
    #[test]
    fn query_counts_hash_and_flush_order_follow_v31() {
        use crate::cxx_unordered::{CxxHash, std_hash};
        let key = |q: &str, f: &str, t: &str| SearchKey { query: q.into(), filter: f.into(), tag: t.into() };
        assert_eq!(key("ab", "c", "").cxx_hash(), std_hash("abc"));
        assert_eq!(key("a", "", "bc").cxx_hash(), std_hash("abc"));
        let mut counter = SearchCounter { limit: 10, ..SearchCounter::default() };
        for (q, t) in [("socks", "web"), ("shoes", "app"), ("rain jacket", ""), ("wool", ""), ("ab", ""), ("a", "b")] {
            let ev = SearchEvent {
                query: q.into(),
                event_type: "search".into(),
                timestamp: 0,
                user_id: "u".into(),
                filter_str: String::new(),
                tag_str: t.into(),
            };
            counter.query_counts.insert(ev.key(), (ev, 1));
        }
        assert_eq!(counter.query_counts.len(), 6);
        let walked: Vec<String> = counter.query_counts.iter().map(|(k, _)| k.query.clone()).collect();
        let flushed: Vec<String> = counter
            .serialize_as_docs()
            .iter()
            .map(|l| serde_json::from_str::<Value>(l).expect("line")["q"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(walked, flushed);
        assert_ne!(walked, ["socks", "shoes", "rain jacket", "wool", "ab", "a"]);
    }
}
