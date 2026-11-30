//! v31 `test/synonym_index_manager_test.cpp`, ported (see `src/lib.rs`).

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
#[test]
fn UpsertSynonymSet() {
    let env = Env::new();
    let mgr = env.synonym_manager();
    let store = ();

    let mut items = json!([]);
    items.push_back(json!({"id": "syn-usa", "root": "usa", "synonyms": ["united states", "united states of america"]}));
    items.push_back(json!({"id": "syn-laptop", "root": "laptop", "synonyms": ["notebook", "ultrabook"]}));

    let mut upsert_op = mgr.upsert_synonym_set("testset", items);
    assert!(upsert_op.ok(), "{}", upsert_op.error());
    let mut created_json = upsert_op.get();
    assert!(created_json.contains("items"));
    assert_eq!(2 as usize, created_json["items"].size());
}

#[test]
fn ListSynonymItems() {
    let env = Env::new();
    let mgr = env.synonym_manager();
    let store = ();

    let mut items = json!([
        json!({"id": "a", "root": "tv", "synonyms": ["television"]}),
        json!({"id": "b", "root": "laptop", "synonyms": ["notebook"]})
    ]);
    assert!(mgr.upsert_synonym_set("testset", items).ok());

    let mut list_all = mgr.list_synonym_items("testset", 0, 0);
    assert!(list_all.ok(), "{}", list_all.error());
    assert_eq!(2 as usize, list_all.get().size());

    let mut list_limited = mgr.list_synonym_items("testset", 1, 0);
    assert!(list_limited.ok(), "{}", list_limited.error());
    assert_eq!(1 as usize, list_limited.get().size());

    let mut list_from_offset = mgr.list_synonym_items("testset", 1, 1);
    assert!(list_from_offset.ok(), "{}", list_from_offset.error());
    assert_eq!(1 as usize, list_from_offset.get().size());

    let mut list_bad_offset = mgr.list_synonym_items("testset", 0, 5);
    assert!(!list_bad_offset.ok());
    assert_eq!(400, list_bad_offset.code());
}

#[test]
fn GetSynonymItem() {
    let env = Env::new();
    let mgr = env.synonym_manager();
    let store = ();

    let mut items = json!([json!({"id": "syn-tv", "root": "tv", "synonyms": ["television", "smart tv"]})]);
    assert!(mgr.upsert_synonym_set("testset", items).ok());

    let mut get_item = mgr.get_synonym_item("testset", "syn-tv");
    assert!(get_item.ok(), "{}", get_item.error());
    assert_eq!("syn-tv", get_item.get()["id"].s());

    let mut not_found = mgr.get_synonym_item("testset", "does-not-exist");
    assert!(!not_found.ok());
    assert_eq!(404, not_found.code());
}

#[test]
fn UpsertSynonymItem() {
    let env = Env::new();
    let mgr = env.synonym_manager();
    let store = ();

    assert!(mgr.upsert_synonym_set("testset", json!([])).ok());

    let mut new_item = json!({"id": "syn-phone", "root": "phone", "synonyms": ["cellphone", "mobile"]});
    let mut upsert_item = mgr.upsert_synonym_item("testset", new_item);
    assert!(upsert_item.ok(), "{}", upsert_item.error());

    let mut get_new = mgr.get_synonym_item("testset", "syn-phone");
    assert!(get_new.ok(), "{}", get_new.error());
    assert_eq!("syn-phone", get_new.get()["id"].s());

    let mut updated_item = json!({"id": "syn-phone", "root": "smartphone", "synonyms": ["cell", "mobile"]});
    let mut upsert_item_again = mgr.upsert_synonym_item("testset", updated_item);
    assert!(upsert_item_again.ok(), "{}", upsert_item_again.error());

    let mut get_updated = mgr.get_synonym_item("testset", "syn-phone");
    assert!(get_updated.ok(), "{}", get_updated.error());
    assert_eq!("syn-phone", get_updated.get()["id"].s());
}

#[test]
fn DeleteSynonymItem() {
    let env = Env::new();
    let mgr = env.synonym_manager();
    let store = ();

    let mut items = json!([json!({"id": "syn-phone", "root": "phone", "synonyms": ["cellphone", "mobile"]})]);
    assert!(mgr.upsert_synonym_set("testset", items).ok());

    let mut del_item = mgr.delete_synonym_item("testset", "syn-phone");
    assert!(del_item.ok(), "{}", del_item.error());

    let mut get_deleted = mgr.get_synonym_item("testset", "syn-phone");
    assert!(!get_deleted.ok());
    assert_eq!(404, get_deleted.code());
}
