"""Hand edits of the ratelimit_test draft: (test, old, new), or (test, None, port) for a whole test."""

CPP_RULES = [
    (r"\{RateLimitedEntityType::(\w+),\s*(\"[^\"]*\")\}", r"entity(RateLimitedEntityType::\1, \2)"),
    (r"this->changeBaseTimestamp\(", "manager->_set_base_timestamp("),
    (r"(manager->add_rule\()\{", r"\1nlohmann::json{"),
]

EDITS = []

EDITS += [
    ("TestDeleteBanByID", 'manager.delete_ban_by_id(throttles[0]["id"])', 'manager.delete_ban_by_id(&throttles[0]["id"])'),
    ("TestOneToManyFillTest", 'manager.delete_rule_by_id(rules[0]["id"])', 'manager.delete_rule_by_id(&rules[0]["id"])'),
]

# `post_multi_search` is the server's handler; its rate limit part (metadata, one count per search) is ported in
# the header, and the HTTP route is checked by `corpus/ratelimit.jsonl`.
EDITS += [("TestMultiSearchRateLimiting", None, r'''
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
''')]
