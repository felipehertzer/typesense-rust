//! v31 `test/analytics_manager_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use std::collections::{BTreeMap, HashMap};
use ts_engine::analytics as an;
use ts_v31_tests::*;
use ts_v31_tests::analytics_api::*;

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
                (k, doc_counter_event_t { counter_field: c.counter_field, docid_counts: c.docid_counts, destination_collection: c.destination_collection })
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
