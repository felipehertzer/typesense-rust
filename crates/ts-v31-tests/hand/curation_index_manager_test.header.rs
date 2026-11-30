//! v31 `test/curation_index_manager_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// v31 `contains_set_name`: a set named `name` in `get_all_curation_indices_json()`.
fn contains_set_name(sets_json: impl std::borrow::Borrow<Value>, name: &str) -> bool {
    sets_json.borrow().as_array().is_some_and(|a| a.iter().any(|item| item.get("name").and_then(Value::as_str) == Some(name)))
}
