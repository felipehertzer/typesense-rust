//! v31 `test/personalization_model_manager_test.cpp`, ported (see `src/lib.rs`): the manager is
//! `env.personalization_manager()`, the tyrec archive is `get_onnx_model_archive()`.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// The fixture's `SetUp`: the `companies` collection; one personalization test at a time.
fn setup(env: &Env) -> std::sync::MutexGuard<'static, ()> {
    let serial = personalization_test_lock();
    env.use_fresh_model_dir();
    let op = env.create_collection_json(json!({"name": "companies", "fields": [{"name": "name", "type": "string"}]}));
    assert!(op.ok(), "{}", op.error());
    serial
}

/// The fixture's `create_valid_model(id)`.
fn create_valid_model(id: &str) -> Value {
    json!({"id": id, "name": "ts/tyrec-1", "type": "recommendation", "collection": "companies"})
}
