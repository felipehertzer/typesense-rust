//! v31 `test/stopwords_manager_test.cpp`, ported (see `src/lib.rs`): v31's handlers are the Rust server's routes.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, dead_code, clippy::all)]

use ts_server::routes::H;
use ts_v31_tests::*;
use ts_v31_tests::http_api::*;
use ts_v31_tests::handlers;

handlers! {
    put_upsert_stopword => H::UpsertStopword,
    del_stopword => H::DeleteStopword,
}
