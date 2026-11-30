"""Hand edits of the analytics_manager_test draft: (test, old, new), or (test, None, port) for a whole test."""

# The fixture's clock expression and the managers' C++ spellings.
CPP_RULES = [
    (r"std::chrono::duration_cast<std::chrono::microseconds>\(\s*std::chrono::system_clock::now\(\)\.time_since_epoch\(\)\)\.count\(\)", "now_micros()"),
    (r"uint64_t\(SearchAnalytics::QUERY_FINALIZATION_INTERVAL_MICROS\)", "QUERY_FINALIZATION_INTERVAL_MICROS"),
    (r"SearchAnalytics::QUERY_FINALIZATION_INTERVAL_MICROS", "QUERY_FINALIZATION_INTERVAL_MICROS"),
    (r"EXPECT_NO_THROW\(\{(.*?)\}\);", r"{\1}"),
    (r"\.get<std::vector<nlohmann::json>>\(\)", ""),
    (r"std::stringstream docs_stream\(docs\);\s*std::string line;", ""),
    (r"while \(std::getline\(docs_stream, line\)\) \{", "for(auto& line : split_lines(docs)) {"),
]
RS_RULES = [
    (r"for\(auto& \[(\w+), (\w+)\] : ([^)]+)\) \{", r"for &(ref \1, \2) in \3.iter() {"),
    (r"\.begin\(\)\.second", "[0].1"),
    (r"serialize_as_docs\((\w+)\)", r"serialize_as_docs(&mut \1)"),
    (r"std::unordered_set<std::string> (\w+);", r"let mut \1: std::collections::HashSet<String> = Default::default();"),
    (r"\bids\.size\(\)", "ids.len()"),
    (r"\bline\.empty\(\)", "line.is_empty()"),
    (r"\(user_id\)\.into\(\)", "user_id.to_string()"),
    (r"\.create_rule\(", ".create_rule(&mut "),
    (r"\.list_rules\(\)", '.list_rules("")'),
    (r"\.query_counts\.size\(\)", ".query_counts.len()"),
    (r"(get_counter_op|get_log_op|counter_events|log_events)\.size\(\)", r"\1.len()"),
]
EDITS = []

EDITS += [
    ("DocCounterEvents", "events.size()", "events.len()"),
    ("DocCounterEvents", 'events.find("product_popularity") != events.end()', 'events.contains_key("product_popularity")'),
]


# Tests over v31's request handlers and brace-initialized JSON, ported by hand.
EDITS += [("DocumentLogValidationAndCustomMetadata", None, r'''
#[test]
fn DocumentLogValidationAndCustomMetadata() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let doc_analytics = DocAnalytics(&env);
    assert!(env.create_collection_json(parse(r#"{"name":"products","fields":[{"name":"title","type":"string"}]}"#)).ok());
    for kind in ["click", "conversion", "visit", "custom"] {
        let mut rule = json!({"name": kind, "type": "log", "collection": "products", "event_type": kind});
        assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());
        for query in [json!(5), json!(null), json!(false), json!([]), json!({})] {
            let op = analyticsManager.add_external_event("127.0.0.1", json!({"name": kind, "data": {"doc_id": "1", "user_id": "u", "query": query}}));
            assert!(!op.ok());
            assert_eq!(op.code(), 400);
            assert_eq!(op.error(), "query should be a string");
        }
        assert!(doc_analytics.get_doc_log_events()[kind].is_empty());
    }
    for value in [json!(3), json!(null), json!(false), json!([]), json!({})] {
        let op = analyticsManager.add_external_event("127.0.0.1", json!({"name": "custom", "data": {"doc_id": "1", "user_id": "u", "qty": value}}));
        assert!(!op.ok());
        assert_eq!(op.code(), 400);
        assert_eq!(op.error(), "Custom event field 'qty' should be a string");
    }
    assert!(doc_analytics.get_doc_log_events()["custom"].is_empty());
    for multiple in [false, true] {
        let mut data = json!({"user_id": "u", "query": "hello", "qty": "3", "timestamp": "bad", "name": "spoof", "collection": "spoof", "event_type": "spoof"});
        if multiple {
            data["doc_ids"] = json!(["1", "2"]);
        } else {
            data["doc_id"] = json!("1");
        }
        assert!(analyticsManager.add_external_event("127.0.0.1", json!({"name": "custom", "data": data})).ok());
        let logs = doc_analytics.get_doc_log_events();
        let mut result = json!(null);
        logs["custom"].last().unwrap().to_json_into(&mut result, "products");
        assert_eq!(result["name"], "custom");
        assert_eq!(result["event_type"], "custom");
        assert_eq!(result["collection"], "products");
        assert!(result["timestamp"].is_u64());
        assert_eq!(result["query"], "hello");
        assert_eq!(result["qty"], "3");
        assert_eq!(result["user_id"], "u");
        if multiple {
            assert_eq!(result["doc_ids"], data["doc_ids"]);
        } else {
            assert_eq!(result["doc_id"], "1");
        }
    }
}
'''), ("AnalyticsEventRetrievalLimitValidation", None, r'''
#[test]
fn AnalyticsEventRetrievalLimitValidation() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    assert!(env.create_collection_json(parse(r#"{"name":"products","fields":[{"name":"title","type":"string"}]}"#)).ok());
    let mut rule = parse(r#"{"name":"logs","type":"log","collection":"products","event_type":"click"}"#);
    assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());
    for n in ["x", "1x", "-1", "9999999999999999999999", "4294967296", "\0", "1\0x"] {
        let (status, body) = get_analytics_events(&env, &[("name", "logs"), ("user_id", "u"), ("n", n)]);
        assert_eq!(status, 400, "{n:?}");
        assert_eq!(body["message"], "Parameter 'n' must be a non-negative integer within the uint32 range.");
    }
    for n in ["0", "1", "1000", "+1", " 1"] {
        let (status, _) = get_analytics_events(&env, &[("name", "logs"), ("user_id", "u"), ("n", n)]);
        assert_eq!(status, 200, "{n:?}");
    }
    let (status, body) = get_analytics_events(&env, &[("name", "logs"), ("user_id", "u"), ("n", "1001")]);
    assert_eq!(status, 400);
    assert_eq!(body["message"], "N cannot be greater than 1000");
}
'''), ("EventJsonNumericOverflowReturnsBadRequest", None, r'''
#[test]
fn EventJsonNumericOverflowReturnsBadRequest() {
    let env = Env::new();
    setup(&env);
    for body in [r#"{"name":"logs","data":{"timestamp":1e400}}"#, r#"{"name":"logs","data":{"timestamp":-1e400}}"#, r#"{"name":"#] {
        let (status, res) = post_create_event(&env, body);
        assert_eq!(status, 400);
        assert_eq!(res["message"], "Bad JSON.");
    }
}
'''), ("SearchTimestampRangeValidation", None, r'''
#[test]
fn SearchTimestampRangeValidation() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    assert!(env.create_collection_json(parse(r#"{"name":"products","fields":[{"name":"q","type":"string"},{"name":"count","type":"int32"}]}"#)).ok());
    for kind in ["log", "popular_queries", "nohits_queries"] {
        let mut rule = json!({"name": kind, "type": kind, "collection": "products", "event_type": "search",
                              "params": {"destination_collection": "products", "limit": 100u32}});
        assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());
        for ts in ["-1", "-1.5", "1e100", "18446744073709551616", "18446744073709551616.0"] {
            let data = json!({"q": "hello", "user_id": "u", "timestamp": parse(ts)});
            let op = analyticsManager.add_external_event("127.0.0.1", json!({"name": kind, "data": data}));
            assert!(!op.ok(), "{ts}");
            assert_eq!(op.code(), 400);
            assert_eq!(op.error(), "'timestamp' must be non-negative and less than 2^64");
        }
        if kind == "log" {
            assert!(search_analytics.get_search_log_events()[kind].is_empty());
        } else {
            assert!(search_analytics.get_search_counter_events()[kind].query_counts.is_empty());
        }
        for ts in ["0", "0.0", "123.5", "18446744073709549568.0", "18446744073709551615"] {
            let value = parse(ts);
            let op = analyticsManager.add_external_event("127.0.0.1", json!({"name": kind, "data": {"q": ts, "user_id": "u", "timestamp": value}}));
            assert!(op.ok(), "{ts}");
            if kind == "log" {
                let expected = value.as_u64().unwrap_or_else(|| value.as_f64().unwrap() as u64);
                assert_eq!(search_analytics.get_search_log_events()[kind].last().unwrap().timestamp, expected);
            }
        }
    }
}
'''), ("UninitializedAnalyticsStore", None, r'''
#[test]
fn UninitializedAnalyticsStore() {
    // when the analytics store is not initialized, get_events returns no events
    let env = Env::new();
    setup(&env);
    env.analytics().init(None, 5);
    env.analytics().set_rate_limit_enabled(false);
    let analyticsManager = AnalyticsManager(&env);
    assert!(env.create_collection_json(parse(r#"{"name": "products", "fields": [{"name": "name", "type": "string"}]}"#)).ok());
    assert!(env.create_collection_json(parse(r#"{"name": "products_queries", "fields": [{"name": "q", "type": "string"}, {"name": "count", "type": "int32"}]}"#)).ok());
    let mut rule = parse(r#"{
        "name": "product_queries_aggregation", "type": "popular_queries", "collection": "products",
        "event_type": "search", "rule_tag": "popular_queries",
        "params": {"destination_collection": "products_queries", "capture_search_requests": false, "limit": 1000}
    }"#);
    assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());
    let add_event_op = analyticsManager.add_external_event("127.0.0.1", parse(r#"{
        "name": "product_queries_aggregation", "event_type": "search", "data": {"q": "running shoes", "user_id": "1234"}}"#));
    assert!(add_event_op.ok());
    let get_events_op = analyticsManager.get_events("1234", "product_queries_aggregation", 10);
    assert!(get_events_op.ok());
    assert!(get_events_op.get()["events"].as_array().unwrap().is_empty());
}
''')]
