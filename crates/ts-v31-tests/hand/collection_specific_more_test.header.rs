//! v31 `test/collection_specific_more_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// v31 `find_doc_by_id`: the hit whose document has `doc_id`, or null.
fn find_doc_by_id(results: impl std::borrow::Borrow<Value>, doc_id: &str) -> Value {
    let results = results.borrow();
    results["hits"].as_array().and_then(|hits| hits.iter().find(|h| h["document"]["id"] == doc_id).cloned()).unwrap_or(Value::Null)
}
