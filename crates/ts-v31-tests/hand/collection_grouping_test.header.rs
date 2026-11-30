//! v31 `test/collection_grouping_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// `CollectionGroupingTest::setupCollection`: `coll_group` (title, brand facet optional, size int32 facet, colors
/// string[] facet, rating float facet; sorted by rating) with `test/group_documents.jsonl`.
fn setup(env: &Env) -> Coll<'_> {
    let fields = vec![
        field!("title", field_types::STRING, false),
        field!("brand", field_types::STRING, true, true),
        field!("size", field_types::INT32, true, false),
        field!("colors", field_types::STRING_ARRAY, true, false),
        field!("rating", field_types::FLOAT, true, false),
    ];
    let coll_group = env.create_collection("coll_group", 4, &fields, "rating").get();
    for line in fixture_lines("test/group_documents.jsonl") {
        let add_op = coll_group.add(&line);
        assert!(add_op.ok(), "{}", add_op.error());
    }
    coll_group
}
