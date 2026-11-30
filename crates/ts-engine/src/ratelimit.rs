//! v31 `RateLimitManager` (src/ratelimit_manager.cpp, include/ratelimit_manager.h) and the `/limits` routes'
//! answers: rules that allow, block or throttle requests by API key and client IP, the requests counted per
//! minute and hour, the entities over a limit ("exceeds"), and temporary bans ("throttles") after repeated
//! exceeds.
//!
//! Lists come out in the order of v31's `std::unordered_map`s ([`CxxHashMap`]). Where v31 is wrong the Rust
//! manager does it right:
//! - a stored rule keeps its limits and `apply_limit_per_entity` (v31 stores `to_json()`, whose
//!   `max_requests.minute_threshold` its loader does not read: after a restart a throttle rule limits nothing);
//! - ban ids stay unique across restarts (v31 never writes `$RLBN`: a new ban reuses id 0 and overwrites the
//!   stored one);
//! - `PUT /limits/:id` edits the rule (v31 takes the manager's shared lock while holding it exclusively, which
//!   throws `EDEADLK`), and the old rule's entities stop pointing at it (v31's `std::remove_if` is never
//!   followed by `erase`);
//! - the previous window counts in proportion to the time left of the current one, as v31's formula intends
//!   (its integer division makes the weight 0 after the first second);
//! - each list element is checked, an empty entity list is refused, `priority` must be an unsigned integer (v31
//!   reads only element 0, an empty array out of bounds, and throws on a non-integer priority);
//! - an expired ban whose counter is gone (a restart) is just removed (v31's `LRU::lookup` throws).

use crate::cxx_unordered::{CxxHashMap, CxxUnorderedMap};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use ts_schema::{ApiError, ApiResult};
use ts_store::{Store, keys};

const RULES_NEXT_ID: &str = "$RLN";
const RULES_PREFIX: &str = "$RLRP";
const BANS_NEXT_ID: &str = "$RLBN";
const BANS_PREFIX: &str = "$RLBP";
/// v31 `rate_limit_request_counts.capacity(10000)`.
const COUNTERS_CAPACITY: usize = 10_000;
const WILDCARD: &str = ".*";

/// v31 `RateLimitedEntityType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntityType {
    Ip,
    ApiKey,
}

impl EntityType {
    fn name(self) -> &'static str {
        match self {
            EntityType::Ip => "ip",
            EntityType::ApiKey => "api_key",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "ip" => Some(EntityType::Ip),
            "api_key" => Some(EntityType::ApiKey),
            _ => None,
        }
    }
}

/// v31 `rate_limit_entity_t`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Entity {
    pub kind: EntityType,
    pub id: String,
}

impl Entity {
    pub fn ip(id: impl Into<String>) -> Self {
        Entity { kind: EntityType::Ip, id: id.into() }
    }

    pub fn api_key(id: impl Into<String>) -> Self {
        Entity { kind: EntityType::ApiKey, id: id.into() }
    }
}

/// v31 `RateLimitAction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Allow,
    Block,
    Throttle,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::Allow => "allow",
            Action::Block => "block",
            Action::Throttle => "throttle",
        }
    }
}

/// v31 `rate_limit_rule_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub id: u32,
    pub action: Action,
    pub entities: Vec<Entity>,
    pub minute_threshold: i64,
    pub hour_threshold: i64,
    pub auto_ban_1m_threshold: i64,
    pub auto_ban_1m_duration_hours: i64,
    pub apply_limit_per_entity: bool,
    pub priority: u32,
}

impl Rule {
    /// v31 `rate_limit_rule_t::to_json`.
    pub fn to_json(&self) -> Value {
        let mut rule = Map::new();
        rule.insert("id".into(), json!(self.id));
        rule.insert("action".into(), json!(self.action.name()));
        rule.insert("priority".into(), json!(self.priority));
        let mut max = Map::new();
        if self.minute_threshold >= 0 {
            max.insert("minute_threshold".into(), json!(self.minute_threshold));
        }
        if self.hour_threshold >= 0 {
            max.insert("hour_threshold".into(), json!(self.hour_threshold));
        }
        if !max.is_empty() {
            rule.insert("max_requests".into(), Value::Object(max));
        }
        if self.auto_ban_1m_threshold >= 0 {
            rule.insert("auto_ban_1m_threshold".into(), json!(self.auto_ban_1m_threshold));
        }
        if self.auto_ban_1m_duration_hours >= 0 {
            rule.insert("auto_ban_1m_duration_hours".into(), json!(self.auto_ban_1m_duration_hours));
        }
        let of = |k: EntityType| -> Vec<&str> {
            self.entities.iter().filter(|e| e.kind == k).map(|e| e.id.as_str()).collect()
        };
        let (api_keys, ips) = (of(EntityType::ApiKey), of(EntityType::Ip));
        if !api_keys.is_empty() {
            rule.insert("api_keys".into(), json!(api_keys));
        }
        if !ips.is_empty() {
            rule.insert("ip_addresses".into(), json!(ips));
        }
        Value::Object(rule)
    }

    /// What is stored: the listing plus what it leaves out, so that the rule loads back whole.
    fn stored_json(&self) -> Value {
        let mut v = self.to_json();
        if self.apply_limit_per_entity {
            v["apply_limit_per_entity"] = json!(true);
        }
        v
    }

    /// A stored rule: Rust's own, or v31's `to_json()` (its `apply_limit_per_entity` was never stored).
    fn from_stored(v: &Value) -> Option<Rule> {
        let mut rule = parse_rule(v).ok()?;
        rule.id = u32::try_from(v.get("id")?.as_u64()?).ok()?;
        if let Some(n) = v.pointer("/max_requests/minute_threshold").and_then(Value::as_i64) {
            rule.minute_threshold = n;
        }
        if let Some(n) = v.pointer("/max_requests/hour_threshold").and_then(Value::as_i64) {
            rule.hour_threshold = n;
        }
        Some(rule)
    }
}

/// v31 `request_counter_t`.
#[derive(Debug, Clone, Default)]
struct Counter {
    current_minute: i64,
    current_hour: i64,
    previous_minute: i64,
    previous_hour: i64,
    threshold_exceed_count_minute: i64,
    last_reset_minute: i64,
    last_reset_hour: i64,
}

impl Counter {
    /// v31 `request_counter_t::reset`: the reset times are the clock's, without the test base time.
    fn reset(&mut self) {
        let now = wall_clock();
        *self = Counter { last_reset_minute: now, last_reset_hour: now, ..Counter::default() };
    }
}

/// v31 `rate_limit_status_t`: a temporary ban.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub id: u32,
    pub throttling_from: i64,
    pub throttling_to: i64,
    pub entity: Entity,
    pub and_entity: Option<Entity>,
}

impl Status {
    /// v31 `rate_limit_status_t::to_json`.
    pub fn to_json(&self) -> Value {
        let mut s = json!({
            "id": self.id,
            "throttling_from": self.throttling_from,
            "throttling_to": self.throttling_to,
            "value": self.entity.id,
            "entity_type": self.entity.kind.name(),
        });
        if let Some(a) = &self.and_entity {
            s["and_entity"] = json!({"value": a.id, "entity_type": a.kind.name()});
        }
        s
    }

    /// v31 `rate_limit_status_t::parse_json`.
    fn parse_json(v: &Value) -> Option<Status> {
        let entity = |o: &Value| -> Option<Entity> {
            Some(Entity {
                kind: EntityType::parse(o.get("entity_type")?.as_str()?)?,
                id: o.get("value")?.as_str()?.to_string(),
            })
        };
        Some(Status {
            id: u32::try_from(v.get("id")?.as_u64()?).ok()?,
            throttling_from: v.get("throttling_from")?.as_i64()?,
            throttling_to: v.get("throttling_to")?.as_i64()?,
            entity: entity(v)?,
            and_entity: match v.get("and_entity") {
                Some(a) => Some(entity(a)?),
                None => None,
            },
        })
    }

    /// The throttle key of the ban: `<entity>_<and entity or .*>`.
    fn key(&self) -> String {
        format!("{}_{}", self.entity.id, self.and_entity.as_ref().map_or(WILDCARD, |a| a.id.as_str()))
    }
}

/// v31 `rate_limit_exceed_t`.
#[derive(Debug, Clone)]
struct Exceed {
    rule_id: u32,
    entities: String,
    request_count: u64,
}

impl Exceed {
    /// v31 `rate_limit_exceed_t::to_json`: the counter key split at its first `_`.
    fn to_json(&self) -> Value {
        let (api_key, ip) = match self.entities.find('_') {
            Some(i) => (&self.entities[..i], &self.entities[i + 1..]),
            None => (self.entities.as_str(), self.entities.as_str()),
        };
        json!({"id": self.rule_id, "api_key": api_key, "ip": ip, "request_count": self.request_count})
    }
}

/// v31's `LRU::Cache<std::string, request_counter_t>`: the least recently used counter goes when full.
#[derive(Default)]
struct Counters {
    map: HashMap<String, (Counter, u64)>,
    by_use: BTreeMap<u64, String>,
    tick: u64,
}

impl Counters {
    fn touch(&mut self, key: &str) {
        self.tick += 1;
        let tick = self.tick;
        if let Some((_, t)) = self.map.get_mut(key) {
            self.by_use.remove(t);
            *t = tick;
            self.by_use.insert(tick, key.to_string());
        }
    }

    fn get_or_insert(&mut self, key: &str) -> &mut Counter {
        if !self.map.contains_key(key) {
            if self.map.len() >= COUNTERS_CAPACITY
                && let Some((_, old)) = self.by_use.pop_first()
            {
                self.map.remove(&old);
            }
            self.map.insert(key.to_string(), (Counter::default(), 0));
        }
        self.touch(key);
        &mut self.map.get_mut(key).expect("just inserted").0
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut Counter> {
        if !self.map.contains_key(key) {
            return None;
        }
        self.touch(key);
        self.map.get_mut(key).map(|(c, _)| c)
    }

    fn remove(&mut self, key: &str) {
        if let Some((_, t)) = self.map.remove(key) {
            self.by_use.remove(&t);
        }
    }
}

#[derive(Default)]
struct Inner {
    rules: CxxHashMap<u64, Rule>,
    /// The rules of each entity, in the order they were added (v31 `rate_limit_entities`).
    by_entity: HashMap<Entity, Vec<u32>>,
    counters: Counters,
    throttled: CxxUnorderedMap<Status>,
    exceeds: CxxUnorderedMap<Exceed>,
    last_rule_id: u32,
    last_ban_id: u32,
    last_throttle_id: u32,
    base_timestamp: i64,
}

/// v31 `RateLimitManager`.
pub struct RateLimitManager {
    store: Arc<Store>,
    inner: Mutex<Inner>,
    /// The rules held: with none, a request is not limited and the lock is not taken.
    rule_count: AtomicUsize,
}

fn wall_clock() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn bad(msg: &str) -> ApiError {
    ApiError::bad_request(msg)
}

/// Whether `v` is an array of strings (every element).
fn string_array(v: &Value) -> Option<Vec<String>> {
    v.as_array()?.iter().map(|x| x.as_str().map(str::to_string)).collect()
}

/// v31 `RateLimitManager::is_valid_rule`.
fn is_valid_rule(v: &Value) -> ApiResult<()> {
    let has = |k: &str| v.get(k).is_some();
    if !has("action") {
        return Err(bad("Parameter `action` is required."));
    }
    if v.get("apply_limit_per_entity").is_some_and(|x| !x.is_boolean()) {
        return Err(bad("Parameter `apply_limit_per_entity` must be a boolean."));
    }
    if !has("ip_addresses") && !has("api_keys") {
        return Err(bad("Parameter `ip_addresses` or `api_keys` is required."));
    }
    let ips = v.get("ip_addresses").map(string_array);
    if matches!(ips, Some(None)) {
        return Err(bad("Parameter `ip_addresses` must be an array of strings."));
    }
    let keys = v.get("api_keys").map(string_array);
    if matches!(keys, Some(None)) {
        return Err(bad("Parameter `api_keys` must be an array of strings."));
    }
    let (n_ips, n_keys) = (ips.flatten().map_or(0, |a| a.len()), keys.flatten().map_or(0, |a| a.len()));
    if n_ips == 0 && n_keys == 0 {
        return Err(bad("Parameter `ip_addresses` or `api_keys` must have at least one value."));
    }
    if n_ips > 1 && n_keys > 1 {
        return Err(bad("Many to many rule is not supported."));
    }
    let Some(action) = v["action"].as_str() else {
        return Err(bad("Parameter `action` must be a string."));
    };
    match action {
        "allow" | "block" => {}
        "throttle" => {
            if !has("max_requests_1m") && !has("max_requests_1h") {
                return Err(bad("At least  one of `max_requests_1m` or `max_requests_1h` is required."));
            }
            let int = |k: &str| v.get(k).is_none_or(|x| x.is_i64() || x.is_u64());
            if !int("max_requests_1m") {
                return Err(bad("Parameter `max_requests_1m` must be an integer."));
            }
            if !int("max_requests_1h") {
                return Err(bad("Parameter `max_requests_1h` must be an integer."));
            }
            let (t, d) = (v.get("auto_ban_1m_threshold"), v.get("auto_ban_1m_duration_hours"));
            if t.is_some() != d.is_some() {
                return Err(bad(
                    "Both `auto_ban_1m_threshold` and `auto_ban_1m_duration_hours` are required ifeither is specified.",
                ));
            }
            if let (Some(t), Some(d)) = (t, d) {
                let (Some(t), Some(d)) = (t.as_i64(), d.as_i64()) else {
                    return Err(bad(
                        "Parameters `auto_ban_1m_threshold` and `auto_ban_1m_duration_hours` must be integers.",
                    ));
                };
                if t < 0 || d < 0 {
                    return Err(bad(
                        "Both `auto_ban_1m_threshold` and `auto_ban_1m_duration_hours` must be greater than 0.",
                    ));
                }
            }
        }
        _ => return Err(bad("Invalid action.")),
    }
    // Not checked by v31 (a non-integer throws in `parse_rule`).
    if v.get("priority").is_some_and(|p| p.as_u64().is_none_or(|n| n > u64::from(u32::MAX))) {
        return Err(bad("Parameter `priority` must be an unsigned integer."));
    }
    Ok(())
}

/// v31 `RateLimitManager::parse_rule` (the rule already checked): IPs first, then API keys.
fn parse_rule(v: &Value) -> ApiResult<Rule> {
    let action = match v.get("action").and_then(Value::as_str) {
        Some("allow") => Action::Allow,
        Some("block") => Action::Block,
        Some("throttle") => Action::Throttle,
        _ => return Err(bad("Invalid action.")),
    };
    let mut entities = Vec::new();
    for (k, kind) in [("ip_addresses", EntityType::Ip), ("api_keys", EntityType::ApiKey)] {
        for id in v.get(k).and_then(string_array).unwrap_or_default() {
            entities.push(Entity { kind, id });
        }
    }
    let int = |k: &str, default: i64| v.get(k).and_then(Value::as_i64).unwrap_or(default);
    let (t, d) = (v.get("auto_ban_1m_threshold"), v.get("auto_ban_1m_duration_hours"));
    let both = t.is_some() && d.is_some();
    Ok(Rule {
        id: 0,
        action,
        entities,
        minute_threshold: int("max_requests_1m", -1),
        hour_threshold: int("max_requests_1h", -1),
        auto_ban_1m_threshold: if both { int("auto_ban_1m_threshold", -1) } else { -1 },
        auto_ban_1m_duration_hours: if both { int("auto_ban_1m_duration_hours", -1) } else { -1 },
        apply_limit_per_entity: v.get("apply_limit_per_entity").and_then(Value::as_bool).unwrap_or(false),
        priority: v.get("priority").and_then(Value::as_u64).map_or(0, |p| p as u32),
    })
}

/// v31 `get_request_counter_key`: `<api key or .*>_<ip or .*>` as the rule counts requests.
fn request_counter_key(rule: &Rule, ip: &Entity, api_key: &Entity) -> String {
    let (mut has_key, mut has_ip, mut wild_key, mut wild_ip) = (false, false, false, false);
    for e in &rule.entities {
        match e.kind {
            EntityType::Ip => {
                has_ip = true;
                wild_ip |= e.id == WILDCARD;
            }
            EntityType::ApiKey => {
                has_key = true;
                wild_key |= e.id == WILDCARD;
            }
        }
    }
    let key_part = if !has_key || wild_key { WILDCARD } else { api_key.id.as_str() };
    let ip_part = if (!has_ip || wild_ip) && !rule.apply_limit_per_entity { WILDCARD } else { ip.id.as_str() };
    format!("{key_part}_{ip_part}")
}

impl Inner {
    fn now(&self) -> i64 {
        self.base_timestamp + wall_clock()
    }

    /// v31 `fill_bucket`: the rules of `target` whose entities of the other kind (if any) match `other`.
    fn fill_bucket(&self, target: &Entity, other: &Entity, bucket: &mut Vec<u32>) {
        let Some(ids) = self.by_entity.get(target) else { return };
        for &id in ids {
            if bucket.contains(&id) {
                continue;
            }
            let Some(rule) = self.rules.get(&u64::from(id)) else { continue };
            let mut has_other = false;
            for e in &rule.entities {
                if e.kind == other.kind {
                    has_other = true;
                    if e.id == other.id || e.id == WILDCARD {
                        bucket.push(id);
                    }
                }
            }
            if !has_other {
                bucket.push(id);
            }
        }
    }

    /// v31 `get_throttle_key`.
    fn throttle_key(&self, ip: &Entity, api_key: &Entity) -> Option<String> {
        [
            format!("{}_{}", api_key.id, ip.id),
            format!("{}_{WILDCARD}", api_key.id),
            format!("{WILDCARD}_{}", ip.id),
            format!("{WILDCARD}_{WILDCARD}"),
        ]
        .into_iter()
        .find(|k| self.throttled.contains_key(k.as_str()))
    }

    fn insert_rule(&mut self, rule: Rule) {
        for e in &rule.entities {
            let ids = self.by_entity.entry(e.clone()).or_default();
            if !ids.contains(&rule.id) {
                ids.push(rule.id);
            }
        }
        self.rules.insert(u64::from(rule.id), rule);
    }

    fn unlink_rule(&mut self, id: u32) {
        for ids in self.by_entity.values_mut() {
            ids.retain(|&r| r != id);
        }
        self.by_entity.retain(|_, ids| !ids.is_empty());
    }
}

impl RateLimitManager {
    /// v31 `RateLimitManager::init`: the rules and bans from the store.
    pub fn open(store: Arc<Store>) -> ApiResult<Self> {
        let mut inner = Inner::default();
        let read_u32 = |k: &str| -> ApiResult<u32> {
            Ok(store.get(k).map_err(|e| ApiError::new(500, e.to_string()))?.map_or(0, |b| keys::deserialize_u32(&b)))
        };
        inner.last_rule_id = read_u32(RULES_NEXT_ID)?;
        for kv in store.scan_prefix(format!("{RULES_PREFIX}_")) {
            let (_, v) = kv.map_err(|e| ApiError::new(500, e.to_string()))?;
            let Ok(json) = serde_json::from_slice::<Value>(&v) else { continue };
            if let Some(rule) = Rule::from_stored(&json) {
                inner.last_rule_id = inner.last_rule_id.max(rule.id + 1);
                inner.insert_rule(rule);
            }
        }
        inner.last_ban_id = read_u32(BANS_NEXT_ID)?;
        for kv in store.scan_prefix(format!("{BANS_PREFIX}_")) {
            let (_, v) = kv.map_err(|e| ApiError::new(500, e.to_string()))?;
            let Some(status) = serde_json::from_slice::<Value>(&v).ok().as_ref().and_then(Status::parse_json) else {
                continue;
            };
            inner.last_ban_id = inner.last_ban_id.max(status.id + 1);
            inner.throttled.insert(status.key(), status);
        }
        let rule_count = AtomicUsize::new(inner.rules.len());
        Ok(Self { store, inner: Mutex::new(inner), rule_count })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The store the rules and bans live in (v31: `<data-dir>/meta`).
    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    /// Rules and bans an earlier version kept in the main store, moved to the meta store where v31 (and now this
    /// server) keeps them. Answers how many keys moved.
    pub fn move_from(main: &Store, meta: &Store) -> ApiResult<usize> {
        let err = |e: anyhow::Error| ApiError::new(500, e.to_string());
        let mut moved = 0;
        let mut keys_vals: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for k in [RULES_NEXT_ID, BANS_NEXT_ID] {
            if let Some(v) = main.get(k).map_err(err)? {
                keys_vals.push((k.as_bytes().to_vec(), v));
            }
        }
        for prefix in [format!("{RULES_PREFIX}_"), format!("{BANS_PREFIX}_")] {
            for kv in main.scan_prefix(prefix) {
                let (k, v) = kv.map_err(err)?;
                keys_vals.push((k.to_vec(), v.to_vec()));
            }
        }
        for (k, v) in keys_vals {
            if meta.get(&k).map_err(err)?.is_none() {
                meta.insert(&k, &v).map_err(err)?;
            }
            main.remove(&k).map_err(err)?;
            moved += 1;
        }
        Ok(moved)
    }

    fn store_err(e: impl std::fmt::Display) -> ApiError {
        ApiError::new(500, e.to_string())
    }

    /// v31 `is_rate_limited`: whether a request of `api_key` from `ip` is refused, counting it otherwise.
    pub fn is_rate_limited(&self, api_key: &str, ip: &str) -> bool {
        if self.rule_count.load(Ordering::Relaxed) == 0 {
            return false;
        }
        let (api_key, ip) = (Entity::api_key(api_key), Entity::ip(ip));
        let mut g = self.lock();
        let inner = &mut *g;
        let mut bucket = Vec::new();
        inner.fill_bucket(&Entity::ip(WILDCARD), &api_key, &mut bucket);
        inner.fill_bucket(&Entity::api_key(WILDCARD), &ip, &mut bucket);
        inner.fill_bucket(&ip, &api_key, &mut bucket);
        inner.fill_bucket(&api_key, &ip, &mut bucket);
        if bucket.is_empty() {
            return false;
        }
        // The lowest priority value wins; ties keep the order found (v31's `std::sort` on so few rules).
        let rules: Vec<&Rule> = bucket.iter().filter_map(|id| inner.rules.get(&u64::from(*id))).collect();
        let Some(rule) = rules.iter().copied().min_by_key(|r| r.priority).cloned() else { return false };
        match rule.action {
            Action::Block => return true,
            Action::Allow => return false,
            Action::Throttle => {}
        }
        let now = inner.now();
        while let Some(key) = inner.throttle_key(&ip, &api_key) {
            let status = inner.throttled.get(key.as_str()).expect("found").clone();
            if status.throttling_to > now {
                return true;
            }
            let _ = self.store.remove(format!("{BANS_PREFIX}_{}", status.id));
            inner.throttled.remove(key.as_str());
            inner.exceeds.remove(key.as_str());
            if let Some(c) = inner.counters.get_mut(&key) {
                c.reset();
            }
        }

        let counter_key = request_counter_key(&rule, &ip, &api_key);
        let c = inner.counters.get_or_insert(&counter_key);
        if c.last_reset_minute <= now - 60 {
            c.previous_minute = c.current_minute;
            c.current_minute = 0;
            if c.last_reset_minute <= now - 120 {
                c.previous_minute = 0;
            }
            c.last_reset_minute = now;
        }
        if c.last_reset_hour <= now - 3600 {
            c.previous_hour = c.current_hour;
            c.current_hour = 0;
            if c.last_reset_hour <= now - 7200 {
                c.previous_hour = 0;
            }
            c.last_reset_hour = now;
        }
        // The previous window weighs by the share of the current one still to come.
        let weight = |elapsed: i64, window: i64| ((window - elapsed).max(0) as f64) / window as f64;
        let minute_rate = weight(now - c.last_reset_minute, 60) * c.previous_minute as f64 + c.current_minute as f64;
        if rule.minute_threshold >= 0 && minute_rate >= rule.minute_threshold as f64 {
            let auto_ban = rule.auto_ban_1m_threshold > 0 && rule.auto_ban_1m_duration_hours > 0;
            match inner.exceeds.get_mut(counter_key.as_str()) {
                None => {
                    let id = inner.last_throttle_id;
                    inner.last_throttle_id += 1;
                    inner.exceeds.insert(
                        counter_key.clone(),
                        Exceed { rule_id: id, entities: counter_key.clone(), request_count: 1 },
                    );
                    inner.counters.get_or_insert(&counter_key).threshold_exceed_count_minute += 1;
                }
                Some(e) => e.request_count += 1,
            }
            let exceeded = inner.counters.get_or_insert(&counter_key).threshold_exceed_count_minute;
            if auto_ban && exceeded > rule.auto_ban_1m_threshold {
                let (key_part, ip_part) = counter_key.split_once('_').unwrap_or((counter_key.as_str(), ""));
                let entity = if key_part == WILDCARD { Entity::api_key(WILDCARD) } else { api_key.clone() };
                let and_entity =
                    if ip_part == WILDCARD && !rule.apply_limit_per_entity { None } else { Some(ip.clone()) };
                self.temp_ban(inner, entity, rule.auto_ban_1m_duration_hours, and_entity);
            }
            return true;
        }
        let c = inner.counters.get_or_insert(&counter_key);
        let hour_rate = weight(now - c.last_reset_hour, 3600) * c.previous_hour as f64 + c.current_hour as f64;
        if rule.hour_threshold >= 0 && hour_rate >= rule.hour_threshold as f64 {
            match inner.exceeds.get_mut(counter_key.as_str()) {
                None => {
                    let id = inner.last_throttle_id;
                    inner.last_throttle_id += 1;
                    inner.exceeds.insert(
                        counter_key.clone(),
                        Exceed { rule_id: id, entities: counter_key.clone(), request_count: 1 },
                    );
                }
                Some(e) => e.request_count += 1,
            }
            return true;
        }
        c.current_minute += 1;
        c.current_hour += 1;
        inner.exceeds.remove(counter_key.as_str());
        false
    }

    /// v31 `temp_ban_entity_wrapped`.
    fn temp_ban(&self, inner: &mut Inner, entity: Entity, hours: i64, and_entity: Option<Entity>) {
        let key = format!("{}_{}", entity.id, and_entity.as_ref().map_or(WILDCARD, |a| a.id.as_str()));
        if inner.throttled.contains_key(key.as_str()) {
            return;
        }
        let now = inner.now();
        let status = Status {
            id: inner.last_ban_id,
            throttling_from: now,
            throttling_to: now + hours * 3600,
            entity,
            and_entity,
        };
        let _ = self.store.insert(format!("{BANS_PREFIX}_{}", status.id), ts_json::to_string(&status.to_json()));
        let _ = self.store.db().merge(BANS_NEXT_ID, keys::serialize_u32(1));
        inner.throttled.insert(key.clone(), status);
        inner.last_ban_id += 1;
        if let Some(c) = inner.counters.get_mut(&key) {
            c.current_minute = 0;
            c.current_hour = 0;
        }
    }

    /// v31 `add_rule` (`POST /limits`).
    pub fn add_rule(&self, v: &Value) -> ApiResult<Value> {
        let mut inner = self.lock();
        is_valid_rule(v)?;
        let mut rule = parse_rule(v)?;
        rule.id = inner.last_rule_id;
        self.store
            .insert(format!("{RULES_PREFIX}_{}", rule.id), ts_json::to_string(&rule.stored_json()))
            .map_err(|_| ApiError::new(500, "Failed to insert rule into the DB store"))?;
        self.store.db().merge(RULES_NEXT_ID, keys::serialize_u32(1)).map_err(Self::store_err)?;
        self.rule_count.fetch_add(1, Ordering::Relaxed);
        inner.last_rule_id += 1;
        let listed = rule.to_json();
        inner.insert_rule(rule);
        Ok(json!({"message": "Rule added successfully.", "rule": listed}))
    }

    /// v31 `edit_rule` (`PUT /limits/:id`).
    pub fn edit_rule(&self, id: u32, v: &Value) -> ApiResult<Value> {
        let mut inner = self.lock();
        if !inner.rules.contains_key(&u64::from(id)) {
            return Err(ApiError::not_found("Not Found"));
        }
        is_valid_rule(v)?;
        let mut rule = parse_rule(v)?;
        rule.id = id;
        self.store
            .insert(format!("{RULES_PREFIX}_{id}"), ts_json::to_string(&rule.stored_json()))
            .map_err(|_| ApiError::new(500, "Failed to update rule in the DB store"))?;
        inner.unlink_rule(id);
        let listed = rule.to_json();
        inner.insert_rule(rule);
        Ok(json!({"message": "Rule updated successfully.", "rule": listed}))
    }

    /// v31 `find_rule_by_id` (`GET /limits/:id`).
    pub fn find_rule_by_id(&self, id: u32) -> ApiResult<Value> {
        self.lock().rules.get(&u64::from(id)).map(Rule::to_json).ok_or_else(|| ApiError::not_found("Not Found"))
    }

    /// v31 `delete_rule_by_id` (`DELETE /limits/:id`).
    pub fn delete_rule_by_id(&self, id: u32) -> bool {
        let mut inner = self.lock();
        if self.store.remove(format!("{RULES_PREFIX}_{id}")).is_err() {
            return false;
        }
        if inner.rules.remove(&u64::from(id)).is_none() {
            return false;
        }
        inner.unlink_rule(id);
        self.rule_count.fetch_sub(1, Ordering::Relaxed);
        true
    }

    /// v31 `delete_ban_by_id` (`DELETE /limits/active/:id`).
    pub fn delete_ban_by_id(&self, id: u32) -> bool {
        let mut inner = self.lock();
        if self.store.remove(format!("{BANS_PREFIX}_{id}")).is_err() {
            return false;
        }
        let Some(key) = inner.throttled.iter().find(|(_, s)| s.id == id).map(|(k, _)| k.clone()) else { return false };
        inner.throttled.remove(key.as_str());
        true
    }

    /// v31 `delete_throttle_by_id` (`DELETE /limits/exceeds/:id`): an exceed and its counter.
    pub fn delete_throttle_by_id(&self, id: u32) -> bool {
        let mut inner = self.lock();
        let Some(key) = inner.exceeds.iter().find(|(_, e)| e.rule_id == id).map(|(k, _)| k.clone()) else {
            return false;
        };
        inner.counters.remove(&key);
        inner.exceeds.remove(key.as_str());
        true
    }

    /// v31 `get_all_rules`.
    pub fn get_all_rules(&self) -> Vec<Rule> {
        self.lock().rules.iter().map(|(_, r)| r.clone()).collect()
    }

    /// v31 `get_all_rules_json` (`GET /limits`).
    pub fn get_all_rules_json(&self) -> Value {
        Value::Array(self.lock().rules.iter().map(|(_, r)| r.to_json()).collect())
    }

    /// v31 `get_banned_entities`: the temporary bans naming an entity of `kind`, then the blocking rules'.
    pub fn get_banned_entities(&self, kind: EntityType) -> Vec<Status> {
        let inner = self.lock();
        let mut out = Vec::new();
        for (_, s) in inner.throttled.iter() {
            if s.entity.kind == kind {
                out.push(s.clone());
            }
            if s.and_entity.as_ref().is_some_and(|a| a.kind == kind) {
                out.push(s.clone());
            }
        }
        for (_, r) in inner.rules.iter() {
            if r.action == Action::Block {
                for e in r.entities.iter().filter(|e| e.kind == kind) {
                    out.push(Status {
                        id: 0,
                        throttling_from: 0,
                        throttling_to: 0,
                        entity: e.clone(),
                        and_entity: None,
                    });
                }
            }
        }
        out
    }

    /// v31 `get_exceeded_entities_json` (`GET /limits/exceeds`).
    pub fn get_exceeded_entities_json(&self) -> Value {
        Value::Array(self.lock().exceeds.iter().map(|(_, e)| e.to_json()).collect())
    }

    /// v31 `get_throttled_entities_json` (`GET /limits/active`): `ip_address` / `api_key` for the entities, the
    /// wildcard API key left out.
    pub fn get_throttled_entities_json(&self) -> Value {
        let inner = self.lock();
        let mut out = Vec::new();
        for (_, s) in inner.throttled.iter() {
            let mut j = json!({"id": s.id, "throttling_from": s.throttling_from, "throttling_to": s.throttling_to});
            for e in std::iter::once(&s.entity).chain(s.and_entity.as_ref()) {
                j[if e.kind == EntityType::Ip { "ip_address" } else { "api_key" }] = json!(e.id);
            }
            if j.get("api_key").and_then(Value::as_str) == Some(WILDCARD) {
                j.as_object_mut().expect("object").remove("api_key");
            }
            out.push(j);
        }
        Value::Array(out)
    }

    /// v31 `_set_base_timestamp` (tests): seconds added to the clock.
    pub fn set_base_timestamp(&self, t: i64) {
        self.lock().base_timestamp = t;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manager() -> (RateLimitManager, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("ts-ratelimit-{}-{}", std::process::id(), rand_suffix()));
        let store = Arc::new(Store::open(&dir, &ts_store::StoreOptions::default()).expect("store"));
        (RateLimitManager::open(store).expect("open"), dir)
    }

    fn rand_suffix() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    }

    #[test]
    fn rules_survive_a_restart_with_their_limits() {
        let (m, dir) = manager();
        m.add_rule(&json!({"action": "throttle", "api_keys": ["k"], "max_requests_1m": 2, "max_requests_1h": 50, "apply_limit_per_entity": true}))
            .unwrap();
        let before = m.get_all_rules();
        drop(m);
        let store = Arc::new(Store::open(&dir, &ts_store::StoreOptions::default()).unwrap());
        let m = RateLimitManager::open(store).unwrap();
        assert_eq!(before, m.get_all_rules());
        assert!(!m.is_rate_limited("k", "1.1.1.1"));
        assert!(!m.is_rate_limited("k", "1.1.1.1"));
        assert!(m.is_rate_limited("k", "1.1.1.1"));
        let next = m.add_rule(&json!({"action": "block", "ip_addresses": ["2.2.2.2"]})).unwrap();
        assert_eq!(next["rule"]["id"], 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn edit_replaces_the_rule() {
        let (m, dir) = manager();
        m.add_rule(&json!({"action": "block", "api_keys": ["a"]})).unwrap();
        assert!(m.is_rate_limited("a", "1.1.1.1"));
        let r = m.edit_rule(0, &json!({"action": "block", "api_keys": ["b"]})).unwrap();
        assert_eq!(r["rule"]["api_keys"], json!(["b"]));
        assert!(!m.is_rate_limited("a", "1.1.1.1"));
        assert!(m.is_rate_limited("b", "1.1.1.1"));
        assert_eq!(m.edit_rule(7, &json!({"action": "block", "api_keys": ["b"]})).unwrap_err().code, 404);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ban_ids_stay_unique_across_restarts() {
        let (m, dir) = manager();
        let mut inner = m.lock();
        m.temp_ban(&mut inner, Entity::api_key("k"), 1, None);
        drop(inner);
        drop(m);
        let store = Arc::new(Store::open(&dir, &ts_store::StoreOptions::default()).unwrap());
        let m = RateLimitManager::open(store).unwrap();
        let mut inner = m.lock();
        m.temp_ban(&mut inner, Entity::api_key("other"), 1, None);
        let ids: Vec<u32> = inner.throttled.iter().map(|(_, s)| s.id).collect();
        drop(inner);
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rule_checks() {
        let (m, dir) = manager();
        let err = |v: Value| m.add_rule(&v).unwrap_err().message;
        assert_eq!(
            err(json!({"action": "block", "ip_addresses": []})),
            "Parameter `ip_addresses` or `api_keys` must have at least one value."
        );
        assert_eq!(
            err(json!({"action": "block", "ip_addresses": ["a", 1]})),
            "Parameter `ip_addresses` must be an array of strings."
        );
        assert_eq!(
            err(json!({"action": "block", "ip_addresses": ["a"], "priority": "x"})),
            "Parameter `priority` must be an unsigned integer."
        );
        assert_eq!(err(json!({"action": 3, "ip_addresses": ["a"]})), "Parameter `action` must be a string.");
        let _ = std::fs::remove_dir_all(dir);
    }
}
