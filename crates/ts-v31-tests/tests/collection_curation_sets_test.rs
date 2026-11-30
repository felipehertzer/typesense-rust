//! v31 `test/collection_curation_sets_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

use ts_v31_tests::*;

/// `CollectionCurationSetsTest::setupCollection`: `coll_osets` (title, points), the curation set `ovs1` (rule
/// `ov-1`: `titanic` pins document 1 first), linked to it, and two documents.
fn setup(env: &Env) -> Coll<'_> {
    let fields = vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];
    let coll = env.create_collection("coll_osets", 2, &fields, "points").get();
    let upsert_set = json!([{"id": "ov-1", "rule": {"query": "titanic", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 1}]}]);
    env.curation_manager().upsert_curation_set("ovs1", &upsert_set);
    coll.set_curation_sets(strs(&["ovs1"]));
    coll.add(r#"{"id":"1","title":"A romantic movie","points":10}"#);
    coll.add(r#"{"id":"2","title":"A sci-fi movie","points":20}"#);
    coll
}
#[test]
fn CurationSetsApplied() {
    let env = Env::new();
    let coll = setup(&env);
    let ovManager = env.curation_manager();

    let mut res = search!(coll, "titanic", ["title"], "", EMPTY, EMPTY, [0], 10);
    assert!(res.ok(), "{}", res.error());
    let mut json = res.get();
    assert!((json["hits"].size()) >= (1));
    assert_eq!("1", json["hits"][0]["document"]["id"].s());
}
