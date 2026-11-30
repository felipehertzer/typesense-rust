//! v31 `test/filter_test.cpp`, ported (see `src/lib.rs`): the tests of filter syntax and validation, over the
//! engine's filter parser (`ts_query::filter::parse_filter_query` through `Collection::parse_filter`) and its
//! search. The tests of v31's lazily evaluated `filter_result_iterator_t` itself are n/a (not_applicable.tsv).

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_v31_tests::*;

/// v31 `filter::parse_filter_query(query, coll->get_schema(), store, doc_id_prefix, root)`: the status and the
/// tree (`root`, null when the parse fails or the filter is empty).
fn parse_filter_query(env: &Env, coll: &Coll<'_>, query: &str) -> (Op<bool>, Option<ts_query::filter::FilterNode>) {
    match coll.c.parse_filter(query, &*env.mgr, true) {
        Ok(root) => (Op::ok_with(true), root),
        Err(e) => (Op::err(u32::from(e.code), e.message), None),
    }
}

/// A search's `found` and its first hit's `name`.
fn found_and_first_name(r: &Value) -> (u64, String) {
    (r["found"].as_u64().unwrap_or(0), r["hits"][0]["document"]["name"].as_str().unwrap_or_default().to_string())
}
#[test]
fn StandaloneExclamationFilterSyntax() {
    let env = Env::new();
    let coll = env
        .create_collection_json(parse(
            r#"{
        "name": "Collection",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "age", "type": "int32"},
            {"name": "rating", "type": "float"},
            {"name": "is_active", "type": "bool"},
            {"name": "tags", "type": "string[]"}
        ]
    }"#,
        ))
        .get();
    for (name, age, rating, active, tags) in [
        ("Alice", 25, 4.5, true, vec!["active", "premium"]),
        ("Bob", 30, 3.8, false, vec!["inactive"]),
        ("Charlie", 25, 4.2, true, vec!["active"]),
    ] {
        let mut doc = json!({"name": name, "age": age, "rating": rating, "is_active": active});
        if true {
            doc["tags"] = json!(tags);
        }
        assert!(coll.add(doc.dump()).ok());
    }
    let search = |filter: &str| -> Value {
        let r = search!(coll, "*", EMPTY, filter, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
        assert!(r.ok(), "{}: {}", filter, r.error());
        r.get()
    };

    for f in
        ["age:![25]", "age:![25, 30]", "rating:![4.5]", "is_active:![true]", "is_active:![true, false]", "age:!=[25]"]
    {
        let (filter_op, root) = parse_filter_query(&env, &coll, f);
        assert!(filter_op.ok(), "{}: {}", f, filter_op.error());
        assert!(root.is_some());
    }
    assert_eq!((1, "Bob".to_string()), found_and_first_name(&search("age:![25]")));
    assert_eq!(0, search("age:![25, 30]")["found"].as_u64().unwrap());
    assert_eq!(2, search("rating:![4.5]")["found"].as_u64().unwrap());
    assert_eq!((1, "Bob".to_string()), found_and_first_name(&search("is_active:![true]")));
    assert_eq!(0, search("is_active:![true, false]")["found"].as_u64().unwrap());
    let results_traditional = search("age:!=[25]");
    let results_new = search("age:![25]");
    assert_eq!(found_and_first_name(&results_traditional), found_and_first_name(&results_new));
    env.drop_collection("Collection");
}

#[test]
fn StandaloneExclamationFilterValidation() {
    let env = Env::new();
    let coll = env
        .create_collection_json(parse(
            r#"{
        "name": "Collection",
        "fields": [
            {"name": "age", "type": "int32"},
            {"name": "rating", "type": "float"},
            {"name": "is_active", "type": "bool"}
        ]
    }"#,
        ))
        .get();
    for (f, expected) in [
        ("age:!", "Filter value cannot be empty after '!' operator"),
        ("rating:!", "Filter value cannot be empty after '!' operator"),
        ("is_active:!", "Filter value cannot be empty after '!' operator"),
        ("age:!   ", "Filter value cannot be empty after '!' operator"),
        ("age:!=", "Not an int32"),
        ("rating:!=", "Not a float"),
        ("is_active:!=", "Filter value cannot be empty"),
    ] {
        let (filter_op, _) = parse_filter_query(&env, &coll, f);
        assert!(!filter_op.ok(), "{f}");
        assert!(filter_op.error().contains(expected), "{f}: {}", filter_op.error());
    }
    env.drop_collection("Collection");
}

#[test]
fn StandaloneExclamationSingleValues() {
    let env = Env::new();
    let coll = env
        .create_collection_json(parse(
            r#"{
        "name": "Collection",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "age", "type": "int32"},
            {"name": "rating", "type": "float"},
            {"name": "is_active", "type": "bool"}
        ]
    }"#,
        ))
        .get();
    for (name, age, rating, active, tags) in [
        ("Alice", 25, 4.5, true, vec!["active", "premium"]),
        ("Bob", 30, 3.8, false, vec!["inactive"]),
        ("Charlie", 25, 4.2, true, vec!["active"]),
    ] {
        let mut doc = json!({"name": name, "age": age, "rating": rating, "is_active": active});
        if false {
            doc["tags"] = json!(tags);
        }
        assert!(coll.add(doc.dump()).ok());
    }
    let search = |filter: &str| -> Value {
        let r = search!(coll, "*", EMPTY, filter, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
        assert!(r.ok(), "{}: {}", filter, r.error());
        r.get()
    };

    assert_eq!(2, search("age:25")["found"].as_u64().unwrap());
    assert_eq!((1, "Bob".to_string()), found_and_first_name(&search("age:!25")));
    assert_eq!((1, "Alice".to_string()), found_and_first_name(&search("rating:4.5")));
    assert_eq!(2, search("rating:!4.5")["found"].as_u64().unwrap());
    assert_eq!(2, search("is_active:true")["found"].as_u64().unwrap());
    assert_eq!((1, "Bob".to_string()), found_and_first_name(&search("is_active:!true")));
    assert_eq!(found_and_first_name(&search("age:!=25")), found_and_first_name(&search("age:!25")));
    assert_eq!((1, "Bob".to_string()), found_and_first_name(&search("age:!=25")));
    assert_eq!(2, search("rating:!=4.5")["found"].as_u64().unwrap());
    assert_eq!((1, "Bob".to_string()), found_and_first_name(&search("is_active:!=true")));
    env.drop_collection("Collection");
}

#[test]
fn ValidateIdFiltersWithoutResolution() {
    // An empty schema and no collections: validation cannot perform any ID lookups.
    let schema: std::collections::HashMap<String, ts_schema::Field> = std::collections::HashMap::new();
    let none = |_: &str| false;
    let opts = ts_query::filter::ParseOptions::default();
    for query in ["id: foo", "id: [foo, bar]"] {
        let root = ts_query::filter::parse_filter_query(query, &schema, &none, &opts);
        assert!(root.is_ok(), "{query}: {:?}", root.err());
        let root = root.unwrap().expect(query);
        match &root.kind {
            ts_query::filter::FilterNodeKind::Filter(f) => assert_eq!("id", f.field_name),
            other => panic!("{query}: {other:?}"),
        }
    }
    let op = ts_query::filter::parse_filter_query("id:", &schema, &none, &opts);
    let e = op.unwrap_err();
    assert_eq!(400, e.code);
    assert_eq!("Error with filter field `id`: Filter value cannot be empty.", e.message);
}

#[test]
fn ObjectFilterValidation() {
    let env = Env::new();
    let create_op = env.create_collection_json(parse(
        r#"{
        "name": "menu",
        "enable_nested_fields": true,
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "ingredients", "type": "object[]"},
            {"name": "ingredients.name", "type": "string[]"}
        ]
    }"#,
    ));
    assert!(create_op.ok());
    let coll = create_op.get();
    assert!(coll.add(r#"{"name": "Pasta", "ingredients": [{"name": "cheese"}]}"#).ok());
    let invalid_filters = [
        "x.{}",
        "ingredients.{}",
        "ingredients.{   }",
        "ingredients.{} && name: Pasta",
        "name: Pasta && ingredients.{}",
        "name: Pasta || ingredients.{ }",
        "(name: Pasta && name: Pasta) && ingredients.{}",
        "ingredients.{name: cheese} && ingredients.{}",
    ];
    for filter_query in invalid_filters {
        let (parse_op, root) = parse_filter_query(&env, &coll, filter_query);
        assert!(!parse_op.ok(), "{filter_query}");
        assert_eq!(400, parse_op.code(), "{filter_query}");
        assert_eq!("Object filter cannot be empty.", parse_op.error(), "{filter_query}");
        assert!(root.is_none());

        let search_op = search!(coll, "*", EMPTY, filter_query, EMPTY, EMPTY, [2]);
        assert!(!search_op.ok(), "{filter_query}");
        assert_eq!(400, search_op.code());
        assert_eq!("Object filter cannot be empty.", search_op.error());
    }
    for filter_query in ["", "   ", "ingredients.{name: cheese}", "name: Pasta && ingredients.{name: cheese}"] {
        let search_op = search!(coll, "*", EMPTY, filter_query, EMPTY, EMPTY, [2]);
        assert!(search_op.ok(), "{filter_query}: {}", search_op.error());
        assert_eq!(1, search_op.get()["found"]);
    }
}
