//! v31 `test/collection_manager_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use ts_v31_tests::*;
use ts_v31_tests::analytics_api::*;

/// `CollectionManagerTest::setupCollection`: the synonym and curation sets `index`, then `collection1` from the
/// fixture's schema (returned with it).
fn setup(env: &Env) -> (Value, Coll<'_>) {
    env.synonym_manager().add_synonym_index("index", env.synonym_index("index"));
    env.curation_manager().add_curation_index("index", env.curation_index("index"));
    let schema = parse(r#"{
            "name": "collection1",
            "enable_nested_fields": true,
            "fields": [
                {"name": "title", "type": "string", "locale": "en"},
                {"name": "starring", "type": "string", "infix": true},
                {"name": "cast", "type": "string[]", "facet": true, "optional": true},
                {"name": ".*_year", "type": "int32", "facet": true, "optional": true},
                {"name": "location", "type": "geopoint", "optional": true, "track_missing_values": true},
                {"name": "not_stored", "type": "string", "optional": true, "index": false},
                {"name": "points", "type": "int32"},
                {"name": "person", "type": "object", "optional": true},
                {"name": "vec", "type": "float[]", "num_dim": 128, "optional": true},
                {"name": "product_id", "type": "string", "reference": "Products.product_id", "optional": true, "async_reference": true}
            ],
            "default_sorting_field": "points",
            "symbols_to_index":["+"],
            "token_separators":["-"],
            "synonym_sets": ["index"],
            "curation_sets": ["index"]
        }"#);
    let op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    (schema, op.get())
}
