//! v31 `test/union_test.cpp`, ported (see `src/lib.rs`).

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
    create_with_docs(
        env,
        parse(
            r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string", "infix": true},
                    {"name": "product_description", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
        ),
        &[
            parse(
                r#"{"product_id": "product_a", "product_name": "shampoo", "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.", "rating": "2"}"#,
            ),
            parse(
                r#"{"product_id": "product_b", "product_name": "soap", "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.", "rating": "4"}"#,
            ),
        ],
    );
}

fn setupFoodsAndMealsCollection(env: &Env) {
    create_with_docs(
        env,
        parse(
            r#"{
                "name": "Portions",
                "fields": [
                    {"name": "portion_id", "type": "string"},
                    {"name": "quantity", "type": "int32"},
                    {"name": "unit", "type": "string"}
                ]
            }"#,
        ),
        &[
            parse(r#"{"portion_id": "portion_a", "quantity": 500, "unit": "g"}"#),
            parse(r#"{"portion_id": "portion_b", "quantity": 1, "unit": "lt"}"#),
            parse(r#"{"portion_id": "portion_c", "quantity": 500, "unit": "ml"}"#),
        ],
    );
    create_with_docs(
        env,
        parse(
            r#"{
                "name": "Foods",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "portions", "type": "object[]"},
                    {"name": "portions.portion_id", "type": "string[]", "reference": "Portions.portion_id", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
        ),
        &[
            parse(r#"{"name": "Bread", "portions": [{"portion_id": "portion_a", "count": 10}]}"#),
            parse(
                r#"{"name": "Milk", "portions": [{"portion_id": "portion_b", "count": 3}, {"count": 3}, {"portion_id": "portion_c", "count": 1}]}"#,
            ),
        ],
    );
    create_with_docs(
        env,
        parse(
            r#"{
                "name": "UserFavoriteFoods",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "food_id", "type": "string", "reference": "Foods.id"}
                ],
                "enable_nested_fields": true
            }"#,
        ),
        &[parse(r#"{"user_id": "user_a", "food_id": "0"}"#)],
    );
    create_with_docs(
        env,
        parse(
            r#"{
                "name": "Meals",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "foods", "type": "string[]", "reference": "Foods.id"},
                    {"name": "calories", "type": "int32"}
                ],
                "enable_nested_fields": true
            }"#,
        ),
        &[
            parse(r#"{"title": "Light", "foods": ["1"], "calories": 1000}"#),
            parse(r#"{"title": "Heavy", "foods": ["0", "1"], "calories": 1500}"#),
        ],
    );
    create_with_docs(
        env,
        parse(
            r#"{
                "name": "UserFavoriteMeals",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "meal_id", "type": "string", "reference": "Meals.id"}
                ],
                "enable_nested_fields": true
            }"#,
        ),
        &[parse(r#"{"user_id": "user_a", "meal_id": "1"}"#)],
    );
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
        create_with_docs(
            env,
            json!({"name": name, "fields": [{"name": "title", "type": "string", "infix": true}, {"name": "category", "type": "string"}]}),
            &docs,
        );
    }
}

fn setupScopedUnionProductsCollection(env: &Env) {
    let docs: Vec<Value> =
        (0..50).map(|i| json!({"id": i.to_string(), "title": format!("product {i}"), "price": i as f32})).collect();
    create_with_docs(
        env,
        parse(
            r#"{"name": "ScopedUnionProducts", "fields": [{"name": "title", "type": "string"}, {"name": "price", "type": "float"}]}"#,
        ),
        &docs,
    );
}

/// `std::chrono::duration_cast<microseconds>(system_clock::now().time_since_epoch()).count()`.
fn now_micros_i64() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as i64).unwrap_or(0)
}
#[test]
fn ErrorHandling() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    embedded_params = json_vec(1, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "Products",
                        "q": "*"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(404, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!("`Products` collection not found.", json_res["error"]);
    json_res.clear();
    req_params.clear();

    setupProductsCollection(&env);

    searches = parse(
        r#"[
                    {
                        "collection": "Products",
                        "q": "foo"
                    }
                ]"#,
    );
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!("No search fields specified for the query.", json_res["error"]);
    json_res.clear();
    req_params.clear();

    req_params = params(&[(&*("page"), &*("1")), (&*("per_page"), &*("foo"))]);
    searches = parse(
        r#"[
                    {
                        "collection": "Products",
                        "q": "*"
                    },
                    {
                        "collection": "Orders",
                        "q": "*"
                    }
                ]"#,
    );
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!(
        "Error while initializing global parameters of union: Parameter `per_page` must be an unsigned integer.",
        json_res["error"]
    );
    json_res.clear();
    req_params.clear();

    setupBoolCollectionWithDefaultSortingField(&env);
    setupNumericArrayCollectionWithDefaultSortingField(&env);

    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!(
        "Expected type of `age` sort_by (int32_field) at search index `1` to be the same as the type of `rating` sort_by (float_field) at search index `0`. Both `coll_array_fields` and `coll_bool` collections have declared a default sorting field of different type. Since union expects the searches to sort_by on the same type of fields, default sorting fields of the collections should be removed.",
        json_res["error"]
    );
    json_res.clear();
    req_params.clear();

    env.drop_collection("coll_array_fields");
    setupNumericArrayCollection(&env);

    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!(
        "Expected size of `sort_by` parameter of all searches to be equal. The first union search sorts on {`_text_match: text_match`, `rating: float_field`} but the search at index `1` sorts on {`_text_match: text_match`, `_union_search_index: union_query_order`, `_seq_id: insertion_order`}.",
        json_res["error"]
    );
    json_res.clear();
    req_params.clear();

    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "*",
                        "query_by": "title"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name",
                        "sort_by": "rating:desc"
                    }
                ]"#,
    );
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!(
        "Expected size of `sort_by` parameter of all searches to be equal. The first union search sorts on {`rating: float_field`, `_union_search_index: union_query_order`, `_seq_id: insertion_order`} but the search at index `1` sorts on {`rating: float_field`, `_text_match: text_match`}.",
        json_res["error"]
    );
    json_res.clear();
    req_params.clear();

    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title",
                        "sort_by": "popular:asc"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name",
                        "sort_by": "rating:desc"
                    }
                ]"#,
    );
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!(
        "Expected type of `rating` sort_by (float_field) at search index `1` to be the same as the type of `popular` sort_by (bool_field) at search index `0`.",
        json_res["error"]
    );
    json_res.clear();
    req_params.clear();

    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title",
                        "sort_by": "rating:asc"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name",
                        "sort_by": "rating:desc"
                    }
                ]"#,
    );
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!(
        "Expected order of `rating` sort_by (DESC) at search index `1` to be the same as the order of `rating` sort_by (ASC) at search index `0`.",
        json_res["error"]
    );
    json_res.clear();
    req_params.clear();
}

#[test]
fn SameCollection() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    setupProductsCollection(&env);

    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "Products",
                        "q": "soap",
                        "query_by": "product_name"
                    },
                    {
                        "collection": "Products",
                        "q": "shampoo",
                        "query_by": "product_name"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(2, json_res["found"].i());
    assert_eq!(2, json_res["out_of"]);
    assert_eq!(2 as usize, json_res["hits"].size());
    assert_eq!(6 as usize, json_res["hits"][0]["document"].size());
    assert_eq!(1, json_res["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", json_res["hits"][0]["document"]["product_name"]);

    assert_eq!(6 as usize, json_res["hits"][1]["document"].size());
    assert_eq!(1, json_res["hits"][1]["document"].count("product_name"));
    assert_eq!("shampoo", json_res["hits"][1]["document"]["product_name"]);

    assert_eq!(json_res["hits"][0]["text_match"], json_res["hits"][1]["text_match"]);
    json_res.clear();
    req_params.clear();

    searches = parse(
        r#"[
                    {
                        "collection": "Products",
                        "q": "soap",
                        "query_by": "product_name",
                        "exclude_fields": "embedding"
                    },
                    {
                        "collection": "Products",
                        "q": "shampoo",
                        "query_by": "product_name",
                        "include_fields": "product_name"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(2, json_res["found"].i());
    assert_eq!(2, json_res["out_of"]);
    assert_eq!(2 as usize, json_res["hits"].size());
    assert_eq!(5 as usize, json_res["hits"][0]["document"].size());
    assert_eq!(1, json_res["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", json_res["hits"][0]["document"]["product_name"]);
    assert_eq!(0, json_res["hits"][0]["document"].count("embedding"));

    assert_eq!(1 as usize, json_res["hits"][1]["document"].size());
    assert_eq!(1, json_res["hits"][1]["document"].count("product_name"));
    assert_eq!("shampoo", json_res["hits"][1]["document"]["product_name"]);

    assert_eq!(json_res["hits"][0]["text_match"], json_res["hits"][1]["text_match"]);
    json_res.clear();
    req_params.clear();

    searches = parse(
        r#"[
                    {
                        "collection": "Products",
                        "q": "so",
                        "query_by": "product_name",
                        "exclude_fields": "embedding"
                    },
                    {
                        "collection": "Products",
                        "q": "shampoo",
                        "query_by": "product_name",
                        "include_fields": "product_name"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(2, json_res["found"].i());
    assert_eq!(2, json_res["out_of"]);
    assert_eq!(2 as usize, json_res["hits"].size());
    assert_eq!(1, json_res.count("search_time_ms"));
    assert_eq!(1, json_res.count("page"));
    assert_eq!(1 as usize, json_res["hits"][0]["document"].size());
    assert_eq!(1, json_res["hits"][0]["document"].count("product_name"));
    assert_eq!("shampoo", json_res["hits"][0]["document"]["product_name"]);

    assert_eq!(5 as usize, json_res["hits"][1]["document"].size());
    assert_eq!(1, json_res["hits"][1]["document"].count("product_name"));
    assert_eq!("soap", json_res["hits"][1]["document"]["product_name"]);
    assert_eq!(0, json_res["hits"][1]["document"].count("embedding"));

    // Exact match gets better score.
    assert!(json_res["hits"][0]["text_match"].i() > json_res["hits"][1]["text_match"].i());
    json_res.clear();
    req_params.clear();
}

#[test]
fn DifferentCollections() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    setupFoodsAndMealsCollection(&env);

    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "Meals",
                        "q": "he",
                        "query_by": "title",
                        "filter_by": "$UserFavoriteMeals(user_id: user_a) ",
                        "include_fields": "$Foods($Portions(*,strategy:merge)) "
                    },
                    {
                        "collection": "Foods",
                        "q": "bread",
                        "query_by": "name",
                        "filter_by": "$UserFavoriteFoods(user_id: user_a) ",
                        "include_fields": "$Portions(*,strategy:merge) "
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(2, json_res["found"].i());
    assert_eq!(2 as usize, json_res["hits"].size());

    assert_eq!(1, json_res["hits"][0]["search_index"]);
    assert_eq!(4 as usize, json_res["hits"][0]["document"].size());
    assert_eq!(1, json_res["hits"][0]["document"].count("name"));
    assert_eq!("Bread", json_res["hits"][0]["document"]["name"]);
    assert_eq!(1, json_res["hits"][0]["document"].count("UserFavoriteFoods"));
    assert_eq!(1, json_res["hits"][0]["document"].count("portions"));
    assert_eq!(1 as usize, json_res["hits"][0]["document"]["portions"].size());
    assert_eq!(1, json_res["hits"][0]["document"]["portions"][0].count("unit"));

    assert_eq!(0, json_res["hits"][1]["search_index"]);
    assert_eq!(6 as usize, json_res["hits"][1]["document"].size());
    assert_eq!(1, json_res["hits"][1]["document"].count("title"));
    assert_eq!("Heavy", json_res["hits"][1]["document"]["title"]);
    assert_eq!(1, json_res["hits"][1]["document"].count("Foods"));
    assert_eq!(2 as usize, json_res["hits"][1]["document"]["Foods"].size());

    assert_eq!("Bread", json_res["hits"][1]["document"]["Foods"][0]["name"]);
    assert_eq!(1, json_res["hits"][1]["document"]["Foods"][0].count("portions"));
    assert_eq!(1 as usize, json_res["hits"][1]["document"]["Foods"][0]["portions"].size());
    assert_eq!(1, json_res["hits"][1]["document"]["Foods"][0]["portions"][0].count("unit"));

    assert_eq!("Milk", json_res["hits"][1]["document"]["Foods"][1]["name"]);
    assert_eq!(1, json_res["hits"][1]["document"]["Foods"][1].count("portions"));
    assert_eq!(3 as usize, json_res["hits"][1]["document"]["Foods"][1]["portions"].size());
    assert_eq!(1, json_res["hits"][1]["document"]["Foods"][1]["portions"][0].count("unit"));
    assert_eq!(0, json_res["hits"][1]["document"]["Foods"][1]["portions"][1].count("unit"));
    assert_eq!(1, json_res["hits"][1]["document"]["Foods"][1]["portions"][2].count("unit"));
    json_res.clear();
    req_params.clear();

    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "Meals",
                        "q": "*",
                        "filter_by": "$UserFavoriteMeals(user_id: user_a) ",
                        "include_fields": "$Foods($Portions(*,strategy:merge)) ",
                        "sort_by": "calories:desc"
                    },
                    {
                        "collection": "Foods",
                        "q": "*",
                        "filter_by": "$UserFavoriteFoods(user_id: user_a) && $Portions(id:*) ",
                        "include_fields": "$Portions(*,strategy:merge) ",
                        "sort_by": "$Portions(quantity:desc) "
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(2, json_res["found"].i());
    assert_eq!(2 as usize, json_res["hits"].size());

    assert_eq!(0, json_res["hits"][0]["search_index"]);
    assert_eq!(1, json_res["hits"][0]["document"].count("calories"));
    assert_eq!(1500, json_res["hits"][0]["document"]["calories"]);

    assert_eq!(1, json_res["hits"][1]["search_index"]);
    assert_eq!(1, json_res["hits"][1]["document"].count("quantity"));
    assert_eq!(500, json_res["hits"][1]["document"]["quantity"]);
    json_res.clear();
    req_params.clear();
}

#[test]
fn Pagination() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    setupNumericArrayCollection(&env);
    setupBoolCollection(&env);

    // Since no sort_by is mentioned, the documents are returned based on seq_id (insertion order).
    // search   seq_id
    //    0        9
    //    0        4
    //    0        3
    //    0        2
    //    0        1
    //    1        4
    //    1        3
    //    1        2
    //    1        1
    //    1        0
    req_params = params(&[(&*("page"), &*("1")), (&*("per_page"), &*("2"))]);
    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"]); // 5 documents from `coll_array_fields` and 5 documents from `coll_bool`.
    assert_eq!(15, json_res["out_of"]);
    assert_eq!(1, json_res["page"]);
    assert_eq!(2 as usize, json_res["hits"].size());
    assert_eq!(0, json_res["hits"][0]["search_index"]);
    assert_eq!("coll_bool", json_res["hits"][0]["collection"]);
    assert_eq!("9", json_res["hits"][0]["document"]["id"]);
    assert_eq!("The Legend of the Titanic", json_res["hits"][0]["document"]["title"]);
    assert_eq!(578730123365189753i64, json_res["hits"][0]["text_match"]);

    assert_eq!(0, json_res["hits"][1]["search_index"]);
    assert_eq!("coll_bool", json_res["hits"][1]["collection"]);
    assert_eq!("4", json_res["hits"][1]["document"]["id"]);
    assert_eq!("The Wizard of Oz", json_res["hits"][1]["document"]["title"]);
    assert_eq!(578730123365189753i64, json_res["hits"][1]["text_match"]);

    assert_eq!(5, json_res["union_request_params"][0]["found"]);
    assert_eq!("coll_bool", json_res["union_request_params"][0]["collection_name"]);
    assert_eq!(5, json_res["union_request_params"][1]["found"]);
    assert_eq!("coll_array_fields", json_res["union_request_params"][1]["collection_name"]);
    json_res.clear();
    req_params.clear();

    req_params = params(&[(&*("page"), &*("3")), (&*("per_page"), &*("2"))]);
    // Pagination parameters of individual searches should have no effect.
    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title",
                        "page": 10,
                        "per_page": 10
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"]); // 5 documents from `coll_array_fields` and 5 documents from `coll_bool`.
    assert_eq!(15, json_res["out_of"]);
    assert_eq!(3, json_res["page"]);
    assert_eq!(2 as usize, json_res["hits"].size());
    assert_eq!("coll_bool", json_res["hits"][0]["collection"]);
    assert_eq!("1", json_res["hits"][0]["document"]["id"]);
    assert_eq!("The Godfather", json_res["hits"][0]["document"]["title"]);
    assert_eq!(578730123365189753i64, json_res["hits"][0]["text_match"]);

    assert_eq!("coll_array_fields", json_res["hits"][1]["collection"]);
    assert_eq!("4", json_res["hits"][1]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][1]["document"]["name"]);
    assert_eq!(578730123365189753i64, json_res["hits"][1]["text_match"]);

    assert_eq!(2, json_res["union_request_params"][0]["per_page"]);
    assert_eq!("coll_bool", json_res["union_request_params"][0]["collection_name"]);
    assert_eq!(2, json_res["union_request_params"][1]["per_page"]);
    assert_eq!("coll_array_fields", json_res["union_request_params"][1]["collection_name"]);
    json_res.clear();
    req_params.clear();

    req_params = params(&[(&*("page"), &*("4")), (&*("per_page"), &*("2"))]);
    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"]); // 5 documents from `coll_array_fields` and 5 documents from `coll_bool`.
    assert_eq!(15, json_res["out_of"]);
    assert_eq!(4, json_res["page"]);
    assert_eq!(2 as usize, json_res["hits"].size());
    assert_eq!("coll_array_fields", json_res["hits"][0]["collection"]);
    assert_eq!("3", json_res["hits"][0]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][0]["document"]["name"]);
    assert_eq!(578730123365189753i64, json_res["hits"][0]["text_match"]);

    assert_eq!("coll_array_fields", json_res["hits"][1]["collection"]);
    assert_eq!("2", json_res["hits"][1]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][1]["document"]["name"]);
    assert_eq!(578730123365189753i64, json_res["hits"][1]["text_match"]);
    json_res.clear();
    req_params.clear();

    setupFiveHundredCollection(&env);

    req_params = params(&[(&*("page"), &*("4")), (&*("per_page"), &*("100"))]);
    searches = parse(
        r#"[
                    {
                        "collection": "FiveHundred",
                        "q": "*"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(500, json_res["found"]);
    assert_eq!(500, json_res["out_of"]);
    assert_eq!(4, json_res["page"]);
    assert_eq!(100 as usize, json_res["hits"].size());
    json_res.clear();
    req_params.clear();
}

#[test]
fn EmbeddedLimitHitsCapsUnionSearchContribution() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    setupFiveHundredCollection(&env);

    req_params = params(&[(&*("page"), &*("1")), (&*("per_page"), &*("100"))]);
    embedded_params = json_vec(1, parse(r#"{"limit_hits": 5}"#));
    searches = parse(
        r#"[
                    {
                        "collection": "FiveHundred",
                        "q": "*"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(5 as usize, json_res["hits"].size());
    json_res.clear();
    req_params.clear();
}

#[test]
fn ScopedKeyLimitHitsAndFilterByAreEnforcedInUnionSearch() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    setupScopedUnionProductsCollection(&env);

    let auth = env.auth_manager();
    let parent_key = ts_auth::ApiKey::new(
        "UnionScopedSearchParentKey",
        "scoped search parent",
        vec!["documents:search".into()],
        vec!["ScopedUnionProducts".into()],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    let key_op = auth.create_key(parent_key.clone());
    assert!(key_op.is_ok());

    let scoped_limit_key =
        ts_auth::generate_scoped_search_key(&parent_key.value, r#"{"limit_hits":5,"pinned_hits":"0:1"}"#);
    let authed = auth.authenticate(
        "documents:search",
        &[ts_auth::CollectionKey::new("ScopedUnionProducts", scoped_limit_key)],
        &(),
    );
    assert!(authed.is_some());
    embedded_params = authed.unwrap().into_iter().map(Value::Object).collect();

    req_params = params(&[("page", "1"), ("per_page", "100")]);
    searches = parse(r#"[{"collection": "ScopedUnionProducts", "q": "*", "query_by": "title"}]"#);
    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok());
    assert_eq!(5, json_res["hits"].size());
    assert_eq!("0", json_res["hits"][0]["document"]["id"]);
    assert!(json_res["hits"][0]["curated"].b());
    json_res.clear();

    let scoped_filter_key = ts_auth::generate_scoped_search_key(&parent_key.value, r#"{"filter_by":"price:<10"}"#);
    let authed = auth.authenticate(
        "documents:search",
        &[ts_auth::CollectionKey::new("ScopedUnionProducts", scoped_filter_key)],
        &(),
    );
    assert!(authed.is_some());
    embedded_params = authed.unwrap().into_iter().map(Value::Object).collect();

    req_params = params(&[("page", "1"), ("per_page", "100")]);
    searches = parse(
        r#"[{"collection": "ScopedUnionProducts", "q": "*", "query_by": "title", "pinned_hits": "49:1", "filter_by": "price:>=0"}]"#,
    );
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok());
    assert_eq!(10, json_res["hits"].size());
    assert_eq!(10, json_res["found"]);
    for hit in json_res["hits"].as_array().unwrap() {
        assert_ne!("49", hit["document"]["id"]);
    }
    json_res.clear();
    req_params.clear();
}

#[test]
fn Sorting() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    setupNumericArrayCollection(&env);
    setupBoolCollection(&env);

    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title",
                        "sort_by": "rating:desc"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name",
                        "sort_by": "rating:desc"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"]); // 5 documents from `coll_array_fields` and 5 documents from `coll_bool`.
    assert_eq!(15, json_res["out_of"]);
    assert_eq!(10 as usize, json_res["hits"].size());
    assert_eq!("1", json_res["hits"][0]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][0]["document"]["name"]);
    assert_eq!(9.999, json_res["hits"][0]["document"]["rating"]);

    assert_eq!("1", json_res["hits"][1]["document"]["id"]);
    assert_eq!("The Godfather", json_res["hits"][1]["document"]["title"]);
    assert_eq!(9.9, json_res["hits"][1]["document"]["rating"]);

    assert_eq!("3", json_res["hits"][2]["document"]["id"]);
    assert_eq!("The Schindler's List", json_res["hits"][2]["document"]["title"]);
    assert_eq!(9.8, json_res["hits"][2]["document"]["rating"]);

    assert_eq!("4", json_res["hits"][3]["document"]["id"]);
    assert_eq!("The Wizard of Oz", json_res["hits"][3]["document"]["title"]);
    assert_eq!(8.9, json_res["hits"][3]["document"]["rating"]);

    assert_eq!("2", json_res["hits"][4]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][4]["document"]["name"]);
    assert_eq!(7.812, json_res["hits"][4]["document"]["rating"]);

    assert_eq!("4", json_res["hits"][5]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][5]["document"]["name"]);
    assert_eq!(5.5, json_res["hits"][5]["document"]["rating"]);

    assert_eq!("9", json_res["hits"][6]["document"]["id"]);
    assert_eq!("The Legend of the Titanic", json_res["hits"][6]["document"]["title"]);
    assert_eq!(2.0, json_res["hits"][6]["document"]["rating"]);

    assert_eq!("2", json_res["hits"][7]["document"]["id"]);
    assert_eq!("Daniel the Wizard", json_res["hits"][7]["document"]["title"]);
    assert_eq!(1.6, json_res["hits"][7]["document"]["rating"]);

    assert_eq!("0", json_res["hits"][8]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][8]["document"]["name"]);
    assert_eq!(1.09, json_res["hits"][8]["document"]["rating"]);

    assert_eq!("3", json_res["hits"][9]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][9]["document"]["name"]);
    assert_eq!(0.0, json_res["hits"][9]["document"]["rating"]);
    json_res.clear();
    req_params.clear();

    searches = parse(
        r#"[
                    {
                        "collection": "coll_bool",
                        "q": "the",
                        "query_by": "title",
                        "sort_by": "rating:asc"
                    },
                    {
                        "collection": "coll_array_fields",
                        "q": "Jeremy",
                        "query_by": "name",
                        "sort_by": "rating:asc"
                    }
                ]"#,
    );
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"]); // 5 documents from `coll_array_fields` and 5 documents from `coll_bool`.
    assert_eq!(15, json_res["out_of"]);
    assert_eq!(10 as usize, json_res["hits"].size());
    assert_eq!("3", json_res["hits"][0]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][0]["document"]["name"]);
    assert_eq!(0.0, json_res["hits"][0]["document"]["rating"]);

    assert_eq!("0", json_res["hits"][1]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][1]["document"]["name"]);
    assert_eq!(1.09, json_res["hits"][1]["document"]["rating"]);

    assert_eq!("2", json_res["hits"][2]["document"]["id"]);
    assert_eq!("Daniel the Wizard", json_res["hits"][2]["document"]["title"]);
    assert_eq!(1.6, json_res["hits"][2]["document"]["rating"]);

    assert_eq!("9", json_res["hits"][3]["document"]["id"]);
    assert_eq!("The Legend of the Titanic", json_res["hits"][3]["document"]["title"]);
    assert_eq!(2.0, json_res["hits"][3]["document"]["rating"]);

    assert_eq!("4", json_res["hits"][4]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][4]["document"]["name"]);
    assert_eq!(5.5, json_res["hits"][4]["document"]["rating"]);

    assert_eq!("2", json_res["hits"][5]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][5]["document"]["name"]);
    assert_eq!(7.812, json_res["hits"][5]["document"]["rating"]);

    assert_eq!("4", json_res["hits"][6]["document"]["id"]);
    assert_eq!("The Wizard of Oz", json_res["hits"][6]["document"]["title"]);
    assert_eq!(8.9, json_res["hits"][6]["document"]["rating"]);

    assert_eq!("3", json_res["hits"][7]["document"]["id"]);
    assert_eq!("The Schindler's List", json_res["hits"][7]["document"]["title"]);
    assert_eq!(9.8, json_res["hits"][7]["document"]["rating"]);

    assert_eq!("1", json_res["hits"][8]["document"]["id"]);
    assert_eq!("The Godfather", json_res["hits"][8]["document"]["title"]);
    assert_eq!(9.9, json_res["hits"][8]["document"]["rating"]);

    assert_eq!("1", json_res["hits"][9]["document"]["id"]);
    assert_eq!("Jeremy Howard", json_res["hits"][9]["document"]["name"]);
    assert_eq!(9.999, json_res["hits"][9]["document"]["rating"]);
    json_res.clear();
    req_params.clear();
}

#[test]
fn PinnedHits() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "Cars",
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );

    let mut schema_json2 = parse(
        r#"{
                "name": "Watches",
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "name": "Black McLaren"
            }"#,
        ),
        parse(
            r#"{
                "name": "Black Lamborghini"
            }"#,
        ),
        parse(
            r#"{
                "name": "Black Buggati"
            }"#,
        ),
        parse(
            r#"{
                "name": "Black Rolex"
            }"#,
        ),
        parse(
            r#"{
                "name": "Black Tissot"
            }"#,
        ),
        parse(
            r#"{
                "name": "Black Rado"
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut coll = collection_create_op.get();
    for i in 0..3 {
        let mut json = documents[i].clone();
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    collection_create_op = env.create_collection_json(schema_json2.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    coll = collection_create_op.get();
    for i in 3..6 {
        let mut json = documents[i].clone();
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[(&*("pinned_hits"), &*("1:1"))]);
    embedded_params = json_vec(2, json!({}));

    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "black",
                        "query_by": "name"
                    },
                    {
                        "collection": "Watches",
                        "q": "black",
                        "query_by": "name"
                    }
                ]"#,
    );
    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(6, json_res["found"]);
    assert_eq!(6, json_res["out_of"]);
    assert_eq!(6 as usize, json_res["hits"].size());
    assert_eq!("1", json_res["hits"][0]["document"]["id"]); //any one id will be pinned incase of same ids across multiple collections
    assert_eq!("2", json_res["hits"][1]["document"]["id"]);
    assert_eq!("0", json_res["hits"][2]["document"]["id"]);
    assert_eq!("2", json_res["hits"][3]["document"]["id"]);
    assert_eq!("0", json_res["hits"][4]["document"]["id"]);
    assert_eq!("1", json_res["hits"][5]["document"]["id"]);

    //with different id across collections
    let mut schema_json3 = parse(
        r#"{
                "name": "Cars2",
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );

    let mut schema_json4 = parse(
        r#"{
                "name": "Watches2",
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );

    documents = vec![
        parse(
            r#"{
                "id": "C0",
                "name": "Black McLaren"
            }"#,
        ),
        parse(
            r#"{
                "id": "C1",
                "name": "Black Lamborghini"
            }"#,
        ),
        parse(
            r#"{
                "id": "C2",
                "name": "Black Buggati"
            }"#,
        ),
        parse(
            r#"{
                "id": "W0",
                "name": "Black Rolex"
            }"#,
        ),
        parse(
            r#"{
                "id": "W1",
                "name": "Black Tissot"
            }"#,
        ),
        parse(
            r#"{
                "id": "W2",
                "name": "Black Rado"
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json3.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    coll = collection_create_op.get();
    for i in 0..3 {
        let mut json = documents[i].clone();
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    collection_create_op = env.create_collection_json(schema_json4.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    coll = collection_create_op.get();
    for i in 3..6 {
        let mut json = documents[i].clone();
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[(&*("pinned_hits"), &*("C1:1"))]);

    searches = parse(
        r#"[
                    {
                        "collection": "Cars2",
                        "q": "black",
                        "query_by": "name"
                    },
                    {
                        "collection": "Watches2",
                        "q": "black",
                        "query_by": "name"
                    }
                ]"#,
    );
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(6, json_res["found"]);
    assert_eq!(6, json_res["out_of"]);
    assert_eq!(6 as usize, json_res["hits"].size());
    assert_eq!("C1", json_res["hits"][0]["document"]["id"]); //with unique ids, given ids will be pinned
    assert_eq!("C2", json_res["hits"][1]["document"]["id"]);
    assert_eq!("C0", json_res["hits"][2]["document"]["id"]);
    assert_eq!("W2", json_res["hits"][3]["document"]["id"]);
    assert_eq!("W1", json_res["hits"][4]["document"]["id"]);
    assert_eq!("W0", json_res["hits"][5]["document"]["id"]);
}

#[test]
fn CurationIncludesShouldNotCollapseInUnion() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "Events",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();

    assert!(coll.add(r#"{"id":"0","title":"2026 NCAA Tournament Winner"}"#).ok());
    assert!(coll.add(r#"{"id":"1","title":"2026 Women's NCAA Tournament Winner"}"#).ok());
    assert!(coll.add(r#"{"id":"2","title":"March Madness Sweet 16"}"#).ok());

    let mut curation_manager = env.curation_manager();
    curation_manager.init_store(store);
    let mut upsert_set = json!([
        json!({"id": "march-madness", "rule": {"query": "march madness", "match": curation_t::MATCH_CONTAINS}, "includes": json!([json!({"id": "0", "position": 1}), json!({"id": "1", "position": 2})])})
    ]);
    assert!(curation_manager.upsert_curation_set("events_curations", upsert_set).ok());
    assert!(coll.set_curation_sets(["events_curations"]).ok());

    req_params = params(&[]);
    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "Events",
                        "q": "march madness",
                        "query_by": "title"
                    },
                    {
                        "collection": "Events",
                        "q": "march madness",
                        "query_by": "title"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());

    assert_eq!(3, json_res["found"].i());
    assert_eq!(3 as usize, json_res["hits"].size());
    assert!(json_res["hits"][0]["curated"].b());
    assert!(json_res["hits"][1]["curated"].b());
    assert_eq!("0", json_res["hits"][0]["document"]["id"]);
    assert_eq!("1", json_res["hits"][1]["document"]["id"]);
}

#[test]
fn RemoveDuplicatesShouldDeduplicateAcrossCuratedAndRawUnionHits() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "Events",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();

    assert!(coll.add(r#"{"id":"0","title":"march madness winner"}"#).ok());
    assert!(coll.add(r#"{"id":"1","title":"regular season recap"}"#).ok());

    let mut curation_manager = env.curation_manager();
    curation_manager.init_store(store);
    let mut upsert_set = json!([
        json!({"id": "march-madness", "rule": {"query": "march madness", "match": curation_t::MATCH_EXACT}, "includes": json!([json!({"id": "0", "position": 1})])})
    ]);
    assert!(curation_manager.upsert_curation_set("events_curations", upsert_set).ok());
    assert!(coll.set_curation_sets(["events_curations"]).ok());

    req_params = params(&[(&*("remove_duplicates"), &*("true"))]);
    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "Events",
                        "q": "march madness",
                        "query_by": "title"
                    },
                    {
                        "collection": "Events",
                        "q": "winner",
                        "query_by": "title"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());

    assert_eq!(1, json_res["found"].i());
    assert_eq!(1 as usize, json_res["hits"].size());
    assert_eq!("0", json_res["hits"][0]["document"]["id"]);
}

#[test]
fn RemoveDuplicatesShouldNotLeakCuratedRawDuplicateToLaterPages() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "Events",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();

    assert!(coll.add(r#"{"id":"0","title":"march madness winner"}"#).ok());
    assert!(coll.add(r#"{"id":"1","title":"april recap"}"#).ok());

    let mut curation_manager = env.curation_manager();
    curation_manager.init_store(store);
    let mut upsert_set = json!([
        json!({"id": "march-madness", "rule": {"query": "march madness", "match": curation_t::MATCH_EXACT}, "includes": json!([json!({"id": "0", "position": 1})])})
    ]);
    assert!(curation_manager.upsert_curation_set("events_curations", upsert_set).ok());
    assert!(coll.set_curation_sets(["events_curations"]).ok());

    req_params = params(&[(&*("remove_duplicates"), &*("true")), (&*("per_page"), &*("1")), (&*("page"), &*("1"))]);
    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "Events",
                        "q": "march madness",
                        "query_by": "title"
                    },
                    {
                        "collection": "Events",
                        "q": "winner",
                        "query_by": "title"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res["found"].i());
    assert_eq!(1 as usize, json_res["hits"].size());
    assert_eq!("0", json_res["hits"][0]["document"]["id"]);

    req_params.insert(("page").to_string(), ("2").into());
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res["found"].i());
    assert!(json_res["hits"].empty());
}

#[test]
fn HybridSearchHasVectorDistance() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "name", "type": "string"},
            {
                "name": "vec",
                "type": "float[]",
                "embed": {
                    "from": ["name"],
                    "model_config": {
                        "model_name": "ts/e5-small"
                    }
                }
            }
        ]
    }"#,
    );

    let mut schema2 = schema.clone();
    schema2["name"] = json!("coll2");
    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut collection_create_op2 = env.create_collection_json(schema2.clone());
    assert!(collection_create_op2.ok(), "{}", collection_create_op2.error());

    // index docs
    let mut doc1 = parse(r#"{"name": "hello" }"#);
    let mut coll1 = collection_create_op.get();
    let mut add_op1 = coll1.add(doc1.dump());
    assert!(add_op1.ok(), "{}", add_op1.error());

    let mut doc2 = parse(r#"{"name": "world" }"#);
    let mut coll2 = collection_create_op2.get();
    let mut add_op2 = coll2.add(doc2.dump());
    assert!(add_op2.ok(), "{}", add_op2.error());

    // Do union search with hybrid search
    req_params = params(&[(&*("q"), &*("hello"))]);
    let mut embedded_params = json_vec(2, json!({}));

    let mut searches = parse(
        r#"[
        {
            "collection": "coll1",
            "query_by": "name, vec"
        },
        {
            "collection": "coll2",
            "query_by": "name, vec"
        }
    ]"#,
    );
    let mut json_res = json!({});

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());

    assert_eq!(2 as usize, json_res["hits"].size());
    assert_eq!("coll1", json_res["hits"][0]["collection"]);
    assert_eq!("coll2", json_res["hits"][1]["collection"]);
    assert!(json_res["hits"][0].contains("vector_distance"));
    assert!(json_res["hits"][1].contains("vector_distance"));
}

#[test]
fn RemoveDuplicatesWithUnion() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "name", "type": "string"}
        ]
    }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll1 = collection_create_op.get();

    let mut doc = parse(r#"{"name": "anti dandruff shampoo" }"#);
    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    doc = parse(r#"{"name": "sliky hair shampoo" }"#);
    add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    req_params = params(&[(&*("remove_duplicates"), &*("true"))]);
    let mut embedded_params = json_vec(4, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "coll1",
                        "q": "shampoo",
                        "query_by": "name"
                    },
                    {
                        "collection": "coll1",
                        "q": "dandruff",
                        "query_by": "name"
                    },
                    {
                        "collection": "coll1",
                        "q": "silky",
                        "query_by": "name"
                    },
                    {
                        "collection": "coll1",
                        "q": "hair",
                        "query_by": "name"
                    }
                ]"#,
    );

    //default to remove duplicates
    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(2, json_res["found"].i());
    assert_eq!(2 as usize, json_res["hits"].size());
    assert_eq!("1", json_res["hits"][0]["document"]["id"]);
    assert_eq!("0", json_res["hits"][1]["document"]["id"]);

    //should explicitly set to false if not intending to remove duplicates
    req_params = params(&[(&*("remove_duplicates"), &*("false"))]);
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts, false);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(5, json_res["found"].i());
    assert_eq!(5 as usize, json_res["hits"].size());
    assert_eq!("1", json_res["hits"][0]["document"]["id"]);
    assert_eq!("0", json_res["hits"][1]["document"]["id"]);
    assert_eq!("0", json_res["hits"][2]["document"]["id"]);
    assert_eq!("1", json_res["hits"][3]["document"]["id"]);
    assert_eq!("1", json_res["hits"][4]["document"]["id"]);
}

#[test]
fn GroupingWithUnions() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "category", "type": "string", "facet": true},
            {"name": "fieldId", "type": "int32"}
        ]
    }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll1 = collection_create_op.get();

    let mut doc = json!({});
    doc["name"] = json!("Head & Shoulders");
    doc["category"] = json!("Shampoo");
    doc["fieldId"] = json!(0);
    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    doc["name"] = json!("Dove");
    doc["category"] = json!("Shampoo");
    doc["fieldId"] = json!(1);
    add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    doc["name"] = json!("Heads Up");
    doc["category"] = json!("Shampoo");
    doc["fieldId"] = json!(2);
    add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "coll1",
                        "q": "head",
                        "query_by": "name",
                        "group_by": "category"
                    },
                    {
                        "collection": "coll1",
                        "q": "do",
                        "query_by": "name",
                        "group_by": "category"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(2, json_res["found"].i());
    assert_eq!(2 as usize, json_res["grouped_hits"].size());

    assert_eq!(2, json_res["grouped_hits"][0]["found"].i());
    assert_eq!("Shampoo", json_res["grouped_hits"][0]["group_key"][0]);
    assert_eq!("0", json_res["grouped_hits"][0]["hits"][0]["document"]["id"]);

    assert_eq!(1, json_res["grouped_hits"][1]["found"].i());
    assert_eq!("Shampoo", json_res["grouped_hits"][1]["group_key"][0]);
    assert_eq!("1", json_res["grouped_hits"][1]["hits"][0]["document"]["id"]);

    //uneven searches
    searches = parse(
        r#"[
                    {
                        "collection": "coll1",
                        "q": "heads",
                        "query_by": "name"
                    },
                    {
                        "collection": "coll1",
                        "q": "dov",
                        "query_by": "name",
                        "group_by": "category"
                    }
                ]"#,
    );

    req_params.clear();
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!("Invalid group_by searches count. All searches with union search should be uniform.", json_res["error"]);
}

#[test]
fn UnionRemoveDuplicatesFoundCountShouldBePageInvariant() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "name", "type": "string"}
        ]
    }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll1 = collection_create_op.get();

    for i in 0..300 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["name"] = json!(format!("{}{}", "ghost monster item ", (i).to_string()));
        let mut add_op = coll1.add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "coll1",
                        "q": "ghost",
                        "query_by": "name"
                    },
                    {
                        "collection": "coll1",
                        "q": "monster",
                        "query_by": "name"
                    }
                ]"#,
    );

    req_params = params(&[(&*("remove_duplicates"), &*("true")), (&*("per_page"), &*("10")), (&*("page"), &*("1"))]);

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(300, json_res["found"].i());

    req_params.insert(("page").to_string(), ("2").into());
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(300, json_res["found"].i());
}

#[test]
fn FacetingWithUnion() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema_json_countries = parse(
        r#"{
                "name": "Countries",
                "fields": [
                    {"name": "country_id", "type": "string"},
                    {"name": "country_name", "type": "string", "facet": true}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json_countries.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut countries: Vec<Value> = vec![
        parse(
            r#"{
                "country_id": "ENG",
                "country_name": "England"
            }"#,
        ),
        parse(
            r#"{
                "country_id": "ITA",
                "country_name": "Italy"
            }"#,
        ),
        parse(
            r#"{
                "country_id": "USA",
                "country_name": "United States"
            }"#,
        ),
        parse(
            r#"{
                "country_id": "GER",
                "country_name": "Germany"
            }"#,
        ),
        parse(
            r#"{
                "country_id": "SUI",
                "country_name": "Switzerland"
            }"#,
        ),
        parse(
            r#"{
                "country_id": "FRA",
                "country_name": "France"
            }"#,
        ),
    ];

    let mut coll_countries = collection_create_op.get();
    for i in 0..6 {
        let mut json = countries[i].clone();
        let mut add_op = coll_countries.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut schema_json = parse(
        r#"{
                "name": "Cars",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "country", "type": "string", "facet": true},
                    {"name": "rating", "type": "float", "facet": true},
                    {"name": "country_id", "type": "string", "facet": true, "reference": "Countries.country_id"}
                ]
            }"#,
    );

    let mut schema_json2 = parse(
        r#"{
                "name": "Watches",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "country", "type": "string", "facet": true},
                    {"name": "rating", "type": "float", "facet":true},
                    {"name": "country_id", "type": "string", "facet": true, "reference": "Countries.country_id"}
                ]
            }"#,
    );

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "name": "McLaren",
                "country" : "England",
                "country_id": "ENG",
                "rating": 4.4
            }"#,
        ),
        parse(
            r#"{
                "name": "Lamborghini",
                "country" : "Italy",
                "country_id": "ITA",
                "rating": 4.7
            }"#,
        ),
        parse(
            r#"{
                "name": "Ford",
                "country" : "United States",
                "country_id": "USA",
                "rating": 4.1
            }"#,
        ),
        parse(
            r#"{
                "name": "BMW",
                "country" : "Germany",
                "country_id": "GER",
                "rating": 4.8
            }"#,
        ),
        parse(
            r#"{
                "name": "Audi",
                "country" : "Germany",
                "country_id": "GER",
                "rating": 4.5
            }"#,
        ),
        parse(
            r#"{
                "name": "Rado",
                "country" : "Switzerland",
                "country_id": "SUI",
                "rating": 4.2
            }"#,
        ),
        parse(
            r#"{
                "name": "Tissot",
                "country" : "Switzerland",
                "country_id": "SUI",
                "rating": 4.8
            }"#,
        ),
        parse(
            r#"{
                "name": "Cartier",
                "country" : "France",
                "country_id": "FRA",
                "rating": 4.1
            }"#,
        ),
        parse(
            r#"{
                "name": "Panerai",
                "country" : "Italy",
                "country_id": "ITA",
                "rating": 4.4
            }"#,
        ),
        parse(
            r#"{
                "name": "A. Lange & Sohne",
                "country" : "Germany",
                "country_id": "GER",
                "rating": 4.7
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut coll = collection_create_op.get();
    for i in 0..5 {
        let mut json = documents[i].clone();
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    collection_create_op = env.create_collection_json(schema_json2.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    coll = collection_create_op.get();
    for i in 5..10 {
        let mut json = documents[i].clone();
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    embedded_params = json_vec(2, json!({}));

    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "country"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"].i());
    assert_eq!(10 as usize, json_res["hits"].size());

    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("country", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(6 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!(6, json_res["facet_counts"][0]["stats"]["total_values"]);

    assert_eq!("Germany", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(3, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Switzerland", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("Italy", json_res["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][2]["count"].i());
    assert_eq!("United States", json_res["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][3]["count"].i());
    assert_eq!("France", json_res["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][4]["count"].i());
    assert_eq!("England", json_res["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][5]["count"].i());

    //multple facet fields
    req_params.clear();
    json_res.clear();

    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country, rating"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "country, rating"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"].i());
    assert_eq!(10 as usize, json_res["hits"].size());
    assert_eq!(2 as usize, json_res["facet_counts"].size());

    assert_eq!("rating", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(6 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!(6, json_res["facet_counts"][0]["stats"]["total_values"]);
    assert_eq!("4.8", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("4.7", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("4.4", json_res["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][2]["count"].i());
    assert_eq!("4.1", json_res["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][3]["count"].i());
    assert_eq!("4.5", json_res["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][4]["count"].i());
    assert_eq!("4.2", json_res["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][5]["count"].i());

    assert_eq!("country", json_res["facet_counts"][1]["field_name"]);
    assert_eq!(6 as usize, json_res["facet_counts"][1]["counts"].size());
    assert_eq!(6, json_res["facet_counts"][1]["stats"]["total_values"]);
    assert_eq!("Germany", json_res["facet_counts"][1]["counts"][0]["value"]);
    assert_eq!(3, json_res["facet_counts"][1]["counts"][0]["count"].i());
    assert_eq!("Switzerland", json_res["facet_counts"][1]["counts"][1]["value"]);
    assert_eq!(2, json_res["facet_counts"][1]["counts"][1]["count"].i());
    assert_eq!("Italy", json_res["facet_counts"][1]["counts"][2]["value"]);
    assert_eq!(2, json_res["facet_counts"][1]["counts"][2]["count"].i());
    assert_eq!("United States", json_res["facet_counts"][1]["counts"][3]["value"]);
    assert_eq!(1, json_res["facet_counts"][1]["counts"][3]["count"].i());
    assert_eq!("France", json_res["facet_counts"][1]["counts"][4]["value"]);
    assert_eq!(1, json_res["facet_counts"][1]["counts"][4]["count"].i());
    assert_eq!("England", json_res["facet_counts"][1]["counts"][5]["value"]);
    assert_eq!(1, json_res["facet_counts"][1]["counts"][5]["count"].i());

    //range facets
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "rating(great:[4, 4.5], exceptional:[4.5, 5])"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "rating(great:[4, 4.5], exceptional:[4.5, 5])"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"].i());
    assert_eq!(10 as usize, json_res["hits"].size());

    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("rating", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(2 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!(2, json_res["facet_counts"][0]["stats"]["total_values"]);

    assert_eq!("great", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(5, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("exceptional", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(5, json_res["facet_counts"][0]["counts"][1]["count"].i());

    //facet sorting by alpha asc
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country(sort_by:_alpha:asc)"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "country(sort_by:_alpha:asc)"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("country", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(6 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!(6, json_res["facet_counts"][0]["stats"]["total_values"]);

    assert_eq!("England", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("France", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("Germany", json_res["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!(3, json_res["facet_counts"][0]["counts"][2]["count"].i());
    assert_eq!("Italy", json_res["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][3]["count"].i());
    assert_eq!("Switzerland", json_res["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][4]["count"].i());
    assert_eq!("United States", json_res["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][5]["count"].i());

    //facet sorting by alpha desc
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country(sort_by:_alpha:desc)"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "country(sort_by:_alpha:desc)"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("country", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(6 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!(6, json_res["facet_counts"][0]["stats"]["total_values"]);

    assert_eq!("United States", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Switzerland", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("Italy", json_res["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][2]["count"].i());
    assert_eq!("Germany", json_res["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!(3, json_res["facet_counts"][0]["counts"][3]["count"].i());
    assert_eq!("France", json_res["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][4]["count"].i());
    assert_eq!("England", json_res["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][5]["count"].i());

    // facet with reference - join on faceted fields and get response
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(country_name)"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(country_name)"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"].i());
    assert_eq!(10 as usize, json_res["hits"].size());

    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("$Countries(country_name)", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(6 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!(6, json_res["facet_counts"][0]["stats"]["total_values"]);

    assert_eq!("Italy", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Germany", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("United States", json_res["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][2]["count"].i());
    assert_eq!("Switzerland", json_res["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][3]["count"].i());
    assert_eq!("France", json_res["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][4]["count"].i());
    assert_eq!("England", json_res["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][5]["count"].i());

    let mut symlink_op = env.upsert_symlink("Countries_alias", "Countries");
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    // joined facets using an alias and the canonical collection name should merge into one runtime facet
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(country_name)"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "filter_by": "$Countries_alias(id:*)",
                        "facet_by": "$Countries_alias(country_name)"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("$Countries(country_name)", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(6 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!(6, json_res["facet_counts"][0]["stats"]["total_values"]);

    assert_eq!("Italy", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Germany", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("United States", json_res["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][2]["count"].i());
    assert_eq!("Switzerland", json_res["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][3]["count"].i());
    assert_eq!("France", json_res["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][4]["count"].i());
    assert_eq!("England", json_res["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][5]["count"].i());
}

#[test]
fn FacetingWithUnionsValidation() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "Cars",
                "fields": [
                    {"name": "name", "type": "string", "facet": true},
                    {"name": "country", "type": "string", "facet": true},
                    {"name": "rating", "type": "float", "facet": true},
                    {"name" : "country_id", "type": "string", "reference": "Countries.country_id"},
                    {"name" : "region_id", "type": "string", "reference": "Region.region_id"}
                ]
            }"#,
    );

    let mut schema_json2 = parse(
        r#"{
                "name": "Watches",
                "fields": [
                    {"name": "name", "type": "string", "facet": true},
                    {"name": "country", "type": "string", "facet": true},
                    {"name": "rating", "type": "float", "facet":true},
                    {"name" : "country_id", "type": "string", "reference": "Countries.country_id"}
                ]
            }"#,
    );

    let mut schema_json3 = parse(
        r#"{
                "name": "Countries",
                "fields": [
                    {"name": "country_id", "type": "string"},
                    {"name": "name", "type": "string", "facet": true}
                ]
            }"#,
    );

    let mut schema_json4 = parse(
        r#"{
                "name": "Region",
                "fields": [
                    {"name": "region_id", "type": "string", "facet": true},
                    {"name": "name", "type": "string", "facet": true}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    collection_create_op = env.create_collection_json(schema_json2.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    collection_create_op = env.create_collection_json(schema_json3.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    collection_create_op = env.create_collection_json(schema_json4.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut symlink_op = env.upsert_symlink("Countries_alias", "Countries");
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    embedded_params = json_vec(2, json!({}));
    //facet query should be uniform across all faceted searches
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "country",
                        "facet_query" : "country: Switz"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!("`facet_query` should be uniform across searches for faceting with union search.", json_res["error"]);

    // facet startegy should be uniform
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country",
                        "facet_strategy": "exhaustive"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "country",
                        "facet_strategy": "top_values"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!("`facet_strategy` should be uniform across searches for faceting with union search.", json_res["error"]);

    // facet field should be uniform
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "rating",
                        "facet_strategy": "top_values"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "rating(great:[4, 4.5], exceptional:[4.5, 5])",
                        "facet_strategy": "top_values"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!("facet fields should be uniform across searches for faceting with union search.", json_res["error"]);

    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "rating(average:[4, 4.5], best:[4.5, 5])",
                        "facet_strategy": "top_values"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "rating(great:[4, 4.5], exceptional:[4.5, 5])",
                        "facet_strategy": "top_values"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!("facet fields should be uniform across searches for faceting with union search.", json_res["error"]);

    // facet return parent should be consistent across searches
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "rating, country",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "country"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "rating, country",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "country, rating"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!(
        "`facet_return_parent` should be uniform across searches for faceting with union search.",
        json_res["error"]
    );

    // facet_return_parent should be validated after wildcard normalization
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "cou*"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "country",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "country"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(0, json_res.count("code"));
    assert_eq!(0, json_res.count("error"));

    // canonical and alias-based joined facets should be treated as the same facet shape
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(name)",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "name"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "filter_by": "$Countries_alias(id:*)",
                        "facet_by": "$Countries_alias(name)",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "name"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(0, json_res.count("code"));
    assert_eq!(0, json_res.count("error"));

    // joined reference facets should use the referenced field name for parent-return validation
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(name)",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "name"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(name)",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "name"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(0, json_res.count("code"));
    assert_eq!(0, json_res.count("error"));

    // joined reference facet mismatch should still fail the uniformity check
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(name)",
                        "facet_strategy": "top_values",
                        "facet_return_parent": "name"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(name)",
                        "facet_strategy": "top_values"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(400, json_res["code"]);
    assert_eq!(1, json_res.count("error"));
    assert_eq!(
        "`facet_return_parent` should be uniform across searches for faceting with union search.",
        json_res["error"]
    );

    // a local facet and a joined facet with the same field name should still be treated as distinct facets
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "name, $Countries(name)",
                        "facet_strategy": "top_values"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "name, $Countries(name)",
                        "facet_strategy": "top_values"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(0, json_res.count("code"));
    assert_eq!(0, json_res.count("error"));

    // if facet fields are different then it's alright
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country",
                        "facet_strategy": "top_values"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "rating(great:[4, 4.5], exceptional:[4.5, 5])",
                        "facet_strategy": "top_values"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(0, json_res.count("code"));
    assert_eq!(0, json_res.count("error"));

    //reference facets fails if not sharing common joined collection
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "filter_by": "$Region(id:*)",
                        "facet_by": "$Region(region_id)"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "filter_by": "$Region(id:*)",
                        "facet_by": "$Region(region_id)"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(1, json_res.count("error"));

    //fields different sort params
    req_params.clear();
    json_res.clear();
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "facet_by": "country(sort_by:_alpha:desc)"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "facet_by": "country(sort_by:_alpha:asc)"
                    }
                ]"#,
    );

    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, json_res.count("code"));
    assert_eq!(1, json_res.count("error"));
}

#[test]
fn FacetingWithUnionsShouldMergeAliasAndCanonicalJoinedFacetResults() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut cars_schema = parse(
        r#"{
        "name": "Cars",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "country_id", "type": "string", "reference": "Countries.country_id"}
        ]
    }"#,
    );

    let mut watches_schema = parse(
        r#"{
        "name": "Watches",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "country_id", "type": "string", "reference": "Countries.country_id"}
        ]
    }"#,
    );

    let mut countries_schema = parse(
        r#"{
        "name": "Countries",
        "fields": [
            {"name": "country_id", "type": "string"},
            {"name": "name", "type": "string", "facet": true}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(cars_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut cars = create_op.get();

    create_op = env.create_collection_json(watches_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut watches = create_op.get();

    create_op = env.create_collection_json(countries_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut countries = create_op.get();

    let mut symlink_op = env.upsert_symlink("Countries_alias", "Countries");
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    assert!(countries.add(r#"{"id":"country_1_doc","country_id":"country_1","name":"USA"}"#).ok());
    assert!(countries.add(r#"{"id":"country_2_doc","country_id":"country_2","name":"Japan"}"#).ok());

    assert!(cars.add(r#"{"id":"car_1","name":"Sedan","country_id":"country_1"}"#).ok());
    assert!(cars.add(r#"{"id":"car_2","name":"Coupe","country_id":"country_2"}"#).ok());
    assert!(watches.add(r#"{"id":"watch_1","name":"Field","country_id":"country_1"}"#).ok());

    req_params.clear();
    json_res.clear();
    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "Cars",
                        "q": "*",
                        "filter_by": "$Countries(id:*)",
                        "facet_by": "$Countries(name)"
                    },
                    {
                        "collection": "Watches",
                        "q": "*",
                        "filter_by": "$Countries_alias(id:*)",
                        "facet_by": "$Countries_alias(name)"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(0, json_res.count("code"));
    assert_eq!(0, json_res.count("error"));
    assert_eq!(3, json_res["found"].i());
    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("$Countries(name)", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(2 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!(2, json_res["facet_counts"][0]["stats"]["total_values"]);

    assert_eq!("USA", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Japan", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][1]["count"].i());
}

#[test]
fn FacetingWithUnionsShouldNormalizeFacetReturnParentPrefixes() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut paints_schema_a = parse(
        r#"{
        "name": "PaintsA",
        "enable_nested_fields": true,
        "fields": [
            {"name": "value.color", "type": "string", "facet": true},
            {"name": "value.r", "type": "int32", "facet": true},
            {"name": "value.g", "type": "int32", "facet": true},
            {"name": "value.b", "type": "int32", "facet": true}
        ]
    }"#,
    );

    let mut paints_schema_b = paints_schema_a.clone();
    paints_schema_b["name"] = json!("PaintsB");

    let mut create_op = env.create_collection_json(paints_schema_a.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut paints_a = create_op.get();

    create_op = env.create_collection_json(paints_schema_b.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut paints_b = create_op.get();

    assert!(
        paints_a
            .add(
                r#"{
        "id": "paint_a_red",
        "value": {"color": "red", "r": 255, "g": 0, "b": 0}
    }"#
            )
            .ok()
    );
    assert!(
        paints_a
            .add(
                r#"{
        "id": "paint_a_blue",
        "value": {"color": "blue", "r": 0, "g": 0, "b": 255}
    }"#
            )
            .ok()
    );
    assert!(
        paints_b
            .add(
                r#"{
        "id": "paint_b_red",
        "value": {"color": "red", "r": 255, "g": 0, "b": 0}
    }"#
            )
            .ok()
    );

    req_params.clear();
    json_res.clear();
    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {
                        "collection": "PaintsA",
                        "q": "*",
                        "facet_by": "value.color",
                        "facet_return_parent": "value.*"
                    },
                    {
                        "collection": "PaintsB",
                        "q": "*",
                        "facet_by": "value.color",
                        "facet_return_parent": "value.color"
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(0, json_res.count("code"));
    assert_eq!(0, json_res.count("error"));
    assert_eq!(3, json_res["found"].i());
    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("value.color", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(2 as usize, json_res["facet_counts"][0]["counts"].size());

    assert_eq!("red", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(2, json_res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!(
        "{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}",
        json_res["facet_counts"][0]["counts"][0]["parent"].dump()
    );
    assert_eq!("blue", json_res["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(1, json_res["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!(
        "{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}",
        json_res["facet_counts"][0]["counts"][1]["parent"].dump()
    );
}

#[test]
fn UnionHighlightingUAFRaceASAN() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
    let env = Env::new();
    let create_op = env.create_collection_json(parse(
        r#"{
        "name": "union_uaf_race",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "rank", "type": "int32"}
        ]
    }"#,
    ));
    assert!(create_op.ok());
    let coll = create_op.get();

    const HOT_DOCS: usize = 8;
    const ITERATIONS: usize = 80;
    let volatile_token = "uafsentinelzzzz";
    let dense_token_phrase = vec![volatile_token; 64].join(" ");
    let build_hot_doc = |i: usize, dense_doc0: bool| json!({"id": format!("hot_{i}"), "title": if dense_doc0 && i == 0 { dense_token_phrase.clone() } else { volatile_token.to_string() }, "rank": (i + 1) as i32});
    for i in 0..HOT_DOCS {
        assert!(coll.add_with(build_hot_doc(i, true).dump(), UPSERT, "", DIRTY_VALUES::COERCE_OR_REJECT).ok());
    }

    let union_calls = AtomicUsize::new(0);
    let mutation_batches = AtomicUsize::new(0);
    let total_mutations = AtomicUsize::new(0);
    let total_mutations_during_search = AtomicUsize::new(0);
    let union_hit_count = AtomicUsize::new(0);
    let union_nonempty_highlight_count = AtomicUsize::new(0);
    let union_title_highlight_count = AtomicUsize::new(0);

    for _ in 0..ITERATIONS {
        for j in 0..HOT_DOCS {
            assert!(coll.add_with(build_hot_doc(j, false).dump(), UPSERT, "", DIRTY_VALUES::COERCE_OR_REJECT).ok());
        }
        let local_searches = parse(
            r#"[
            {"collection": "union_uaf_race", "q": "uafsentinelzzzz", "query_by": "title", "highlight_fields": "title", "sort_by": "rank:desc"},
            {"collection": "union_uaf_race", "q": "missing_token_never_indexed", "query_by": "title", "highlight_fields": "title", "sort_by": "rank:desc"}
        ]"#,
        );
        let search_done = AtomicBool::new(false);
        let search_ok = AtomicBool::new(false);
        let mut local_mutations = 0usize;
        let mut local_mutations_during_search = 0usize;
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut thread_req_params = params(&[("page", "1"), ("per_page", &HOT_DOCS.to_string())]);
                let thread_embedded_params = json_vec(2, json!({}));
                let mut thread_res = json!(null);
                let op = env.do_union(
                    &mut thread_req_params,
                    &thread_embedded_params,
                    &local_searches,
                    &mut thread_res,
                    true,
                );
                if op.ok() && thread_res["hits"].is_array() {
                    let hits = thread_res["hits"].as_array().unwrap();
                    let mut nonempty = 0;
                    let mut title = 0;
                    for hit in hits {
                        let Some(h) = hit.get("highlight").and_then(Value::as_object) else { continue };
                        if !h.is_empty() {
                            nonempty += 1;
                        }
                        match h.get("title") {
                            Some(Value::Object(t)) => {
                                let has_snippet =
                                    t.get("snippet").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
                                let has_matched =
                                    t.get("matched_tokens").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
                                if has_snippet || has_matched {
                                    title += 1;
                                }
                            }
                            Some(Value::Array(a)) if !a.is_empty() => title += 1,
                            _ => {}
                        }
                    }
                    union_hit_count.fetch_add(hits.len(), Relaxed);
                    union_nonempty_highlight_count.fetch_add(nonempty, Relaxed);
                    union_title_highlight_count.fetch_add(title, Relaxed);
                }
                search_ok.store(op.ok(), Relaxed);
                search_done.store(true, Release);
            });

            let mut dense_doc0 = false;
            for mutation_attempt in 0..512 {
                if search_done.load(Acquire) {
                    break;
                }
                dense_doc0 = !dense_doc0;
                let before = !search_done.load(Acquire);
                assert!(
                    coll.add_with(build_hot_doc(0, dense_doc0).dump(), UPSERT, "", DIRTY_VALUES::COERCE_OR_REJECT).ok()
                );
                local_mutations += 1;
                let after = !search_done.load(Acquire);
                if before && after {
                    local_mutations_during_search += 1;
                }
                if mutation_attempt % 16 == 15 {
                    std::thread::sleep(std::time::Duration::from_micros(200));
                } else {
                    std::thread::yield_now();
                }
            }
        });
        assert!(search_ok.load(Relaxed));

        assert!(coll.add_with(build_hot_doc(0, false).dump(), UPSERT, "", DIRTY_VALUES::COERCE_OR_REJECT).ok());
        local_mutations += 1;
        mutation_batches.fetch_add(1, Relaxed);
        total_mutations.fetch_add(local_mutations, Relaxed);
        total_mutations_during_search.fetch_add(local_mutations_during_search, Relaxed);
        union_calls.fetch_add(1, Relaxed);
    }

    assert!(union_calls.load(Relaxed) > 0);
    assert!(mutation_batches.load(Relaxed) > 0);
    assert!(total_mutations.load(Relaxed) > 0);
    assert!(total_mutations_during_search.load(Relaxed) > 0);
    assert!(union_hit_count.load(Relaxed) > 0);
    assert!(union_nonempty_highlight_count.load(Relaxed) > 0);
    assert!(union_title_highlight_count.load(Relaxed) > 0);
}

#[test]
fn DynamicFacetMinOccurrenceRatioShouldApplyAfterUnionMerge() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "UnionDynamicFacetsA",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "brand", "type": "string", "facet": true}
                ]
            }"#,
    );

    let mut schema_json2 = parse(
        r#"{
                "name": "UnionDynamicFacetsB",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "brand", "type": "string", "facet": true}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();

    assert!(coll.add(r#"{"id":"1","name":"A1","brand":"shared"}"#).ok());
    assert!(coll.add(r#"{"id":"2","name":"A2","brand":"shared"}"#).ok());
    assert!(coll.add(r#"{"id":"3","name":"A3","brand":"shared"}"#).ok());
    assert!(coll.add(r#"{"id":"4","name":"A4","brand":"left_only_1"}"#).ok());
    assert!(coll.add(r#"{"id":"5","name":"A5","brand":"left_only_2"}"#).ok());

    collection_create_op = env.create_collection_json(schema_json2.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    coll = collection_create_op.get();

    assert!(coll.add(r#"{"id":"1","name":"B1","brand":"shared"}"#).ok());
    assert!(coll.add(r#"{"id":"2","name":"B2","brand":"shared"}"#).ok());
    assert!(coll.add(r#"{"id":"3","name":"B3","brand":"shared"}"#).ok());
    assert!(coll.add(r#"{"id":"4","name":"B4","brand":"right_only_1"}"#).ok());
    assert!(coll.add(r#"{"id":"5","name":"B5","brand":"right_only_2"}"#).ok());

    embedded_params = json_vec(2, json!({}));
    req_params.clear();
    json_res.clear();

    searches = parse(
        r#"[
                    {
                        "collection": "UnionDynamicFacetsA",
                        "q": "*",
                        "facet_by": "*",
                        "facet_min_occurrence_ratio": 0.5
                    },
                    {
                        "collection": "UnionDynamicFacetsB",
                        "q": "*",
                        "facet_by": "*",
                        "facet_min_occurrence_ratio": 0.5
                    }
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(10, json_res["found"].i());

    // "shared" is 3/10 in each individual search and would be filtered too early by the buggy code,
    // but it is 6/10 after union merge and should therefore be returned.
    assert_eq!(1 as usize, json_res["facet_counts"].size());
    assert_eq!("brand", json_res["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, json_res["facet_counts"][0]["counts"].size());
    assert_eq!("shared", json_res["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(6, json_res["facet_counts"][0]["counts"][0]["count"].i());
}

#[test]
fn ReturnsEveryHitAcrossCollections() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    // Documents of different collections share sequence ids and must not be merged as duplicates.
    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];
    for name in ["coll_a", "coll_b"].iter() {
        let mut coll = env.create_collection(&name, 1, &fields, "").get();
        for i in 0..100 {
            assert!(coll.add(r#"{"title": "doc"}"#).ok());
        }
    }

    embedded_params = json_vec(2, json!({}));
    req_params.insert(("per_page").to_string(), ("250").into());
    searches = parse(
        r#"[
                    {"collection": "coll_a", "q": "*"},
                    {"collection": "coll_b", "q": "*"}
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(200, json_res["found"].i());
    assert_eq!(200 as usize, json_res["hits"].size());
}

#[test]
fn CuratedHitShouldNotSuppressUnrelatedRawHit() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    // The curated dedup keys must identify documents the same way the union topster does: a
    // curated document of one collection must only ever suppress its own raw duplicate, not an
    // unrelated document of another collection.
    let mut schema_json = parse(
        r#"{
                "name": "coll_curated_a",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll_a = collection_create_op.get();

    let mut schema_json_b = parse(
        r#"{
                "name": "coll_curated_b",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json_b.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll_b = collection_create_op.get();

    for i in 0..100 {
        assert!(coll_a.add(format!("{}{}{}", r#"{"id": ""#, (i).to_string(), r#"", "title": "doc"}"#)).ok());
        assert!(coll_b.add(format!("{}{}{}", r#"{"id": ""#, (i).to_string(), r#"", "title": "doc"}"#)).ok());
    }

    let mut curation_manager = env.curation_manager();
    curation_manager.init_store(store);
    let mut upsert_set = json!([
        json!({"id": "pin-99", "rule": {"query": "doc", "match": curation_t::MATCH_EXACT}, "includes": json!([json!({"id": "99", "position": 1})])})
    ]);
    assert!(curation_manager.upsert_curation_set("union_curations", upsert_set).ok());
    assert!(coll_a.set_curation_sets(["union_curations"]).ok());

    req_params = params(&[(&*("remove_duplicates"), &*("true")), (&*("per_page"), &*("250"))]);
    embedded_params = json_vec(2, json!({}));
    searches = parse(
        r#"[
                    {"collection": "coll_curated_a", "q": "doc", "query_by": "title"},
                    {"collection": "coll_curated_b", "q": "doc", "query_by": "title"}
                ]"#,
    );

    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(200, json_res["found"].i());
    assert_eq!(200 as usize, json_res["hits"].size());
    assert_eq!("99", json_res["hits"][0]["document"]["id"]);
    assert!(json_res["hits"][0]["curated"].b());
}

#[test]
fn SearchCutoffKeepsInfixMatchesFiltered() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    setupFilteredInfixCollections(&env);

    searches = parse(
        r#"[
                    {
                        "collection": "infix_0",
                        "q": "stock",
                        "query_by": "title",
                        "infix": "always",
                        "filter_by": "category:=kitchen",
                        "pinned_hits": "0:1"
                    },
                    {
                        "collection": "infix_1",
                        "q": "stock",
                        "query_by": "title",
                        "infix": "always",
                        "filter_by": "category:=kitchen",
                        "pinned_hits": "0:1"
                    }
                ]"#,
    );
    embedded_params = json_vec(2, json!({}));

    let assert_only_kitchen = |json_res: &Value| {
        for hit in json_res["hits"].iter() {
            assert_eq!("kitchen", hit["document"]["category"].s());
        }
    };

    let mut current_time = now_micros_i64();

    // Verify that the query is served by the infix index and normally returns every filtered match.
    req_params = params(&[(&*("per_page"), &*("20"))]);
    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, current_time);
    assert!(search_op.ok(), "{}", search_op.error());
    assert!(!json_res["search_cutoff"].b());
    assert_eq!(INFIX_DOCS_PER_COLLECTION, json_res["found"].i());
    assert_only_kitchen(&json_res);

    json_res.clear();
    req_params = params(&[(&*("per_page"), &*("20")), (&*("search_cutoff_ms"), &*("1"))]);
    let mut expired_start = current_time - 1000000;
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, expired_start);

    assert!(search_op.ok(), "{}", search_op.error());
    assert!(json_res["search_cutoff"].b());
    assert!((json_res["found"].i()) < (INFIX_DOCS_PER_COLLECTION));
    assert!(!json_res["hits"].empty());
    assert_only_kitchen(&json_res);
}

#[test]
fn SearchCutoffCoversEverySubSearch() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new();
    let mut embedded_params: Vec<Value> = vec![];
    let mut searches = json!(null);
    let mut json_res = json!(null);
    let now_ts = 0i64;
    let store = ();

    let mut docs_per_collection = 20;
    for name in ["cutoff_0", "cutoff_1"].iter() {
        let mut schema_json = json!({"name": name, "fields": [{"name": "title", "type": "string"}, {"name": "category", "type": "string"}]});
        let mut collection_create_op = env.create_collection_json(schema_json.clone());
        assert!(collection_create_op.ok(), "{}", collection_create_op.error());
        for i in 0..docs_per_collection {
            let mut document = json!({"title": format!("{}{}", "widget ", (i).to_string()), "category": "kitchen"});
            assert!(collection_create_op.get().add(document.dump()).ok());
        }
    }

    // Only the first sub-search has its budget spent. The second runs with the
    // default budget, so any cutoff the union reports is the first one's.
    searches = parse(
        r#"[
                    {
                        "collection": "cutoff_0",
                        "q": "widget",
                        "query_by": "title",
                        "filter_by": "category:=kitchen",
                        "search_cutoff_ms": 0
                    },
                    {
                        "collection": "cutoff_1",
                        "q": "widget",
                        "query_by": "title",
                        "filter_by": "category:=office"
                    }
                ]"#,
    );
    embedded_params = json_vec(2, json!({}));
    req_params.clear();

    // The first sub-search is cut off before it finds anything and the second
    // matches nothing, so the union has nothing to return and answers 408.
    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(!search_op.ok());
    assert_eq!(408, search_op.code());
    assert_eq!("Request Timeout", search_op.error());

    // With a pinned hit in the first sub-search and real hits from the second,
    // the union succeeds but still has to report the cutoff.
    searches[0]["pinned_hits"] = json!("0:1");
    searches[1]["filter_by"] = json!("category:=kitchen");
    // do_union leaves the last sub-search's merged params behind in req_params.
    req_params.clear();
    json_res.clear();
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());
    assert!(json_res["search_cutoff"].b());
    assert_eq!(1 + docs_per_collection, json_res["found"].i());
    assert_eq!("0", json_res["hits"][0]["document"]["id"].s());
    assert!(json_res["hits"][0]["curated"].b());
}

#[test]
fn MaxQueryLengthTruncatesEachMember() {
    let env = Env::new();
    let created = env.create_collection("query_limit_union", 1, &vec![field!("title", field_types::STRING, false)], "");
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    assert!(collection.add(r#"{"id":"1","title":"café"}"#).ok());
    assert!(collection.add(r#"{"id":"2","title":"soap"}"#).ok());

    let run = |first: &str, second: &str| {
        let mut params = params(&[("max_query_len", "0")]);
        let embedded = vec![json!({}), json!({"max_query_len": 100})];
        let mut members = json!([]);
        for q in [first, second] {
            members
                .as_array_mut()
                .unwrap()
                .push(json!({"collection": "query_limit_union", "q": q, "query_by": "title",
                                                        "num_typos": 0, "prefix": false, "drop_tokens_threshold": 0}));
        }
        let mut response = json!(null);
        let op = env.do_union(&mut params, &embedded, &members, &mut response, true);
        assert!(op.ok(), "{}", op.error());
        assert!(!response.contains("error"), "{}", response.dump());
        response
    };
    env.set_max_query_len(0);
    let expected = run("café", "soap");
    assert_eq!(2, expected["found"]);
    let unbounded = run("cafézzzzzz", "soapzzzzzz");
    assert_eq!(0, unbounded["found"]);
    env.set_max_query_len(4);
    let truncated = run("cafézzzzzz", "soapzzzzzz");
    assert_eq!(expected["found"], truncated["found"]);
    assert_eq!(expected["hits"], truncated["hits"]);
    assert_eq!(expected["union_request_params"], truncated["union_request_params"]);
}
