//! v31 `test/collection_vector_search_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, dead_code, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_server::routes::H;
use ts_v31_tests::*;
use ts_v31_tests::http_api::*;
use ts_v31_tests::handlers;

handlers! {
    post_multi_search => H::MultiSearch,
}

/// `CollectionVectorTest::setupCollection`: the `conversation_store` collection the fixture creates.
fn setup(env: &Env) {
    env.create_collection_json(json!({
        "name": "conversation_store",
        "fields": [
            {"name": "conversation_id", "type": "string"},
            {"name": "role", "type": "string", "index": false},
            {"name": "message", "type": "string", "index": false},
            {"name": "timestamp", "type": "int32", "sort": true},
            {"name": "model_id", "type": "string"}
        ]
    }));
}
