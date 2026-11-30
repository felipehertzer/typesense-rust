//! v31 `test/ratelimit_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    non_camel_case_types,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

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
                max_requests: rate_limit_max_requests_t {
                    minute_threshold: r.minute_threshold,
                    hour_threshold: r.hour_threshold,
                },
            })
            .collect()
    }
    fn get_banned_entities(&self, t: RateLimitedEntityType) -> Vec<rate_limit_status_t> {
        let kind = if t == RateLimitedEntityType::ip { rl::EntityType::Ip } else { rl::EntityType::ApiKey };
        self.0
            .get_banned_entities(kind)
            .iter()
            .map(|s| rate_limit_status_t {
                entity: (&s.entity).into(),
                and_entity: OptionEntity(s.and_entity.as_ref().map(Into::into)),
            })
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
#[test]
fn TestAddRateLimitApiKey() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    let mut res = manager.add_rule(json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 10, "max_requests_1h": 100, "auto_ban_1m_threshold": 10, "auto_ban_1m_duration_hours": 1}));

    assert_eq!(manager.get_all_rules().size(), 1);
}

#[test]
fn TestAddRateLimitIp() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    let mut res = manager.add_rule(json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1"]), "max_requests_1m": 10, "max_requests_1h": 100, "auto_ban_1m_threshold": 10, "auto_ban_1m_duration_hours": 1}));

    assert_eq!(manager.get_all_rules().size(), 1);
}

#[test]
fn TestGetBannedIps() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "block", "ip_addresses": json!(["0.0.0.1"])}));
    assert_eq!(manager.get_banned_entities(RateLimitedEntityType::ip).size(), 1);
}

#[test]
fn TestGetTrackedIps() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1"]), "max_requests_1m": 10, "max_requests_1h": 100, "auto_ban_1m_threshold": 10, "auto_ban_1m_duration_hours": 1}));
    let mut rules = manager.get_all_rules();
    let mut found = rules[0].action == RateLimitAction::throttle
        && rules[0].max_requests.minute_threshold == 10
        && rules[0].max_requests.hour_threshold == 100;
    found = found
        && rules[0].entities[0].entity_type == RateLimitedEntityType::ip
        && rules[0].entities[0].entity_id == "0.0.0.1";
    assert!(found);
}

#[test]
fn TestGetTrackedApiKeys() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 10, "max_requests_1h": 100, "auto_ban_1m_threshold": 10, "auto_ban_1m_duration_hours": 1}));
    let mut rules = manager.get_all_rules();
    let mut found = rules[0].action == RateLimitAction::throttle
        && rules[0].max_requests.minute_threshold == 10
        && rules[0].max_requests.hour_threshold == 100;
    found = found
        && rules[0].entities[0].entity_type == RateLimitedEntityType::api_key
        && rules[0].entities[0].entity_id == "test";
    assert!(found);
}

#[test]
fn TestBanIpPermanently() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "block", "ip_addresses": json!(["0.0.0.1"])}));
    let mut rules = manager.get_all_rules();
    let mut found = rules[0].action == RateLimitAction::block
        && rules[0].entities[0].entity_type == RateLimitedEntityType::ip
        && rules[0].entities[0].entity_id == "0.0.0.1";
    assert!(found);
}

#[test]
fn TestIsBannedIp() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "block", "ip_addresses": json!(["0.0.0.1"])}));
    assert!(manager.get_banned_entities(RateLimitedEntityType::ip).size() == 1);
    let mut banned_entities = manager.get_banned_entities(RateLimitedEntityType::ip);
    let mut found = banned_entities[0].entity.entity_type == RateLimitedEntityType::ip
        && banned_entities[0].entity.entity_id == "0.0.0.1";
    assert_eq!(banned_entities[0].and_entity.ok(), false);
    assert!(found);
}

#[test]
fn TestIsBannedIpTemp() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1"]), "max_requests_1m": 1, "max_requests_1h": 1}),
    );
    assert!(manager.get_all_rules().size() == 1);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestIsBannedAPIKeyPermanently() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "block", "api_keys": json!(["test"])}));
    assert!(manager.get_banned_entities(RateLimitedEntityType::api_key).size() == 1);
    let mut banned_entities = manager.get_banned_entities(RateLimitedEntityType::api_key);
    let mut found = banned_entities[0].entity.entity_type == RateLimitedEntityType::api_key
        && banned_entities[0].entity.entity_id == "test";
    assert!(found);
}

#[test]
fn TestIsBannedAPIKeyTemp() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 1, "max_requests_1h": 1}),
    );
    assert!(manager.get_all_rules().size() == 1);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestAllowAPIKey() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "allow", "api_keys": json!(["test"])}));
    assert!(manager.get_all_rules().size() == 1);
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test_"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
}

#[test]
fn TestAllowIp() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "allow", "ip_addresses": json!(["0.0.0.1"])}));
    assert!(manager.get_all_rules().size() == 1);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestThrottleAPIKey() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 1, "max_requests_1h": 1}),
    );
    assert!(manager.get_all_rules().size() == 1);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestDeleteRuleByID() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 1, "max_requests_1h": 1}),
    );
    assert!(manager.get_all_rules().size() == 1);
    let mut rules = manager.get_all_rules();
    manager.delete_rule_by_id(rules[0].id);
    assert_eq!(manager.get_all_rules().size(), 0);
}

#[test]
fn TestMinuteRateLimitAPIKey() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 5, "max_requests_1h": -1}),
    );
    assert!(manager.get_all_rules().size() == 1);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestHourRateLimitAPIKey() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": -1, "max_requests_1h": 5}),
    );
    assert!(manager.get_all_rules().size() == 1);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestMinuteRateLimitIp() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1"]), "max_requests_1m": 5, "max_requests_1h": -1}),
    );
    assert!(manager.get_all_rules().size() == 1);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestHourRateLimitIp() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1"]), "max_requests_1m": -1, "max_requests_1h": 5}),
    );
    assert!(manager.get_all_rules().size() == 1);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestGetAllRules() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1"]), "max_requests_1m": -1, "max_requests_1h": 5}),
    );
    manager.add_rule(
        json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 5, "max_requests_1h": -1}),
    );
    assert!(manager.get_all_rules().size() == 2);
}

#[test]
fn TestGetAllRulesEmpty() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    let mut rules = manager.get_all_rules();
    assert_eq!(rules.size(), 0);
}

#[test]
fn TestGetAllRulesJSON() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 5, "max_requests_1h": -1}),
    );
    let mut rules = manager.get_all_rules_json();
    assert_eq!(rules.is_array(), true);
    assert_eq!(rules.size(), 1);
    assert_eq!(rules[0].is_object(), true);
    assert_eq!(rules[0]["id"].is_number(), true);
    assert_eq!(rules[0]["api_keys"].is_array(), true);
    assert_eq!(rules[0]["api_keys"].size(), 1);
    assert_eq!(rules[0]["api_keys"][0].is_string(), true);
    assert_eq!(rules[0].count("ip_addresses"), 0);
}

#[test]
fn TestAutoBan() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 5, "max_requests_1h": -1, "auto_ban_1m_threshold": 2, "auto_ban_1m_duration_hours": 1}));
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    manager._set_base_timestamp(120);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    manager._set_base_timestamp(240);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    manager._set_base_timestamp(60 * 59);
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    manager._set_base_timestamp(60 * 60 * 2);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestWildcardAPIKeyWithFlag() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "api_keys": json!([".*"]), "max_requests_1m": 5, "max_requests_1h": -1, "apply_limit_per_entity": true}));
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
}

#[test]
fn TestWildcardAPIKeyWithoutFlag() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(
        json!({"action": "throttle", "api_keys": json!([".*"]), "max_requests_1m": 5, "max_requests_1h": -1}),
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
}

#[test]
fn TestPriority() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "api_keys": json!([".*"]), "max_requests_1m": 2, "max_requests_1h": -1, "priority": 3, "apply_limit_per_entity": true}));
    manager.add_rule(json!({"action": "throttle", "api_keys": json!(["test"]), "max_requests_1m": 5, "max_requests_1h": -1, "priority": 1}));
    manager.add_rule(json!({"action": "block", "api_keys": json!(["test1"]), "priority": 4}));
    manager.add_rule(json!({"action": "allow", "api_keys": json!(["test2"]), "priority": 0}));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );

    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));

    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test2"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test2"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test2"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
}

#[test]
fn TestAndRule() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "api_keys": json!(["test"]), "ip_addresses": json!(["0.0.0.1"]), "max_requests_1m": 5, "max_requests_1h": -1, "priority": 3}));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );

    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
}

#[test]
fn TestExceedCounter() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "api_keys": json!([".*"]), "priority": 3, "apply_limit_per_entity": true, "max_requests_1m": 3, "max_requests_1h": -1}));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );

    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );

    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));

    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));

    let mut exceeds = manager.get_exceeded_entities_json();
    assert_eq!(exceeds.size(), 2);

    assert_eq!(exceeds[0]["api_key"], ".*");
    assert_eq!(exceeds[0]["ip"], "0.0.0.2");
    assert_eq!(exceeds[0]["request_count"], 10);

    assert_eq!(exceeds[1]["api_key"], ".*");
    assert_eq!(exceeds[1]["ip"], "0.0.0.1");
    assert_eq!(exceeds[1]["request_count"], 9);
}

#[test]
fn TestActiveThrottles() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1"]), "priority": 3, "max_requests_1m": 3, "max_requests_1h": -1, "auto_ban_1m_threshold": 1, "auto_ban_1m_duration_hours": 1}));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    manager._set_base_timestamp(120);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );

    let mut throttles = manager.get_throttled_entities_json();
    assert_eq!(throttles.size(), 1);
    assert_eq!(throttles[0]["ip_address"], "0.0.0.1");
    assert_eq!(throttles[0].count("api_key"), 0);
    assert_eq!(throttles[0].count("throttling_from"), 1);
    assert_eq!(throttles[0].count("throttling_to"), 1);
}

#[test]
fn TestMultiSearchRateLimiting() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());
    manager.add_rule(json!({
        "action": "throttle",
        "ip_addresses": [".*"],
        "priority": 3,
        "max_requests_1m": 3,
        "max_requests_1h": -1,
        "apply_limit_per_entity": true
    }));

    let (status, body) = post_multi_search_limits(&manager, "4:test0.0.0.1", 5);
    assert_eq!(status, 429);
    assert_eq!(body, "{\"message\":\"Rate limit exceeded or blocked\"}");

    let (status, _) = post_multi_search_limits(&manager, "4:test0.0.0.2", 2);
    assert_eq!(status, 200);
}

#[test]
fn TestDeleteBanByID() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "ip_addresses": json!([".*"]), "priority": 3, "max_requests_1m": 3, "max_requests_1h": -1, "apply_limit_per_entity": true, "auto_ban_1m_threshold": 1, "auto_ban_1m_duration_hours": 1}));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    manager._set_base_timestamp(120);
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );

    let mut throttles = manager.get_throttled_entities_json();
    assert_eq!(throttles.size(), 1);
    assert_eq!(throttles[0]["ip_address"], "0.0.0.1");
    assert_eq!(throttles[0].count("api_key"), 0);
    assert_eq!(throttles[0].count("throttling_from"), 1);
    assert_eq!(throttles[0].count("throttling_to"), 1);

    assert!(manager.delete_ban_by_id(&throttles[0]["id"]));
    assert_eq!(manager.get_throttled_entities_json().size(), 0);
}

#[test]
fn TestInvalidRules() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    let mut res = manager.add_rule(json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1", "0.0.0.2"]), "api_keys": json!(["test1", "test2"]), "priority": 3, "max_requests_1m": 3, "max_requests_1h": -1, "apply_limit_per_entity": true, "auto_ban_1m_threshold": 1, "auto_ban_1m_duration_hours": 1}));

    assert!(!res.ok());
    assert_eq!(400, res.code());
    assert_eq!("Many to many rule is not supported.", res.error());

    res = manager.add_rule(json!({"action": "throttle", "priority": 3, "max_requests_1m": 3, "max_requests_1h": -1, "apply_limit_per_entity": true, "auto_ban_1m_threshold": 1, "auto_ban_1m_duration_hours": 1}));

    assert!(!res.ok());
    assert_eq!(400, res.code());
    assert_eq!("Parameter `ip_addresses` or `api_keys` is required.", res.error());

    res = manager.add_rule(json!({"ip_addresses": json!([".*"]), "priority": 3, "max_requests_1m": 3, "max_requests_1h": -1, "apply_limit_per_entity": true, "auto_ban_1m_threshold": 1, "auto_ban_1m_duration_hours": 1}));

    assert!(!res.ok());
    assert_eq!(400, res.code());
    assert_eq!("Parameter `action` is required.", res.error());

    res = manager.add_rule(json!({"action": "throttle", "ip_addresses": ".*", "priority": 3, "max_requests_1m": 3, "max_requests_1h": -1, "apply_limit_per_entity": true, "auto_ban_1m_threshold": 1, "auto_ban_1m_duration_hours": 1}));

    assert!(!res.ok());
    assert_eq!(400, res.code());
    assert_eq!("Parameter `ip_addresses` must be an array of strings.", res.error());

    res = manager.add_rule(json!({"action": "throttle", "ip_addresses": json!([".*"]), "priority": 3}));

    assert!(!res.ok());
    assert_eq!(400, res.code());
    assert_eq!("At least  one of `max_requests_1m` or `max_requests_1h` is required.", res.error());

    res = manager
        .add_rule(json!({"action": "throttle", "ip_addresses": json!([".*"]), "priority": 3, "max_requests_1m": "aa"}));

    assert!(!res.ok());
    assert_eq!(400, res.code());
    assert_eq!("Parameter `max_requests_1m` must be an integer.", res.error());

    res = manager.add_rule(json!({"action": "invalid", "ip_addresses": json!([".*"]), "priority": 3, "max_requests_1m": 3, "max_requests_1h": 3, "apply_limit_per_entity": true, "auto_ban_1m_threshold": 1, "auto_ban_1m_duration_hours": 1}));

    assert!(!res.ok());
    assert_eq!(400, res.code());
    assert_eq!("Invalid action.", res.error());
}

#[test]
fn TestOneToManyRule() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "ip_addresses": json!(["0.0.0.1", "0.0.0.2"]), "api_keys": json!(["test"]), "priority": 3, "max_requests_1m": 2, "max_requests_1h": -1, "apply_limit_per_entity": true, "auto_ban_1m_threshold": 1, "auto_ban_1m_duration_hours": 1}));

    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );

    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));
    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.2")
    ));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.2")
        )
    );
}

#[test]
fn TestDeleteThrottleByID() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "throttle", "ip_addresses": json!([".*"]), "priority": 3, "max_requests_1m": 3, "max_requests_1h": -1, "apply_limit_per_entity": true}));

    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
    assert!(
        manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );

    let mut exceeds = manager.get_exceeded_entities_json();
    assert_eq!(1 as usize, exceeds.size());
    let mut id = exceeds[0]["id"].clone();
    let mut res = manager.delete_throttle_by_id(id);
    assert!(res);
    exceeds = manager.get_exceeded_entities_json();
    assert_eq!(0 as usize, exceeds.size());
    assert!(
        !manager.is_rate_limited(
            entity(RateLimitedEntityType::api_key, "test"),
            entity(RateLimitedEntityType::ip, "0.0.0.1")
        )
    );
}

#[test]
fn TestOneToManyFillTest() {
    let env = Env::new();
    let manager = Manager(env.rate_limit_manager());

    manager.add_rule(json!({"action": "block", "ip_addresses": json!(["0.0.0.1"]), "api_keys": json!(["test", "test1", "test2"]), "priority": 3}));

    assert!(manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));

    let mut rules = manager.get_all_rules_json();
    assert_eq!(1 as usize, rules.size());
    manager.delete_rule_by_id(&rules[0]["id"]);
    assert_eq!(0 as usize, manager.get_all_rules_json().size());

    manager.add_rule(json!({"action": "block", "ip_addresses": json!(["0.0.0.1"]), "api_keys": json!(["test", "test2"]), "priority": 3}));

    assert!(!manager.is_rate_limited(
        entity(RateLimitedEntityType::api_key, "test1"),
        entity(RateLimitedEntityType::ip, "0.0.0.1")
    ));
}
