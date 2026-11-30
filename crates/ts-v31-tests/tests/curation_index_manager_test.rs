//! v31 `test/curation_index_manager_test.cpp`, ported (see `src/lib.rs`).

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

/// v31 `contains_set_name`: a set named `name` in `get_all_curation_indices_json()`.
fn contains_set_name(sets_json: impl std::borrow::Borrow<Value>, name: &str) -> bool {
    sets_json
        .borrow()
        .as_array()
        .is_some_and(|a| a.iter().any(|item| item.get("name").and_then(Value::as_str) == Some(name)))
}
#[test]
fn UpsertOverrideSet() {
    let env = Env::new();
    let mgr = env.curation_manager();

    let mut items = json!([]);
    items.push_back(json!({"id": "ov-a", "rule": {"query": "foo", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 1}]}));

    let mut upsert_op = mgr.upsert_curation_set("testset", items);
    assert!(upsert_op.ok(), "{}", upsert_op.error());
    let mut created_json = upsert_op.get();
    assert!(created_json.contains("items"));
    assert_eq!(1 as usize, created_json["items"].size());

    let mut not_array = json!({});
    let mut op = mgr.upsert_curation_set("testset", not_array);
    assert!(!op.ok());
    assert_eq!(400, op.code());
    assert_eq!("Invalid 'items' field; must be an array", op.error());
}

#[test]
fn ListOverrideItems() {
    let env = Env::new();
    let mgr = env.curation_manager();

    let mut items = json!([
        json!({"id": "ov-a", "rule": {"query": "foo", "match": curation_t::MATCH_EXACT}, "excludes": [{"id": "1"}]}),
        json!({"id": "ov-b", "rule": {"query": "bar", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "2", "position": 1}]})
    ]);
    assert!(mgr.upsert_curation_set("testset", items).ok());

    let mut list_all = mgr.list_curation_items("testset", 0, 0);
    assert!(list_all.ok(), "{}", list_all.error());
    assert_eq!(2 as usize, list_all.get().size());

    let mut list_limited = mgr.list_curation_items("testset", 1, 0);
    assert!(list_limited.ok(), "{}", list_limited.error());
    assert_eq!(1 as usize, list_limited.get().size());

    // pagination with offset
    let mut list_offset = mgr.list_curation_items("testset", 1, 1);
    assert!(list_offset.ok(), "{}", list_offset.error());
    assert_eq!(1 as usize, list_offset.get().size());

    // invalid offset
    let mut list_bad = mgr.list_curation_items("testset", 1, 5);
    assert!(!list_bad.ok());
    assert_eq!(400, list_bad.code());
    assert_eq!("Invalid offset param.", list_bad.error());

    let mut list_missing = mgr.list_curation_items("does-not-exist", 0, 0);
    assert!(!list_missing.ok());
    assert_eq!(404, list_missing.code());
    assert_eq!("Curation index not found", list_missing.error());
}

#[test]
fn BasicSetItemOperations() {
    let env = Env::new();
    let mgr = env.curation_manager();

    assert!(mgr.upsert_curation_set("testset", json!([])).ok());

    let mut new_item = json!({"id": "ov-x", "rule": {"query": "baz", "match": curation_t::MATCH_CONTAINS}, "includes": [{"id": "5", "position": 1}]});
    let mut upsert_item = mgr.upsert_curation_item("testset", &new_item);
    assert!(upsert_item.ok(), "{}", upsert_item.error());

    let mut get_new = mgr.get_curation_item("testset", "ov-x");
    assert!(get_new.ok(), "{}", get_new.error());
    assert_eq!("ov-x", get_new.get()["id"].s());

    let mut del_item = mgr.delete_curation_item("testset", "ov-x");
    assert!(del_item.ok(), "{}", del_item.error());

    // deleting non-existent item
    let mut del_missing = mgr.delete_curation_item("testset", "does-not-exist");
    assert!(!del_missing.ok());
    assert_eq!(404, del_missing.code());
    assert_eq!("Could not find that `id`.", del_missing.error());
}

#[test]
fn ValidateOverrideIndex() {
    let env = Env::new();
    let mgr = env.curation_manager();

    // not an object
    let mut op1 = CurationIndexManager::validate_curation_index(json!([]));
    assert!(!op1.ok());
    assert_eq!(400, op1.code());
    assert_eq!("Invalid curation index format", op1.error());

    // missing name
    let mut op2 = CurationIndexManager::validate_curation_index(json!({"items": json!([])}));
    assert!(!op2.ok());
    assert_eq!(400, op2.code());
    assert_eq!("Missing or invalid 'name' field", op2.error());

    // invalid name type
    let mut op3 = CurationIndexManager::validate_curation_index(json!({"name": 123, "items": json!([])}));
    assert!(!op3.ok());
    assert_eq!(400, op3.code());
    assert_eq!("Missing or invalid 'name' field", op3.error());

    // missing items
    let mut op4 = CurationIndexManager::validate_curation_index(json!({"name": "s"}));
    assert!(!op4.ok());
    assert_eq!(400, op4.code());
    assert_eq!("Missing or invalid 'items' field", op4.error());

    // items not array
    let mut op5 = CurationIndexManager::validate_curation_index(json!({"name": "s", "items": null}));
    assert!(!op5.ok());
    assert_eq!(400, op5.code());
    assert_eq!("Missing or invalid 'items' field", op5.error());

    // invalid item: missing rule
    let mut bad_items1 = json!([json!({"id": "x"})]);
    let mut op6 = CurationIndexManager::validate_curation_index(json!({"name": "s", "items": bad_items1}));
    assert!(!op6.ok());
    assert_eq!(400, op6.code());
    assert_eq!("Missing `rule` definition.", op6.error());

    // invalid item: rule missing triggers
    let mut bad_items2 =
        json!([json!({"id": "x", "rule": json!({}), "includes": json!([json!({"id": "1", "position": 1})])})]);
    let mut op7 = CurationIndexManager::validate_curation_index(json!({"name": "s", "items": bad_items2}));
    assert!(!op7.ok());
    assert_eq!(400, op7.code());
    assert_eq!("The `rule` definition must contain either a `tags` or a `query` and `match`.", op7.error());

    // invalid item: includes wrong type
    let mut bad_items3 =
        json!([json!({"id": "x", "rule": {"query": "q", "match": curation_t::MATCH_EXACT}, "includes": "bad"})]);
    let mut op8 = CurationIndexManager::validate_curation_index(json!({"name": "s", "items": bad_items3}));
    assert!(!op8.ok());
    assert_eq!(400, op8.code());
    assert_eq!("The `includes` value must be an array.", op8.error());

    let mut items = json!([
        json!({"id": "ok-1", "rule": {"query": "hello", "match": curation_t::MATCH_EXACT}, "includes": json!([json!({"id": "1", "position": 1})])})
    ]);
    let mut op = CurationIndexManager::validate_curation_index(json!({"name": "testset", "items": items}));
    assert!(op.ok(), "{}", op.error());
}

#[test]
fn BasicSetOperations() {
    let env = Env::new();
    let mgr = env.curation_manager();

    let mut items1 = json!([
        json!({"id": "ov-a", "rule": {"query": "foo", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 1}]})
    ]);
    let mut items2 = json!([
        json!({"id": "ov-b", "rule": {"query": "bar", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "2", "position": 1}]})
    ]);

    assert!(mgr.upsert_curation_set("testset", items1).ok());
    assert!(mgr.upsert_curation_set("testset2", items2).ok());

    let mut all_sets = mgr.get_all_curation_indices_json();
    assert_eq!(2 as usize, all_sets.size());
    assert!(contains_set_name(&all_sets, "testset"));
    assert!(contains_set_name(&all_sets, "testset2"));

    let mut rem_op = mgr.remove_curation_index("testset");
    assert!(rem_op.ok(), "{}", rem_op.error());

    let mut all_sets_after = mgr.get_all_curation_indices_json();
    assert_eq!(1 as usize, all_sets_after.size());
    assert!(!contains_set_name(&all_sets_after, "testset"));
    assert!(contains_set_name(&all_sets_after, "testset2"));

    let mut rem_missing = mgr.remove_curation_index("does-not-exist");
    assert!(!rem_missing.ok());
    assert_eq!(404, rem_missing.code());
    assert_eq!("Curation index not found", rem_missing.error());
}

#[test]
fn UpsertSet() {
    let env = Env::new();
    let mgr = env.curation_manager();

    let mut items1 = json!([
        json!({"id": "ov-a", "rule": {"query": "foo", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 1}]}),
        json!({"id": "ov-b", "rule": {"query": "bar", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "2", "position": 1}]})
    ]);
    assert!(mgr.upsert_curation_set("testset", items1).ok());
    let mut list1 = mgr.list_curation_items("testset", 0, 0);
    assert!(list1.ok(), "{}", list1.error());
    assert_eq!(2 as usize, list1.get().size());

    let mut items2 = json!([
        json!({"id": "ov-c", "rule": {"query": "baz", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "3", "position": 1}]})
    ]);
    assert!(mgr.upsert_curation_set("testset", items2).ok());
    let mut list2 = mgr.list_curation_items("testset", 0, 0);
    assert!(list2.ok(), "{}", list2.error());
    assert_eq!(1 as usize, list2.get().size());
    assert_eq!("ov-c", list2.get()[0]["id"].s());
}

#[test]
fn ListSetItems() {
    let env = Env::new();
    let mgr = env.curation_manager();

    let mut items = json!([
        json!({"id": "ov-a", "rule": {"query": "a", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 1}]}),
        json!({"id": "ov-b", "rule": {"query": "b", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "2", "position": 1}]}),
        json!({"id": "ov-c", "rule": {"query": "c", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "3", "position": 1}]})
    ]);
    assert!(mgr.upsert_curation_set("testset", items).ok());

    let mut list_mid = mgr.list_curation_items("testset", 2, 1);
    assert!(list_mid.ok(), "{}", list_mid.error());
    assert_eq!(2 as usize, list_mid.get().size());

    let mut list_bad_offset = mgr.list_curation_items("testset", 0, 10);
    assert!(!list_bad_offset.ok());
    assert_eq!(400, list_bad_offset.code());
    assert_eq!("Invalid offset param.", list_bad_offset.error());

    let mut list_missing_set = mgr.list_curation_items("missing", 0, 0);
    assert!(!list_missing_set.ok());
    assert_eq!(404, list_missing_set.code());
    assert_eq!("Curation index not found", list_missing_set.error());
}

#[test]
fn UpsertSetItem() {
    let env = Env::new();
    let mgr = env.curation_manager();

    assert!(mgr.upsert_curation_set("testset", json!([])).ok());

    // missing id
    let mut bad_item =
        json!({"rule": {"query": "q", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 1}]});
    let mut up_bad = mgr.upsert_curation_item("testset", &bad_item);
    assert!(!up_bad.ok());
    assert_eq!(400, up_bad.code());
    assert_eq!("Curation `id` not provided.", up_bad.error());

    // set not found
    let mut good_item = json!({"id": "ok", "rule": {"query": "q", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 1}]});
    let mut up_nf = mgr.upsert_curation_item("missing", &good_item);
    assert!(!up_nf.ok());
    assert_eq!(404, up_nf.code());
    assert_eq!("Curation index not found", up_nf.error());

    let mut item1 = json!({"id": "same", "rule": {"query": "x", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 1}]});
    assert!(mgr.upsert_curation_item("testset", &item1).ok());

    let mut item2 = json!({"id": "same", "rule": {"query": "x", "match": curation_t::MATCH_EXACT}, "includes": [{"id": "1", "position": 2}]});
    assert!(mgr.upsert_curation_item("testset", &item2).ok());

    let mut get_item = mgr.get_curation_item("testset", "same");
    assert!(get_item.ok(), "{}", get_item.error());
    // Ensure the position was updated to 2
    assert!(get_item.get().contains("includes"));
    assert_eq!(1 as usize, get_item.get()["includes"].size());
    assert_eq!(2, get_item.get()["includes"][0]["position"].i());
}

#[test]
fn GetSetItem() {
    let env = Env::new();
    let mgr = env.curation_manager();

    assert!(mgr.upsert_curation_set("testset", json!([])).ok());

    let mut nf1 = mgr.get_curation_item("testset", "absent");
    assert!(!nf1.ok());
    assert_eq!(404, nf1.code());
    assert_eq!("Not Found", nf1.error());

    let mut nf2 = mgr.get_curation_item("missing", "anything");
    assert!(!nf2.ok());
    assert_eq!(404, nf2.code());
    assert_eq!("Curation index not found", nf2.error());
}
