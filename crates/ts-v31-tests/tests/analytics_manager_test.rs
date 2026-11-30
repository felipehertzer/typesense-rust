//! v31 `test/analytics_manager_test.cpp`, ported (see `src/lib.rs`).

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

use std::collections::{BTreeMap, HashMap};
use ts_engine::analytics as an;
use ts_v31_tests::analytics_api::*;
use ts_v31_tests::*;

/// v31 `doc_counter_event_t`.
#[derive(Debug, Clone)]
struct doc_counter_event_t {
    counter_field: String,
    docid_counts: BTreeMap<String, u64>,
    destination_collection: String,
}

/// `DocAnalytics::get_instance()`.
struct DocAnalytics<'a>(&'a Env);

impl DocAnalytics<'_> {
    fn get_doc_log_events(&self) -> HashMap<String, Vec<an::DocEvent>> {
        self.0.analytics().doc_log_events().into_iter().collect()
    }
    fn get_doc_counter_events(&self) -> HashMap<String, doc_counter_event_t> {
        self.0
            .analytics()
            .doc_counter_events()
            .into_iter()
            .map(|(k, c)| {
                (
                    k,
                    doc_counter_event_t {
                        counter_field: c.counter_field,
                        docid_counts: c.docid_counts,
                        destination_collection: c.destination_collection,
                    },
                )
            })
            .collect()
    }
}

/// `doc_event_t::to_json(obj, coll)`.
trait DocEventToJson {
    fn to_json_into(&self, obj: &mut Value, coll: &str);
}
impl DocEventToJson for an::DocEvent {
    fn to_json_into(&self, obj: &mut Value, coll: &str) {
        *obj = self.to_json(coll);
    }
}

/// v31 `get_analytics_events(req, res)` (core_api.cpp:3905): the status and body it answers.
fn get_analytics_events(env: &Env, params: &[(&str, &str)]) -> (u16, Value) {
    let p: BTreeMap<&str, &str> = params.iter().copied().collect();
    match env.analytics().events_request(p.get("user_id").copied(), p.get("name").copied(), p.get("n").copied()) {
        Ok(v) => (200, v),
        Err(e) => (e.code, json!({"message": e.message})),
    }
}

/// v31 `post_create_event(req, res)` (core_api.cpp:3762).
fn post_create_event(env: &Env, body: &str) -> (u16, Value) {
    let Ok(v) = ts_json::nl::parse(body.as_bytes()) else { return (400, json!({"message": "Bad JSON."})) };
    match env.analytics().add_external_event("127.0.0.1", &v) {
        Ok(()) => (200, json!({"ok": true})),
        Err(e) => (e.code, json!({"message": e.message})),
    }
}

/// The fixture's set-up (`setupCollection`).
fn setup(env: &Env) {
    env.set_search_analytics(true);
    env.analytics().init(Some(env.analytics_events_store()), 5);
    env.analytics().set_rate_limit_enabled(false);
}

/// `std::chrono::…::now()` in microseconds.
fn now_micros() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as u64).unwrap_or(0)
}

const QUERY_FINALIZATION_INTERVAL_MICROS: u64 = an::QUERY_FINALIZATION_INTERVAL_MICROS;
#[test]
fn CreateRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
        "name": "products",
        "fields": [
          {"name": "company_name", "type": "string" },
          {"name": "num_employees", "type": "int32" },
          {"name": "country", "type": "string", "facet": true },
          {"name": "popularity", "type": "int32", "optional": true}
        ],
        "default_sorting_field": "num_employees"
    }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut queries_schema = parse(
        r#"{
        "name": "queries",
        "fields": [
            {"name": "q", "type": "string"},
            {"name": "count", "type": "int32"}
        ]
    }"#,
    );

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut popular_queries_analytics_rule = parse(
        r#"{
        "name": "popular_queries_products",
        "type": "popular_queries",
        "collection": "products",
        "event_type": "search",
        "rule_tag": "popular_queries",
        "params": {
          "destination_collection": "queries",
          "capture_search_requests": false,
          "limit": 1000
        }
      }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut counter_analytics_rule = parse(
        r#"{
      "name": "product_popularity",
      "type": "counter",
      "collection": "products",
      "event_type": "click",
      "rule_tag": "tag2",
      "params": {
        "counter_field": "popularity",
        "weight": 1
      }
    }"#,
    );

    create_op = analyticsManager.create_rule(&mut counter_analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut nohits_analytics_rule = parse(
        r#"{
      "name": "no_hit_queries_products",
      "type": "nohits_queries",
      "collection": "products",
      "event_type": "search",
      "params": {
        "destination_collection": "queries",
        "capture_search_requests": false,
        "limit": 1000
      }
    }"#,
    );

    create_op = analyticsManager.create_rule(&mut nohits_analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut log_analytics_rule = parse(
        r#"{
      "name": "product_clicks",
      "type": "log",
      "collection": "products",
      "event_type": "click",
      "rule_tag": "tag1"
    }"#,
    );

    create_op = analyticsManager.create_rule(&mut log_analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());
}

#[test]
fn UpsertRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string", "facet": true },
        {"name": "popularity", "type": "int32", "optional": true}
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut queries_schema = parse(
        r#"{
      "name": "queries",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    queries_schema = parse(
        r#"{
      "name": "queries1",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut popular_queries_analytics_rule = parse(
        r#"{
      "name": "popular_queries_products",
      "type": "popular_queries",
      "collection": "products",
      "event_type": "search",
      "rule_tag": "popular_queries",
      "params": {
        "destination_collection": "queries",
        "capture_search_requests": false,
        "limit": 1000
      }
    }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, true, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut get_op = analyticsManager.get_rule("popular_queries_products");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get()["name"], "popular_queries_products");
    assert_eq!(get_op.get()["type"], "popular_queries");
    assert_eq!(get_op.get()["collection"], "products");
    assert_eq!(get_op.get()["event_type"], "search");
    assert_eq!(get_op.get()["rule_tag"], "popular_queries");
    assert_eq!(get_op.get()["params"]["destination_collection"], "queries");

    create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, true, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    get_op = analyticsManager.get_rule("popular_queries_products");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get()["name"], "popular_queries_products");
    assert_eq!(get_op.get()["type"], "popular_queries");
    assert_eq!(get_op.get()["collection"], "products");
    assert_eq!(get_op.get()["event_type"], "search");
    assert_eq!(get_op.get()["rule_tag"], "popular_queries");
    assert_eq!(get_op.get()["params"]["destination_collection"], "queries");

    popular_queries_analytics_rule["event_type"] = json!("click");
    create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, true, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Rule event type cannot be changed");

    popular_queries_analytics_rule["event_type"] = json!("search");
    popular_queries_analytics_rule["collection"] = json!("non_existent_collection");
    create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, true, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Rule collection cannot be changed");

    popular_queries_analytics_rule["event_type"] = json!("search");
    popular_queries_analytics_rule["collection"] = json!("products");
    popular_queries_analytics_rule["params"]["destination_collection"] = json!("queries1");
    create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, true, true, true);
    assert!(create_op.ok(), "{}", create_op.error());
    assert_eq!(create_op.get()["name"], "popular_queries_products");
    assert_eq!(create_op.get()["type"], "popular_queries");
    assert_eq!(create_op.get()["collection"], "products");
    assert_eq!(create_op.get()["event_type"], "search");
    assert_eq!(create_op.get()["rule_tag"], "popular_queries");
    assert_eq!(create_op.get()["params"]["destination_collection"], "queries1");

    get_op = analyticsManager.get_rule("popular_queries_products");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get()["name"], "popular_queries_products");
    assert_eq!(get_op.get()["type"], "popular_queries");
    assert_eq!(get_op.get()["collection"], "products");
    assert_eq!(get_op.get()["event_type"], "search");
    assert_eq!(get_op.get()["rule_tag"], "popular_queries");
    assert_eq!(get_op.get()["params"]["destination_collection"], "queries1");
}

#[test]
fn GetRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
        "name": "products",
        "fields": [
          {"name": "company_name", "type": "string" },
          {"name": "num_employees", "type": "int32" },
          {"name": "country", "type": "string", "facet": true },
          {"name": "popularity", "type": "int32", "optional": true}
        ],
        "default_sorting_field": "num_employees"
    }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut queries_schema = parse(
        r#"{
        "name": "queries",
        "fields": [
            {"name": "q", "type": "string"},
            {"name": "count", "type": "int32"}
        ]
    }"#,
    );

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut popular_queries_analytics_rule = parse(
        r#"{
        "name": "popular_queries_products",
        "type": "popular_queries",
        "collection": "products",
        "event_type": "search",
        "rule_tag": "popular_queries",
        "params": {
          "destination_collection": "queries",
          "capture_search_requests": false,
          "limit": 1000
        }
      }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut get_op = analyticsManager.get_rule("popular_queries_products");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get()["name"], "popular_queries_products");
    assert_eq!(get_op.get()["type"], "popular_queries");
    assert_eq!(get_op.get()["collection"], "products");
    assert_eq!(get_op.get()["event_type"], "search");
    assert_eq!(get_op.get()["rule_tag"], "popular_queries");
    assert_eq!(get_op.get()["params"]["destination_collection"], "queries");
}

#[test]
fn GetRules() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
        "name": "products",
        "fields": [
          {"name": "company_name", "type": "string" },
          {"name": "num_employees", "type": "int32" },
          {"name": "country", "type": "string", "facet": true },
          {"name": "popularity", "type": "int32", "optional": true}
        ],
        "default_sorting_field": "num_employees"
    }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut queries_schema = parse(
        r#"{
        "name": "queries",
        "fields": [
            {"name": "q", "type": "string"},
            {"name": "count", "type": "int32"}
        ]
    }"#,
    );

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut popular_queries_analytics_rule = parse(
        r#"{
        "name": "popular_queries_products",
        "type": "popular_queries",
        "collection": "products",
        "event_type": "search",
        "rule_tag": "popular_queries",
        "params": {
          "destination_collection": "queries",
          "capture_search_requests": false,
          "limit": 1000
        }
      }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut get_op = analyticsManager.list_rules("");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get().size(), 1);
    assert_eq!(get_op.get()[0]["name"], "popular_queries_products");
    assert_eq!(get_op.get()[0]["type"], "popular_queries");
    assert_eq!(get_op.get()[0]["collection"], "products");
    assert_eq!(get_op.get()[0]["event_type"], "search");
    assert_eq!(get_op.get()[0]["rule_tag"], "popular_queries");
    assert_eq!(get_op.get()[0]["params"]["destination_collection"], "queries");

    let mut get_op_by_tag = analyticsManager.list_rules("popular_queries");
    assert!(get_op_by_tag.ok(), "{}", get_op_by_tag.error());
    assert_eq!(get_op_by_tag.get().size(), 1);
    assert_eq!(get_op_by_tag.get()[0]["name"], "popular_queries_products");
    assert_eq!(get_op_by_tag.get()[0]["type"], "popular_queries");
    assert_eq!(get_op_by_tag.get()[0]["collection"], "products");
    assert_eq!(get_op_by_tag.get()[0]["event_type"], "search");
    assert_eq!(get_op_by_tag.get()[0]["rule_tag"], "popular_queries");
    assert_eq!(get_op_by_tag.get()[0]["params"]["destination_collection"], "queries");

    let mut get_op_by_tag_and_name = analyticsManager.list_rules("non_existent_tag");
    assert!(get_op_by_tag_and_name.ok(), "{}", get_op_by_tag_and_name.error());
    assert_eq!(get_op_by_tag_and_name.get().size(), 0);
}

#[test]
fn DeleteRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string", "facet": true },
        {"name": "popularity", "type": "int32", "optional": true}
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut queries_schema = parse(
        r#"{
      "name": "queries",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut popular_queries_analytics_rule = parse(
        r#"{
      "name": "popular_queries_products",
      "type": "popular_queries",
      "collection": "products",
      "event_type": "search",
      "rule_tag": "popular_queries",
      "params": {
        "destination_collection": "queries",
        "capture_search_requests": false,
        "limit": 1000
      }
    }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut popular_queries_analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut delete_op = analyticsManager.remove_rule("popular_queries_products");
    assert!(delete_op.ok(), "{}", delete_op.error());

    let mut get_op = analyticsManager.get_rule("popular_queries_products");
    assert!(!get_op.ok());

    let mut list_op = analyticsManager.list_rules("");
    assert!(list_op.ok(), "{}", list_op.error());
    assert_eq!(list_op.get().size(), 0);

    let mut delete_non_existent_op = analyticsManager.remove_rule("non_existent_rule");
    assert!(!delete_non_existent_op.ok());
}

#[test]
fn RuleValidation() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string", "facet": true },
        {"name": "popularity", "type": "int32", "optional": true}
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut queries_schema = parse(
        r#"{
      "name": "queries",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut invalid_destination_collection_popular_queries_rule = parse(
        r#"{
    "name": "counter_products",
    "type": "counter",
    "collection": "products",
    "event_type": "click",
    "rule_tag": "tag1",
    "params": {
      "destination_collection": 1,
      "counter_field": "popularity",
      "weight": 1
    }
  }"#,
    );

    let mut create_op =
        analyticsManager.create_rule(&mut invalid_destination_collection_popular_queries_rule, false, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Destination collection should be a string");

    let mut wrong_destination_collection_popular_queries_rule = parse(
        r#"{
    "name": "popular_queries_products",
    "type": "popular_queries",
    "collection": "products",
    "event_type": "search",
    "rule_tag": "popular_queries",
    "params": {
      "destination_collection": "non_existent_collection",
      "capture_search_requests": false,
      "limit": 1000
    }
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut wrong_destination_collection_popular_queries_rule, false, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Destination collection does not exist");

    let mut collection_not_found_popular_queries_rule = parse(
        r#"{
    "name": "popular_queries_products",
    "type": "popular_queries",
    "collection": "non_existent_collection",
    "event_type": "search",
    "rule_tag": "popular_queries",
    "params": {
      "destination_collection": "queries",
      "capture_search_requests": false,
      "limit": 1000
    }
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut collection_not_found_popular_queries_rule, false, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Collection non_existent_collection does not exist");

    let mut wrong_type_nohits_queries_rule = parse(
        r#"{
    "name": "nohits_queries_products",
    "type": "nohits_queries_wrong_type",
    "collection": "products",
    "event_type": "search",
    "rule_tag": "nohits_queries",
    "params": {
      "destination_collection": "queries"
    }
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut wrong_type_nohits_queries_rule, false, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Event type or type is invalid (or) combination of both is invalid");

    let mut wrong_event_type_counter_rule = parse(
        r#"{
    "name": "product_popularity",
    "type": "counter",
    "collection": "products",
    "event_type": "click_wrong_event_type",
    "rule_tag": "tag2",
    "params": {
      "counter_field": "popularity",
      "weight": 1
    }
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut wrong_event_type_counter_rule, false, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Event type or type is invalid (or) combination of both is invalid");

    let mut wrong_name_log_rule = parse(
        r#"{
    "name": 1,
    "type": "log",
    "collection": "products",
    "event_type": "click",
    "rule_tag": "tag1"
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut wrong_name_log_rule, false, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Name is required when creating an analytics rule");

    let mut no_name_log_rule = parse(
        r#"{
    "name": "",
    "type": "log",
    "collection": "products",
    "event_type": "click"
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut no_name_log_rule, false, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Name is required when creating an analytics rule");

    let mut wrong_event_type_log_rule = parse(
        r#"{
    "name": "product_clicks",
    "type": "log",
    "collection": "products",
    "event_type": "click_wrong_event_type"
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut wrong_event_type_log_rule, false, true, true);
    assert!(!create_op.ok());
    assert_eq!(create_op.code(), 400);
    assert_eq!(create_op.error(), "Event type or type is invalid (or) combination of both is invalid");
}

#[test]
fn PopularQueries() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string", "facet": true },
        {"name": "popularity", "type": "int32", "optional": true}
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut queries_schema = parse(
        r#"{
      "name": "queries",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut doc = json!({});
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    doc["country"] = json!("US");
    doc["popularity"] = json!(10);

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut with_no_capture = parse(
        r#"{
    "name": "with_no_capture",
    "type": "popular_queries",
    "collection": "products",
    "event_type": "search",
    "rule_tag": "popular_queries",
    "params": {
      "destination_collection": "queries",
      "capture_search_requests": false,
      "meta_fields": ["filter_by", "analytics_tag"],
      "limit": 1000
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut with_no_capture, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut missing_user = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "with_no_capture", "data": {"q": "hola"}
  }"#,
        ),
    );
    assert!(!missing_user.ok());
    assert_eq!(missing_user.code(), 400);
    assert_eq!(missing_user.error(), "user_id is required");

    let mut invalid_user = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "with_no_capture", "data": {"q": "hola", "user_id": 42}
  }"#,
        ),
    );
    assert!(!invalid_user.ok());
    assert_eq!(invalid_user.code(), 400);
    assert_eq!(invalid_user.error(), "user_id should be a string");

    let mut add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "with_no_capture",
    "data": {
      "q": "hola",
      "user_id": "user2",
      "analytics_tag": "tag1",
      "filter_by": "country:US"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "with_no_capture",
    "data": {
      "q": "hola",
      "user_id": "user3",
      "analytics_tag": "tag1",
      "filter_by": "country:US"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    let mut future_ts_us = now_micros() + QUERY_FINALIZATION_INTERVAL_MICROS * 2;

    search_analytics.compact_all_user_queries(future_ts_us);

    let mut get_counter_op = search_analytics.get_search_counter_events();
    assert_eq!(get_counter_op.len(), 1);
    assert_eq!(get_counter_op["with_no_capture"].query_counts.len(), 1);
    for &(ref key, value) in get_counter_op["with_no_capture"].query_counts.iter() {
        assert_eq!(key.query, "hola");
        assert_eq!(key.user_id, "user2");
        assert_eq!(key.tag_str, "tag1");
        assert_eq!(key.filter_str, "country:US");
        assert_eq!(value, 2);
    }

    let mut with_capture = parse(
        r#"{
    "name": "with_capture",
    "type": "popular_queries",
    "collection": "products",
    "event_type": "search",
    "rule_tag": "popular_queries",
    "params": {
      "destination_collection": "queries",
      "capture_search_requests": true,
      "meta_fields": ["filter_by", "analytics_tag"],
      "limit": 1000
    }
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut with_capture, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut results_json_str = String::new();
    let mut req_params = params(&[
        (&*("q"), &*("type")),
        (&*("query_by"), &*("company_name")),
        (&*("collection"), &*("products")),
        (&*("x-typesense-user-id"), &*("user2")),
        (&*("analytics_tag"), &*("tag1")),
        (&*("filter_by"), &*("country:US")),
    ]);
    let mut embedded_params = json!({});
    let mut results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    assert_eq!(1 as usize, parse(&results_json_str)["hits"].size());
    req_params.insert(("q").to_string(), ("typesen").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    assert_eq!(1 as usize, parse(&results_json_str)["hits"].size());
    req_params.insert(("q").to_string(), ("typesense").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    assert_eq!(1 as usize, parse(&results_json_str)["hits"].size());

    req_params.insert(("x-typesense-user-id").to_string(), ("user3").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    assert_eq!(1 as usize, parse(&results_json_str)["hits"].size());

    search_analytics.compact_all_user_queries(future_ts_us);

    get_counter_op = search_analytics.get_search_counter_events();
    assert_eq!(get_counter_op.len(), 2);
    assert_eq!(get_counter_op["with_capture"].query_counts.len(), 1);
    for &(ref key, value) in get_counter_op["with_capture"].query_counts.iter() {
        assert_eq!(key.query, "typesense");
        assert_eq!(key.tag_str, "tag1");
        assert_eq!(key.filter_str, "country:US");
        assert_eq!(value, 2);
    }
}

#[test]
fn PopularQueriesCompactionReleasesUserEntries() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut queries_schema = parse(
        r#"{
      "name": "queries",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut doc = json!({});
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    assert!(coll.add(doc.dump()).ok());

    let mut rule = parse(
        r#"{
    "name": "popular_queries_products",
    "type": "popular_queries",
    "collection": "products",
    "event_type": "search",
    "params": {
      "destination_collection": "queries",
      "limit": 1000
    }
  }"#,
    );

    assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());

    let mut results_json_str = String::new();
    let mut embedded_params = json!({});
    let mut req_params =
        params(&[(&*("q"), &*("typesense")), (&*("query_by"), &*("company_name")), (&*("collection"), &*("products"))]);

    for user_id in ["user1", "user2", "user3"].iter() {
        req_params.insert(("x-typesense-user-id").to_string(), user_id.to_string());
        assert!(env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str).ok());
        assert_eq!(1 as usize, parse(&results_json_str)["hits"].size());
    }

    assert_eq!(3, search_analytics.get_popular_prefix_queries_user_count());

    let mut future_ts_us = now_micros() + QUERY_FINALIZATION_INTERVAL_MICROS * 2;

    search_analytics.compact_all_user_queries(future_ts_us);

    let mut counter_events = search_analytics.get_search_counter_events();
    assert_eq!(1 as usize, counter_events["popular_queries_products"].query_counts.len());
    assert_eq!(3, counter_events["popular_queries_products"].query_counts[0].1);
    assert_eq!(0, search_analytics.get_popular_prefix_queries_size());
    assert_eq!(0, search_analytics.get_popular_prefix_queries_user_count());

    // events still buffered when the rule is deleted can never be consolidated and must be released too
    for user_id in ["user4", "user5"].iter() {
        req_params.insert(("x-typesense-user-id").to_string(), user_id.to_string());
        assert!(env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str).ok());
    }

    assert_eq!(2, search_analytics.get_popular_prefix_queries_user_count());
    assert!(analyticsManager.remove_rule("popular_queries_products").ok());

    search_analytics.compact_all_user_queries(future_ts_us);

    assert_eq!(0, search_analytics.get_popular_prefix_queries_size());
    assert_eq!(0, search_analytics.get_popular_prefix_queries_user_count());
}

#[test]
fn NoHitsQueriesCompactionReleasesUserEntries() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut queries_schema = parse(
        r#"{
      "name": "queries",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut doc = json!({});
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    assert!(coll.add(doc.dump()).ok());

    let mut rule = parse(
        r#"{
    "name": "nohits_queries_products",
    "type": "nohits_queries",
    "collection": "products",
    "event_type": "search",
    "params": {
      "destination_collection": "queries",
      "limit": 1000
    }
  }"#,
    );

    assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());

    let mut results_json_str = String::new();
    let mut embedded_params = json!({});
    let mut req_params =
        params(&[(&*("q"), &*("zzzz")), (&*("query_by"), &*("company_name")), (&*("collection"), &*("products"))]);

    for user_id in ["user1", "user2", "user3"].iter() {
        req_params.insert(("x-typesense-user-id").to_string(), user_id.to_string());
        assert!(env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str).ok());
        assert_eq!(0 as usize, parse(&results_json_str)["hits"].size());
    }

    assert_eq!(3, search_analytics.get_nohits_prefix_queries_user_count());

    let mut future_ts_us = now_micros() + QUERY_FINALIZATION_INTERVAL_MICROS * 2;

    search_analytics.compact_all_user_queries(future_ts_us);

    let mut counter_events = search_analytics.get_search_counter_events();
    assert_eq!(1 as usize, counter_events["nohits_queries_products"].query_counts.len());
    assert_eq!(3, counter_events["nohits_queries_products"].query_counts[0].1);
    assert_eq!(0, search_analytics.get_nohits_prefix_queries_size());
    assert_eq!(0, search_analytics.get_nohits_prefix_queries_user_count());
}

#[test]
fn QueryLogCompactionReleasesUserEntries() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut doc = json!({});
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    assert!(coll.add(doc.dump()).ok());

    let mut rule = parse(
        r#"{
    "name": "log_queries_products",
    "type": "log",
    "collection": "products",
    "event_type": "search",
    "params": {
      "destination_collection": "ignored",
      "capture_search_requests": true
    }
  }"#,
    );

    assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());

    let mut results_json_str = String::new();
    let mut embedded_params = json!({});
    let mut req_params =
        params(&[(&*("q"), &*("typesense")), (&*("query_by"), &*("company_name")), (&*("collection"), &*("products"))]);

    for user_id in ["user1", "user2", "user3"].iter() {
        req_params.insert(("x-typesense-user-id").to_string(), user_id.to_string());
        assert!(env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str).ok());
    }

    assert_eq!(3, search_analytics.get_log_prefix_queries_user_count());

    let mut future_ts_us = now_micros() + QUERY_FINALIZATION_INTERVAL_MICROS * 2;

    search_analytics.compact_all_user_queries(future_ts_us);

    assert_eq!(3 as usize, search_analytics.get_search_log_events()["log_queries_products"].size());
    assert_eq!(0, search_analytics.get_log_prefix_queries_size());
    assert_eq!(0, search_analytics.get_log_prefix_queries_user_count());
}

#[test]
fn MetaFieldsGenerateUniqueIDs() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products_meta_id",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut queries_schema = parse(
        r#"{
      "name": "queries_meta_id",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "analytics_tag", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut rule = parse(
        r#"{
    "name": "unique_id_meta_tag_rule",
    "type": "popular_queries",
    "collection": "products_meta_id",
    "event_type": "search",
    "params": {
      "destination_collection": "queries_meta_id",
      "capture_search_requests": false,
      "meta_fields": ["analytics_tag"],
      "limit": 100
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "unique_id_meta_tag_rule",
    "data": {
      "q": "black",
      "user_id": "user1",
      "analytics_tag": "tag1"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "unique_id_meta_tag_rule",
    "data": {
      "q": "black",
      "user_id": "user2",
      "analytics_tag": "tag2"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    let mut get_counter_op = search_analytics.get_search_counter_events();
    assert_eq!(get_counter_op.len(), 1);
    assert_eq!(get_counter_op["unique_id_meta_tag_rule"].query_counts.len(), 2);

    let mut docs = String::new();
    get_counter_op["unique_id_meta_tag_rule"].serialize_as_docs(&mut docs);

    let mut ids: std::collections::HashSet<String> = Default::default();
    for line in split_lines(docs).iter() {
        if line.is_empty() {
            continue;
        }
        let mut doc = parse(&line);
        ids.insert(doc["id"].s());
        assert_eq!(doc["q"].s(), "black");
        assert!(doc.contains("analytics_tag"));
        assert!(!doc.contains("filter_by"));
    }
    assert_eq!(ids.len(), 2);
}

#[test]
fn MetaFieldsGenerateUniqueIDsWithFilterAndTag() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products_meta_id_filter",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut queries_schema = parse(
        r#"{
      "name": "queries_meta_id_filter",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "filter_by", "type": "string"},
          {"name": "analytics_tag", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut rule = parse(
        r#"{
    "name": "unique_id_filter_tag_rule",
    "type": "popular_queries",
    "collection": "products_meta_id_filter",
    "event_type": "search",
    "params": {
      "destination_collection": "queries_meta_id_filter",
      "capture_search_requests": false,
      "meta_fields": ["filter_by", "analytics_tag"],
      "limit": 100
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "unique_id_filter_tag_rule",
    "data": {
      "q": "black",
      "user_id": "user1",
      "filter_by": "size:>30",
      "analytics_tag": "tag1"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "unique_id_filter_tag_rule",
    "data": {
      "q": "black",
      "user_id": "user2",
      "filter_by": "size:>30",
      "analytics_tag": "tag2"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "unique_id_filter_tag_rule",
    "data": {
      "q": "black",
      "user_id": "user3",
      "filter_by": "size:>40",
      "analytics_tag": "tag1"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    let mut get_counter_op = search_analytics.get_search_counter_events();
    assert_eq!(get_counter_op.len(), 1);
    assert_eq!(get_counter_op["unique_id_filter_tag_rule"].query_counts.len(), 3);

    let mut docs = String::new();
    get_counter_op["unique_id_filter_tag_rule"].serialize_as_docs(&mut docs);

    let mut ids: std::collections::HashSet<String> = Default::default();
    for line in split_lines(docs).iter() {
        if line.is_empty() {
            continue;
        }
        let mut doc = parse(&line);
        ids.insert(doc["id"].s());
        assert_eq!(doc["q"].s(), "black");
        assert!(doc.contains("filter_by"));
        assert!(doc.contains("analytics_tag"));
    }
    assert_eq!(ids.len(), 3);
}

#[test]
fn NoHitsQueries() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string", "facet": true },
        {"name": "popularity", "type": "int32", "optional": true}
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut queries_schema = parse(
        r#"{
      "name": "queries",
      "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
      ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut queries_coll_create_op = env.create_collection_json(queries_schema.clone());
    assert!(queries_coll_create_op.ok(), "{}", queries_coll_create_op.error());

    let mut doc = json!({});
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    doc["country"] = json!("US");
    doc["popularity"] = json!(10);

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut with_no_capture = parse(
        r#"{
    "name": "with_no_capture_nohits",
    "type": "nohits_queries",
    "collection": "products",
    "event_type": "search",
    "params": {
      "destination_collection": "queries",
      "capture_search_requests": false,
      "meta_fields": ["filter_by", "analytics_tag"],
      "limit": 1000
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut with_no_capture, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "with_no_capture_nohits",
    "data": {
      "q": "nomatch",
      "user_id": "user2",
      "analytics_tag": "tag1",
      "filter_by": "country:US"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "with_no_capture_nohits",
    "data": {
      "q": "nomatch",
      "user_id": "user3",
      "analytics_tag": "tag1",
      "filter_by": "country:US"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    let mut future_ts_us = now_micros() + QUERY_FINALIZATION_INTERVAL_MICROS * 2;

    search_analytics.compact_all_user_queries(future_ts_us);

    let mut get_counter_op = search_analytics.get_search_counter_events();
    assert_eq!(get_counter_op.len(), 1);
    assert_eq!(get_counter_op["with_no_capture_nohits"].query_counts.len(), 1);
    for &(ref key, value) in get_counter_op["with_no_capture_nohits"].query_counts.iter() {
        assert_eq!(key.query, "nomatch");
        assert_eq!(key.user_id, "user2");
        assert_eq!(key.tag_str, "tag1");
        assert_eq!(key.filter_str, "country:US");
        assert_eq!(value, 2);
    }

    let mut with_capture = parse(
        r#"{
    "name": "with_capture_nohits",
    "type": "nohits_queries",
    "collection": "products",
    "event_type": "search",
    "params": {
      "destination_collection": "queries",
      "capture_search_requests": true,
      "meta_fields": ["filter_by", "analytics_tag"],
      "limit": 1000
    }
  }"#,
    );

    create_op = analyticsManager.create_rule(&mut with_capture, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut results_json_str = String::new();
    let mut req_params = params(&[
        (&*("q"), &*("non")),
        (&*("query_by"), &*("company_name")),
        (&*("collection"), &*("products")),
        (&*("x-typesense-user-id"), &*("user2")),
        (&*("analytics_tag"), &*("tag1")),
        (&*("filter_by"), &*("country:US")),
    ]);
    let mut embedded_params = json!({});
    let mut results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    assert_eq!(0 as usize, parse(&results_json_str)["hits"].size());
    req_params.insert(("q").to_string(), ("nonex").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    assert_eq!(0 as usize, parse(&results_json_str)["hits"].size());
    req_params.insert(("q").to_string(), ("nonexistent").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    assert_eq!(0 as usize, parse(&results_json_str)["hits"].size());

    req_params.insert(("x-typesense-user-id").to_string(), ("user3").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    assert_eq!(0 as usize, parse(&results_json_str)["hits"].size());

    search_analytics.compact_all_user_queries(future_ts_us);

    get_counter_op = search_analytics.get_search_counter_events();
    assert_eq!(get_counter_op.len(), 2);
    assert_eq!(get_counter_op["with_capture_nohits"].query_counts.len(), 1);
    for &(ref key, value) in get_counter_op["with_capture_nohits"].query_counts.iter() {
        assert_eq!(key.query, "nonexistent");
        assert_eq!(key.tag_str, "tag1");
        assert_eq!(key.filter_str, "country:US");
        assert_eq!(value, 2);
    }
}

#[test]
fn MigrateOldPopularQueriesRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
        "name": "products",
        "fields": [
          {"name": "company_name", "type": "string" },
          {"name": "num_employees", "type": "int32" },
          {"name": "country", "type": "string", "facet": true },
          {"name": "popularity", "type": "int32", "optional": true}
        ],
        "default_sorting_field": "num_employees"
    }"#,
    );
    assert!(env.create_collection_json(products_schema.clone()).ok());

    let mut pq_schema = parse(
        r#"{
        "name": "product_queries",
        "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(pq_schema.clone()).ok());

    let mut old_rule = parse(
        r#"{
    "name": "product_queries_aggregation",
    "type": "popular_queries",
    "params": {
      "source": { "collections": ["products"] },
      "destination": { "collection": "product_queries" },
      "expand_query": false,
      "limit": 1000
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_old_rule(old_rule);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut get_op = analyticsManager.get_rule("product_queries_aggregation");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get()["name"], "product_queries_aggregation");
    assert_eq!(get_op.get()["type"], "popular_queries");
    assert_eq!(get_op.get()["collection"], "products");
    assert_eq!(get_op.get()["event_type"], "search");
    assert_eq!(get_op.get()["rule_tag"], "product_queries_aggregation");
    assert_eq!(get_op.get()["params"]["destination_collection"], "product_queries");
    assert_eq!(get_op.get()["params"]["limit"], 1000);
    assert_eq!(get_op.get()["params"]["expand_query"], false);
    assert_eq!(get_op.get()["params"]["capture_search_requests"], true);
}

#[test]
fn MigrateOldPopularQueriesEventRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
        "name": "products",
        "fields": [
          {"name": "company_name", "type": "string" },
          {"name": "num_employees", "type": "int32" },
          {"name": "country", "type": "string", "facet": true },
          {"name": "popularity", "type": "int32", "optional": true}
        ],
        "default_sorting_field": "num_employees"
    }"#,
    );
    assert!(env.create_collection_json(products_schema.clone()).ok());

    let mut pq_schema = parse(
        r#"{
        "name": "product_queries",
        "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(pq_schema.clone()).ok());

    let mut old_rule = parse(
        r#"{
    "name": "product_queries_aggregation",
    "type": "popular_queries",
    "params": {
      "source": {
        "collections": ["products"],
        "enable_auto_aggregation": false,
        "events": [{"type": "search", "name": "products_search_event"}]
      },
      "destination": { "collection": "product_queries" },
      "limit": 1000
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_old_rule(old_rule);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut get_op = analyticsManager.get_rule("products_search_event");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get()["name"], "products_search_event");
    assert_eq!(get_op.get()["type"], "popular_queries");
    assert_eq!(get_op.get()["collection"], "products");
    assert_eq!(get_op.get()["event_type"], "search");
    assert_eq!(get_op.get()["rule_tag"], "product_queries_aggregation");
    assert_eq!(get_op.get()["params"]["destination_collection"], "product_queries");
    assert_eq!(get_op.get()["params"]["limit"], 1000);
    assert_eq!(get_op.get()["params"]["capture_search_requests"], false);
}

#[test]
fn MigrateOldNoHitsQueriesRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
        "name": "products",
        "fields": [
          {"name": "company_name", "type": "string" },
          {"name": "num_employees", "type": "int32" },
          {"name": "country", "type": "string", "facet": true },
          {"name": "popularity", "type": "int32", "optional": true}
        ],
        "default_sorting_field": "num_employees"
    }"#,
    );
    assert!(env.create_collection_json(products_schema.clone()).ok());

    let mut nh_schema = parse(
        r#"{
        "name": "no_hits_queries",
        "fields": [
          {"name": "q", "type": "string"},
          {"name": "count", "type": "int32"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(nh_schema.clone()).ok());

    let mut old_rule = parse(
        r#"{
    "name": "product_no_hits",
    "type": "nohits_queries",
    "params": {
      "source": { "collections": ["products"] },
      "destination": { "collection": "no_hits_queries" },
      "limit": 1000
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_old_rule(old_rule);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut get_op = analyticsManager.get_rule("product_no_hits");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get()["name"], "product_no_hits");
    assert_eq!(get_op.get()["type"], "nohits_queries");
    assert_eq!(get_op.get()["collection"], "products");
    assert_eq!(get_op.get()["event_type"], "search");
    assert_eq!(get_op.get()["rule_tag"], "product_no_hits");
    assert_eq!(get_op.get()["params"]["destination_collection"], "no_hits_queries");
    assert_eq!(get_op.get()["params"]["limit"], 1000);
}

#[test]
fn MigrateOldCounterRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
        "name": "products",
        "fields": [
          {"name": "company_name", "type": "string" },
          {"name": "num_employees", "type": "int32" },
          {"name": "country", "type": "string", "facet": true },
          {"name": "popularity", "type": "int32", "optional": true}
        ],
        "default_sorting_field": "num_employees"
    }"#,
    );
    assert!(env.create_collection_json(products_schema.clone()).ok());

    let mut old_rule = parse(
        r#"{
    "name": "product_clicks",
    "type": "counter",
    "params": {
      "source": {
        "collections": ["products"],
        "events": [{"type": "click", "weight": 1, "name": "products_click_event"}]
      },
      "destination": {
        "collection": "products",
        "counter_field": "popularity"
      }
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_old_rule(old_rule);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut get_op = analyticsManager.get_rule("products_click_event");
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(get_op.get()["name"], "products_click_event");
    assert_eq!(get_op.get()["type"], "counter");
    assert_eq!(get_op.get()["collection"], "products");
    assert_eq!(get_op.get()["event_type"], "click");
    assert_eq!(get_op.get()["rule_tag"], "product_clicks");
    assert_eq!(get_op.get()["params"]["destination_collection"], "products");
    assert_eq!(get_op.get()["params"]["counter_field"], "popularity");
    assert_eq!(get_op.get()["params"]["weight"], 1);

    let mut missing_op = analyticsManager.get_rule("product_clicks");
    assert!(!missing_op.ok());
}

#[test]
fn DocCounterEvents() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string" },
        {"name": "popularity", "type": "int32" }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut doc = json!({});
    doc["id"] = json!("1");
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    doc["country"] = json!("US");
    doc["popularity"] = json!(5);
    assert!(coll.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["num_employees"] = json!(20);
    doc["popularity"] = json!(8);
    assert!(coll.add(doc.dump()).ok());

    let mut counter_rule = parse(
        r#"{
    "name": "product_popularity",
    "type": "counter",
    "collection": "products",
    "event_type": "click",
    "params": {
      "counter_field": "popularity",
      "weight": 2
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut counter_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut missing_user = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "product_popularity", "data": {"doc_id": "2"}
  }"#,
        ),
    );
    assert!(missing_user.ok(), "{}", missing_user.error());

    let mut add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "product_popularity",
    "data": {
      "doc_id": "1",
      "user_id": "user1"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "product_popularity",
    "data": {
      "doc_ids": ["1", "2"],
      "user_id": "user2"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    let mut events = doc_analytics.get_doc_counter_events();
    assert_eq!(events.len(), 1);
    assert!(events.contains_key("product_popularity"));
    let mut counter = events["product_popularity"].clone();
    assert_eq!(counter.counter_field, "popularity");
    assert_eq!(counter.destination_collection, "products");
    assert_eq!(counter.docid_counts.size(), 2);
    assert_eq!(counter.docid_counts["1"], 4);
    assert_eq!(counter.docid_counts["2"], 4);

    {
        let mut invalid = analyticsManager.add_external_event(
            "127.0.0.1",
            parse(
                r#"{
      "name": "product_popularity", "data": {"doc_ids": ["1", 2]}
    }"#,
            ),
        );
        assert!(!invalid.ok());
        assert_eq!(invalid.code(), 400);
        assert_eq!(invalid.error(), "doc_ids should contain only strings");
    }
}

#[test]
fn SearchWithNoRule() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string", "facet": true },
        {"name": "popularity", "type": "int32", "optional": true}
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut doc = json!({});
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    doc["country"] = json!("US");
    doc["popularity"] = json!(10);

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut req_params = params(&[
        (&*("q"), &*("type")),
        (&*("query_by"), &*("company_name")),
        (&*("collection"), &*("products")),
        (&*("x-typesense-user-id"), &*("user2")),
        (&*("analytics_tag"), &*("tag1")),
        (&*("filter_by"), &*("country:US")),
    ]);
    let mut embedded_params = json!({});
    let mut results_json_str = String::new();
    let mut results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
}

#[test]
fn QueryLogEventsGetInMemory() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string", "facet": true }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut log_rule = parse(
        r#"{
    "name": "log_queries",
    "type": "log",
    "collection": "products",
    "event_type": "search",
    "rule_tag": "log_queries",
    "params": {
      "capture_search_requests": false,
      "meta_fields": ["filter_by", "analytics_tag"]
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut log_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut missing_user = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "log_queries", "data": {"q": "alpha"}
  }"#,
        ),
    );
    assert!(!missing_user.ok());
    assert_eq!(missing_user.code(), 400);
    assert_eq!(missing_user.error(), "user_id is required");

    let mut add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "log_queries",
    "data": {
      "q": "alpha",
      "user_id": "user2",
      "analytics_tag": "tag1",
      "filter_by": "country:US"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "log_queries",
    "data": {
      "q": "beta",
      "user_id": "user2",
      "analytics_tag": "tag1",
      "filter_by": "country:CA"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "log_queries",
    "data": {
      "q": "gamma",
      "user_id": "user3",
      "analytics_tag": "tag2",
      "filter_by": "country:US"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    let mut get_events_op = analyticsManager.get_events("user2", "log_queries", 10);
    assert!(get_events_op.ok(), "{}", get_events_op.error());
    let mut events = get_events_op.get()["events"].clone();
    assert_eq!(events.size(), 2);

    assert_eq!(events[0]["name"], "log_queries");
    assert_eq!(events[0]["event_type"], "search");
    assert_eq!(events[0]["collection"], "products");
    assert_eq!(events[0]["user_id"], "user2");
    assert_eq!(events[0]["query"], "beta");
    assert_eq!(events[0]["filter_by"], "country:CA");
    assert_eq!(events[0]["analytics_tag"], "tag1");

    assert_eq!(events[1]["name"], "log_queries");
    assert_eq!(events[1]["event_type"], "search");
    assert_eq!(events[1]["collection"], "products");
    assert_eq!(events[1]["user_id"], "user2");
    assert_eq!(events[1]["query"], "alpha");
    assert_eq!(events[1]["filter_by"], "country:US");
    assert_eq!(events[1]["analytics_tag"], "tag1");

    let mut float_timestamp = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "log_queries", "data": {"q": "gamma", "user_id": "user4", "timestamp": 123.5}
  }"#,
        ),
    );
    assert!(float_timestamp.ok(), "{}", float_timestamp.error());

    {
        let mut invalid = analyticsManager.add_external_event(
            "127.0.0.1",
            parse(
                r#"{
      "name": "log_queries", "data": {"q": "gamma", "user_id": "user4", "timestamp": "invalid"}
    }"#,
            ),
        );
        assert!(!invalid.ok());
        assert_eq!(invalid.code(), 400);
        assert_eq!(invalid.error(), "'timestamp' should be a number");
    }
}

#[test]
fn DocLogEventsGetInMemory() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "id", "type": "string" },
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut doc = json!({});
    doc["id"] = json!("1");
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    assert!(coll.add(doc.dump()).ok());
    doc["id"] = json!("2");
    doc["num_employees"] = json!(20);
    assert!(coll.add(doc.dump()).ok());

    let mut log_rule = parse(
        r#"{
    "name": "doc_click_logs",
    "type": "log",
    "collection": "products",
    "event_type": "click",
    "rule_tag": "doc_logs"
  }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut log_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "doc_click_logs",
    "data": {
      "user_id": "user2",
      "doc_id": "1",
      "query": "type"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "doc_click_logs",
    "data": {
      "user_id": "user2",
      "doc_ids": ["1", "2"],
      "query": "typesense"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    // Another user's event should not appear when fetching for user2
    add_event_op = analyticsManager.add_external_event(
        "127.0.0.1",
        parse(
            r#"{
    "name": "doc_click_logs",
    "data": {
      "user_id": "user3",
      "doc_id": "2",
      "query": "typesense"
    }
  }"#,
        ),
    );
    assert!(add_event_op.ok(), "{}", add_event_op.error());

    let mut get_events_op = analyticsManager.get_events("user2", "doc_click_logs", 10);
    assert!(get_events_op.ok(), "{}", get_events_op.error());
    let mut events = get_events_op.get()["events"].clone();
    assert_eq!(events.size(), 2);

    // Reverse chronological order: multi-doc event first
    assert_eq!(events[0]["name"], "doc_click_logs");
    assert_eq!(events[0]["event_type"], "click");
    assert_eq!(events[0]["collection"], "products");
    assert_eq!(events[0]["user_id"], "user2");
    assert_eq!(events[0]["query"], "typesense");
    assert!(events[0].contains("doc_ids"));
    assert_eq!(events[0]["doc_ids"].size(), 2);

    assert_eq!(events[1]["name"], "doc_click_logs");
    assert_eq!(events[1]["event_type"], "click");
    assert_eq!(events[1]["collection"], "products");
    assert_eq!(events[1]["user_id"], "user2");
    assert_eq!(events[1]["query"], "type");
    assert!(events[1].contains("doc_id"));
    assert_eq!(events[1]["doc_id"], "1");

    {
        let mut missing_user = analyticsManager.add_external_event(
            "127.0.0.1",
            parse(
                r#"{
      "name": "doc_click_logs", "data": {"doc_id": "1"}
    }"#,
            ),
        );
        assert!(!missing_user.ok());
        assert_eq!(missing_user.code(), 400);
        assert_eq!(missing_user.error(), "user_id is required");
    }

    {
        let mut invalid = analyticsManager.add_external_event(
            "127.0.0.1",
            parse(
                r#"{
      "name": "doc_click_logs", "data": {"user_id": "user2", "doc_ids": ["1", 2]}
    }"#,
            ),
        );
        assert!(!invalid.ok());
        assert_eq!(invalid.code(), 400);
        assert_eq!(invalid.error(), "doc_ids should contain only strings");
    }
}

#[test]
fn QueryLogEventsWithCaptureGetInMemory() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    let doc_analytics = DocAnalytics(&env);
    let analytics_minute_rate_limit = 5u32;

    let mut products_schema = parse(
        r#"{
      "name": "products",
      "fields": [
        {"name": "company_name", "type": "string" },
        {"name": "num_employees", "type": "int32" },
        {"name": "country", "type": "string", "facet": true }
      ],
      "default_sorting_field": "num_employees"
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(products_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll = coll_create_op.get();

    let mut doc = json!({});
    doc["company_name"] = json!("Typesense");
    doc["num_employees"] = json!(10);
    doc["country"] = json!("US");
    assert!(coll.add(doc.dump()).ok());

    let mut log_rule = parse(
        r#"{
    "name": "log_with_capture",
    "type": "log",
    "collection": "products",
    "event_type": "search",
    "rule_tag": "log_queries",
    "params": {
      "destination_collection": "ignored",
      "capture_search_requests": true,
      "meta_fields": ["filter_by", "analytics_tag"]
    }
  }"#,
    );

    let mut create_op = analyticsManager.create_rule(&mut log_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut results_json_str = String::new();
    let mut req_params = params(&[
        (&*("q"), &*("type")),
        (&*("query_by"), &*("company_name")),
        (&*("collection"), &*("products")),
        (&*("x-typesense-user-id"), &*("user2")),
        (&*("analytics_tag"), &*("tag1")),
        (&*("filter_by"), &*("country:US")),
    ]);
    let mut embedded_params = json!({});
    let mut results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    req_params.insert(("q").to_string(), ("typesen").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());
    req_params.insert(("q").to_string(), ("typesense").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());

    // Another user
    req_params.insert(("x-typesense-user-id").to_string(), ("user3").into());
    req_params.insert(("analytics_tag").to_string(), ("tag2").into());
    req_params.insert(("q").to_string(), ("hello").into());
    results = env.do_search_into(&mut req_params, &embedded_params, &mut results_json_str);
    assert!(results.ok(), "{}", results.error());

    let mut future_ts_us = now_micros() + QUERY_FINALIZATION_INTERVAL_MICROS * 2;
    search_analytics.compact_all_user_queries(future_ts_us);

    let mut get_events_op = analyticsManager.get_events("user2", "log_with_capture", 10);
    assert!(get_events_op.ok(), "{}", get_events_op.error());
    let mut events = get_events_op.get()["events"].clone();
    assert_eq!(events.size(), 1);
    assert_eq!(events[0]["name"], "log_with_capture");
    assert_eq!(events[0]["event_type"], "search");
    assert_eq!(events[0]["collection"], "products");
    assert_eq!(events[0]["user_id"], "user2");
    assert_eq!(events[0]["query"], "typesense");
    assert_eq!(events[0]["filter_by"], "country:US");
    assert_eq!(events[0]["analytics_tag"], "tag1");
}

#[test]
fn UninitializedAnalyticsStore() {
    // when the analytics store is not initialized, get_events returns no events
    let env = Env::new();
    setup(&env);
    env.analytics().init(None, 5);
    env.analytics().set_rate_limit_enabled(false);
    let analyticsManager = AnalyticsManager(&env);
    assert!(
        env.create_collection_json(parse(r#"{"name": "products", "fields": [{"name": "name", "type": "string"}]}"#))
            .ok()
    );
    assert!(env.create_collection_json(parse(r#"{"name": "products_queries", "fields": [{"name": "q", "type": "string"}, {"name": "count", "type": "int32"}]}"#)).ok());
    let mut rule = parse(
        r#"{
        "name": "product_queries_aggregation", "type": "popular_queries", "collection": "products",
        "event_type": "search", "rule_tag": "popular_queries",
        "params": {"destination_collection": "products_queries", "capture_search_requests": false, "limit": 1000}
    }"#,
    );
    assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());
    let add_event_op = analyticsManager.add_external_event("127.0.0.1", parse(r#"{
        "name": "product_queries_aggregation", "event_type": "search", "data": {"q": "running shoes", "user_id": "1234"}}"#));
    assert!(add_event_op.ok());
    let get_events_op = analyticsManager.get_events("1234", "product_queries_aggregation", 10);
    assert!(get_events_op.ok());
    assert!(get_events_op.get()["events"].as_array().unwrap().is_empty());
}

#[test]
fn DocumentLogValidationAndCustomMetadata() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let doc_analytics = DocAnalytics(&env);
    assert!(
        env.create_collection_json(parse(r#"{"name":"products","fields":[{"name":"title","type":"string"}]}"#)).ok()
    );
    for kind in ["click", "conversion", "visit", "custom"] {
        let mut rule = json!({"name": kind, "type": "log", "collection": "products", "event_type": kind});
        assert!(analyticsManager.create_rule(&mut rule, false, true, true).ok());
        for query in [json!(5), json!(null), json!(false), json!([]), json!({})] {
            let op = analyticsManager.add_external_event(
                "127.0.0.1",
                json!({"name": kind, "data": {"doc_id": "1", "user_id": "u", "query": query}}),
            );
            assert!(!op.ok());
            assert_eq!(op.code(), 400);
            assert_eq!(op.error(), "query should be a string");
        }
        assert!(doc_analytics.get_doc_log_events()[kind].is_empty());
    }
    for value in [json!(3), json!(null), json!(false), json!([]), json!({})] {
        let op = analyticsManager.add_external_event(
            "127.0.0.1",
            json!({"name": "custom", "data": {"doc_id": "1", "user_id": "u", "qty": value}}),
        );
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

#[test]
fn AnalyticsEventRetrievalLimitValidation() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    assert!(
        env.create_collection_json(parse(r#"{"name":"products","fields":[{"name":"title","type":"string"}]}"#)).ok()
    );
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

#[test]
fn EventJsonNumericOverflowReturnsBadRequest() {
    let env = Env::new();
    setup(&env);
    for body in [
        r#"{"name":"logs","data":{"timestamp":1e400}}"#,
        r#"{"name":"logs","data":{"timestamp":-1e400}}"#,
        r#"{"name":"#,
    ] {
        let (status, res) = post_create_event(&env, body);
        assert_eq!(status, 400);
        assert_eq!(res["message"], "Bad JSON.");
    }
}

#[test]
fn SearchTimestampRangeValidation() {
    let env = Env::new();
    setup(&env);
    let analyticsManager = AnalyticsManager(&env);
    let search_analytics = SearchAnalytics(&env);
    assert!(
        env.create_collection_json(parse(
            r#"{"name":"products","fields":[{"name":"q","type":"string"},{"name":"count","type":"int32"}]}"#
        ))
        .ok()
    );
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
            let op = analyticsManager.add_external_event(
                "127.0.0.1",
                json!({"name": kind, "data": {"q": ts, "user_id": "u", "timestamp": value}}),
            );
            assert!(op.ok(), "{ts}");
            if kind == "log" {
                let expected = value.as_u64().unwrap_or_else(|| value.as_f64().unwrap() as u64);
                assert_eq!(search_analytics.get_search_log_events()[kind].last().unwrap().timestamp, expected);
            }
        }
    }
}
