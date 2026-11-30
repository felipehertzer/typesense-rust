//! v31 `test/union_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use std::collections::BTreeMap;
use ts_v31_tests::*;

/// `collectionManager.do_union(req_params, embedded_params, searches, json_res, now_ts[, remove_duplicates])`.
macro_rules! union_search {
    ($env:ident, $rp:expr, $ep:expr, $s:expr, $jr:expr, $ts:expr) => {
        $env.do_union_at(&mut $rp, &$ep, &$s, &mut $jr, $ts, true)
    };
    ($env:ident, $rp:expr, $ep:expr, $s:expr, $jr:expr, $ts:expr, $rd:expr) => {
        $env.do_union_at(&mut $rp, &$ep, &$s, &mut $jr, $ts, $rd)
    };
}

/// `std::vector<nlohmann::json>(n, value)`.
fn json_vec(n: usize, v: Value) -> Vec<Value> {
    vec![v; n]
}

/// Creates a collection from its JSON schema and adds the documents (the fixture's `setup*Collection`).
fn create_with_docs(env: &Env, schema: Value, docs: &[Value]) {
    let op = env.create_collection_json(schema);
    assert!(op.ok(), "{}", op.error());
    let coll = op.get();
    for d in docs {
        let add_op = coll.add(d.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }
}

fn setupProductsCollection(env: &Env) {
    env.set_model_dir(test_models_dir());
    create_with_docs(env, parse(r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string", "infix": true},
                    {"name": "product_description", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}},
                    {"name": "rating", "type": "int32"}
                ]
            }"#), &[
        parse(r#"{"product_id": "product_a", "product_name": "shampoo", "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.", "rating": "2"}"#),
        parse(r#"{"product_id": "product_b", "product_name": "soap", "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.", "rating": "4"}"#),
    ]);
}

fn setupFoodsAndMealsCollection(env: &Env) {
    create_with_docs(env, parse(r#"{
                "name": "Portions",
                "fields": [
                    {"name": "portion_id", "type": "string"},
                    {"name": "quantity", "type": "int32"},
                    {"name": "unit", "type": "string"}
                ]
            }"#), &[
        parse(r#"{"portion_id": "portion_a", "quantity": 500, "unit": "g"}"#),
        parse(r#"{"portion_id": "portion_b", "quantity": 1, "unit": "lt"}"#),
        parse(r#"{"portion_id": "portion_c", "quantity": 500, "unit": "ml"}"#),
    ]);
    create_with_docs(env, parse(r#"{
                "name": "Foods",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "portions", "type": "object[]"},
                    {"name": "portions.portion_id", "type": "string[]", "reference": "Portions.portion_id", "optional": true}
                ],
                "enable_nested_fields": true
            }"#), &[
        parse(r#"{"name": "Bread", "portions": [{"portion_id": "portion_a", "count": 10}]}"#),
        parse(r#"{"name": "Milk", "portions": [{"portion_id": "portion_b", "count": 3}, {"count": 3}, {"portion_id": "portion_c", "count": 1}]}"#),
    ]);
    create_with_docs(env, parse(r#"{
                "name": "UserFavoriteFoods",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "food_id", "type": "string", "reference": "Foods.id"}
                ],
                "enable_nested_fields": true
            }"#), &[parse(r#"{"user_id": "user_a", "food_id": "0"}"#)]);
    create_with_docs(env, parse(r#"{
                "name": "Meals",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "foods", "type": "string[]", "reference": "Foods.id"},
                    {"name": "calories", "type": "int32"}
                ],
                "enable_nested_fields": true
            }"#), &[
        parse(r#"{"title": "Light", "foods": ["1"], "calories": 1000}"#),
        parse(r#"{"title": "Heavy", "foods": ["0", "1"], "calories": 1500}"#),
    ]);
    create_with_docs(env, parse(r#"{
                "name": "UserFavoriteMeals",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "meal_id", "type": "string", "reference": "Meals.id"}
                ],
                "enable_nested_fields": true
            }"#), &[parse(r#"{"user_id": "user_a", "meal_id": "1"}"#)]);
}

/// `coll_array_fields` (numeric_array_documents.jsonl), created when missing.
fn numeric_array_collection(env: &Env, default_sorting_field: &str) {
    let fields = vec![
        field!("name", field_types::STRING, false),
        field!("age", field_types::INT32, false),
        field!("years", field_types::INT32_ARRAY, false),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("rating", field_types::FLOAT, true),
    ];
    let coll = match env.get_collection("coll_array_fields") {
        Some(c) => c,
        None => env.create_collection("coll_array_fields", 4, &fields, default_sorting_field).get(),
    };
    for line in fixture_lines("test/numeric_array_documents.jsonl") {
        coll.add(line);
    }
}

/// `coll_bool` (bool_documents.jsonl), created when missing.
fn bool_collection(env: &Env, default_sorting_field: &str) {
    let fields = vec![
        field!("popular", field_types::BOOL, false),
        field!("title", field_types::STRING, false),
        field!("rating", field_types::FLOAT, false),
        field!("bool_array", field_types::BOOL_ARRAY, false),
    ];
    let coll = match env.get_collection("coll_bool") {
        Some(c) => c,
        None => env.create_collection("coll_bool", 1, &fields, default_sorting_field).get(),
    };
    for line in fixture_lines("test/bool_documents.jsonl") {
        coll.add(line);
    }
}

fn setupNumericArrayCollectionWithDefaultSortingField(env: &Env) {
    numeric_array_collection(env, "age");
}

fn setupBoolCollectionWithDefaultSortingField(env: &Env) {
    bool_collection(env, "rating");
}

fn setupNumericArrayCollection(env: &Env) {
    numeric_array_collection(env, "");
}

fn setupBoolCollection(env: &Env) {
    bool_collection(env, "");
}

fn setupFiveHundredCollection(env: &Env) {
    let docs: Vec<Value> = (0..500).map(|i| json!({"title": format!("title_{i}")})).collect();
    create_with_docs(env, parse(r#"{"name": "FiveHundred", "fields": [{"name": "title", "type": "string"}]}"#), &docs);
}

const INFIX_DOCS_PER_COLLECTION: i64 = 200;

fn setupFilteredInfixCollections(env: &Env) {
    for name in ["infix_0", "infix_1"] {
        let docs: Vec<Value> = (0..INFIX_DOCS_PER_COLLECTION)
            .map(|i| json!({"title": format!("restocked{i}"), "category": if i % 2 == 0 { "kitchen" } else { "garden" }}))
            .collect();
        create_with_docs(env, json!({"name": name, "fields": [{"name": "title", "type": "string", "infix": true}, {"name": "category", "type": "string"}]}), &docs);
    }
}

fn setupScopedUnionProductsCollection(env: &Env) {
    let docs: Vec<Value> = (0..50).map(|i| json!({"id": i.to_string(), "title": format!("product {i}"), "price": i as f32})).collect();
    create_with_docs(env, parse(r#"{"name": "ScopedUnionProducts", "fields": [{"name": "title", "type": "string"}, {"name": "price", "type": "float"}]}"#), &docs);
}

/// `std::chrono::duration_cast<microseconds>(system_clock::now().time_since_epoch()).count()`.
fn now_micros_i64() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as i64).unwrap_or(0)
}
