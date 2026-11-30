//! v31 `test/collection_synonyms_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;

/// `CollectionSynonymsTest::setupCollection`: the set `index`, then `coll_mul_fields` (title, starring, cast,
/// points) linked to it, with `test/multi_field_documents.jsonl`.
fn setup(env: &Env) -> Coll<'_> {
    let manager = env.synonym_manager();
    manager.add_synonym_index("index", env.synonym_index("index"));
    let fields = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, true),
        field!("cast", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];
    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();
    coll_mul_fields.set_synonym_sets(strs(&["index"]));
    for line in fixture_lines("test/multi_field_documents.jsonl") {
        coll_mul_fields.add(&line);
    }
    coll_mul_fields
}
