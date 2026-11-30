//! v31 `test/collection_operations_test.cpp`, ported (see `src/lib.rs`).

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
fn IncrementInt32Value() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "points", "type": "int32"},
            {"name": "points64", "type": "int64"}
        ]
    }"#,
    );

    let mut coll = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Sherlock Holmes");
    doc["points"] = json!(100);
    doc["points64"] = json!(0);
    assert!(coll.add(doc.dump()).ok());

    // increment by 1
    doc.erase("points");
    doc["id"] = json!("0");
    doc["$operations"] = json!(parse(r#"{"increment": {"points": 1}}"#));
    assert!(coll.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut res = search!(coll, "*", ["title"], "points:101", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, res["hits"].size());

    assert_eq!(4 as usize, res["hits"][0]["document"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("Sherlock Holmes", res["hits"][0]["document"]["title"].s());
    assert_eq!(101, res["hits"][0]["document"]["points"].i());

    // increment by 10
    doc["id"] = json!("0");
    doc["$operations"] = json!(parse(r#"{"increment": {"points": 10}}"#));
    assert!(coll.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    res = search!(coll, "*", ["title"], "points:111", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(4 as usize, res["hits"][0]["document"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("Sherlock Holmes", res["hits"][0]["document"]["title"].s());
    assert_eq!(111, res["hits"][0]["document"]["points"].i());

    // increment points64 by 5
    doc["id"] = json!("0");
    doc["$operations"] = json!(parse(r#"{"increment": {"points64": 5}}"#));
    assert!(coll.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    res = search!(coll, "*", ["title"], "points:111", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(4 as usize, res["hits"][0]["document"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!(5, res["hits"][0]["document"]["points64"].i());

    // decrement by 10 using negative number
    doc["id"] = json!("0");
    doc["$operations"] = json!(parse(r#"{"increment": {"points": -10}}"#));
    assert!(coll.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    res = search!(coll, "*", ["title"], "points:101", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(4 as usize, res["hits"][0]["document"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("Sherlock Holmes", res["hits"][0]["document"]["title"].s());
    assert_eq!(101, res["hits"][0]["document"]["points"].i());

    // bad field - should not increment but title field should be updated
    doc["id"] = json!("0");
    doc["title"] = json!("The Sherlock Holmes");
    doc["$operations"] = json!(parse(r#"{"increment": {"pointsx": -10}}"#));
    assert!(coll.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());
    res = search!(coll, "*", ["title"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(4 as usize, res["hits"][0]["document"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("The Sherlock Holmes", res["hits"][0]["document"]["title"].s());
    assert_eq!(101, res["hits"][0]["document"]["points"].i());
}

#[test]
fn IncrementInt32ValueCreationViaOptionalField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "points", "type": "int32", "optional": true}
        ]
    }"#,
    );

    let mut coll = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Sherlock Holmes");
    doc["$operations"] = json!(parse(r#"{"increment": {"points": 1}}"#));
    assert!(coll.add_with(doc.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut res = search!(coll, "*", ["title"], "points:1", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(3 as usize, res["hits"][0]["document"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("Sherlock Holmes", res["hits"][0]["document"]["title"].s());
    assert_eq!(1, res["hits"][0]["document"]["points"].i());

    // try same with CREATE action
    doc.clear();
    doc["id"] = json!("1");
    doc["title"] = json!("Harry Potter");
    doc["$operations"] = json!(parse(r#"{"increment": {"points": 10}}"#));
    assert!(coll.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    res = search!(coll, "*", ["title"], "points:10", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(3 as usize, res["hits"][0]["document"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());
    assert_eq!("Harry Potter", res["hits"][0]["document"]["title"].s());
    assert_eq!(10, res["hits"][0]["document"]["points"].i());
}
