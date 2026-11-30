//! v31 `test/housekeeper_test.cpp`, ported (see `src/lib.rs`): v31's in-flight query log (`HouseKeeper::add_req`
//! and its logs) is the server's `ts_server::inflight`.

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use std::collections::BTreeMap;
use ts_server::inflight::{InFlight, MAX_QUERY_LOG_BODY_SIZE, query_log};

/// The fixture's `make_req(start_ts, q)`: its parameters and body.
fn make_req(q: &str) -> (BTreeMap<String, String>, String) {
    let params = BTreeMap::from([("collection".to_string(), "products".to_string()), ("q".to_string(), q.to_string())]);
    (params, r#"{"searches":[{"collection":"products","q":"*","per_page":250}]}"#.to_string())
}
