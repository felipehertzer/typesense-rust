//! v31 `test/ratelimit_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_engine::ratelimit as rl;
use ts_v31_tests::*;

/// v31 `RateLimitedEntityType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RateLimitedEntityType {
    ip,
    api_key,
}

/// v31 `RateLimitAction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RateLimitAction {
    allow,
    block,
    throttle,
}

/// v31 `rate_limit_entity_t`.
#[derive(Debug, Clone, PartialEq)]
struct rate_limit_entity_t {
    entity_type: RateLimitedEntityType,
    entity_id: String,
}

fn entity(entity_type: RateLimitedEntityType, id: &str) -> rate_limit_entity_t {
    rate_limit_entity_t { entity_type, entity_id: id.to_string() }
}

impl From<&rl::Entity> for rate_limit_entity_t {
    fn from(e: &rl::Entity) -> Self {
        let entity_type = match e.kind {
            rl::EntityType::Ip => RateLimitedEntityType::ip,
            rl::EntityType::ApiKey => RateLimitedEntityType::api_key,
        };
        rate_limit_entity_t { entity_type, entity_id: e.id.clone() }
    }
}

/// v31 `rate_limit_max_requests_t`.
#[derive(Debug, Clone)]
struct rate_limit_max_requests_t {
    minute_threshold: i64,
    hour_threshold: i64,
}

/// v31 `rate_limit_rule_t`.
#[derive(Debug, Clone)]
struct rate_limit_rule_t {
    id: u32,
    action: RateLimitAction,
    entities: Vec<rate_limit_entity_t>,
    max_requests: rate_limit_max_requests_t,
}

/// v31 `Option<rate_limit_entity_t>`.
#[derive(Debug, Clone)]
struct OptionEntity(Option<rate_limit_entity_t>);

impl OptionEntity {
    fn ok(&self) -> bool {
        self.0.is_some()
    }
}

/// v31 `rate_limit_status_t`.
#[derive(Debug, Clone)]
struct rate_limit_status_t {
    entity: rate_limit_entity_t,
    and_entity: OptionEntity,
}

/// `RateLimitManager::getInstance()` as the fixture uses it (`init(store)` in `SetUp`, `clear_all` after).
struct Manager(rl::RateLimitManager);

fn json_id(v: &Value) -> u32 {
    v.as_u64().expect("an id") as u32
}

impl Manager {
    fn add_rule(&self, v: Value) -> Op<Value> {
        self.0.add_rule(&v).into()
    }
    fn is_rate_limited(&self, key_entity: rate_limit_entity_t, ip_entity: rate_limit_entity_t) -> bool {
        self.0.is_rate_limited(&key_entity.entity_id, &ip_entity.entity_id)
    }
    fn get_all_rules(&self) -> Vec<rate_limit_rule_t> {
        self.0
            .get_all_rules()
            .iter()
            .map(|r| rate_limit_rule_t {
                id: r.id,
                action: match r.action {
                    rl::Action::Allow => RateLimitAction::allow,
                    rl::Action::Block => RateLimitAction::block,
                    rl::Action::Throttle => RateLimitAction::throttle,
                },
                entities: r.entities.iter().map(rate_limit_entity_t::from).collect(),
                max_requests: rate_limit_max_requests_t { minute_threshold: r.minute_threshold, hour_threshold: r.hour_threshold },
            })
            .collect()
    }
    fn get_banned_entities(&self, t: RateLimitedEntityType) -> Vec<rate_limit_status_t> {
        let kind = if t == RateLimitedEntityType::ip { rl::EntityType::Ip } else { rl::EntityType::ApiKey };
        self.0
            .get_banned_entities(kind)
            .iter()
            .map(|s| rate_limit_status_t { entity: (&s.entity).into(), and_entity: OptionEntity(s.and_entity.as_ref().map(Into::into)) })
            .collect()
    }
    fn get_all_rules_json(&self) -> Value {
        self.0.get_all_rules_json()
    }
    fn get_exceeded_entities_json(&self) -> Value {
        self.0.get_exceeded_entities_json()
    }
    fn get_throttled_entities_json(&self) -> Value {
        self.0.get_throttled_entities_json()
    }
    fn delete_rule_by_id(&self, id: impl IdArg) -> bool {
        self.0.delete_rule_by_id(id.id())
    }
    fn delete_ban_by_id(&self, id: impl IdArg) -> bool {
        self.0.delete_ban_by_id(id.id())
    }
    fn delete_throttle_by_id(&self, id: impl IdArg) -> bool {
        self.0.delete_throttle_by_id(id.id())
    }
    fn _set_base_timestamp(&self, t: i64) {
        self.0.set_base_timestamp(t);
    }
}

/// An id as the tests pass one: a rule's `id` or a JSON value.
trait IdArg {
    fn id(&self) -> u32;
}
impl IdArg for u32 {
    fn id(&self) -> u32 {
        *self
    }
}
impl IdArg for Value {
    fn id(&self) -> u32 {
        json_id(self)
    }
}
impl IdArg for &Value {
    fn id(&self) -> u32 {
        json_id(self)
    }
}

/// v31 `get_api_key_and_ip` (core_api.cpp:3015): `<length of key>:<key><ip>`, the IP checked.
fn get_api_key_and_ip(metadata: &str) -> Option<(String, String)> {
    let colon = metadata.find(':')?;
    let valid_ip = |addr: &str| addr.parse::<std::net::IpAddr>().is_ok();
    if metadata.len() >= 2 && metadata.as_bytes()[0] == b'0' && colon == 1 {
        let addr = &metadata[colon + 1..];
        return valid_ip(addr).then(|| (String::new(), addr.to_string()));
    }
    let len: usize = metadata[..colon].parse().ok()?;
    let api_key = metadata.get(colon + 1..colon + 1 + len)?;
    let addr = &metadata[colon + 1 + len..];
    valid_ip(addr).then(|| (api_key.to_string(), addr.to_string()))
}

/// The rate limit part of v31 `post_multi_search` (core_api.cpp:1045): each search counts once; the status
/// and body it answers when one is refused, else 200 (the searches then run, as any multi_search).
fn post_multi_search_limits(manager: &Manager, metadata: &str, searches: usize) -> (u16, String) {
    let Some((api_key, addr)) = get_api_key_and_ip(metadata) else {
        return (400, r#"{"message":"Invalid metadata"}"#.to_string());
    };
    for _ in 0..searches {
        if manager.0.is_rate_limited(&api_key, &addr) {
            return (429, r#"{"message":"Rate limit exceeded or blocked"}"#.to_string());
        }
    }
    (200, String::new())
}
