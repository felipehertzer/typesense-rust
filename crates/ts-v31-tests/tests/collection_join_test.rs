//! v31 `test/collection_join_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    unreachable_code,
    suspicious_double_ref_op,
    clippy::all
)]

use ts_v31_tests::*;

/// `JoinIncludeExcludeFieldsTest::setupCollection`: its collections and documents, created in order.
fn setup_include_exclude(env: &Env) {
    env.set_model_dir(test_models_dir());
    let colls: Vec<(&str, Vec<&str>)> = vec![
        (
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
            vec![
                r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
                r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id"}
                ]
            }"#,
            vec![
                r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
                r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
                r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
                r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Users",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "user_name", "type": "string"}
                ]
            }"#,
            vec![
                r#"{
                "user_id": "user_a",
                "user_name": "Roshan"
            }"#,
                r#"{
                "user_id": "user_b",
                "user_name": "Ruby"
            }"#,
                r#"{
                "user_id": "user_c",
                "user_name": "Joe"
            }"#,
                r#"{
                "user_id": "user_d",
                "user_name": "Aby"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Repos",
                "fields": [
                    {"name": "repo_id", "type": "string"},
                    {"name": "repo_content", "type": "string"},
                    {"name": "repo_stars", "type": "int32"},
                    {"name": "repo_is_private", "type": "bool"}
                ]
            }"#,
            vec![
                r#"{
                "repo_id": "repo_a",
                "repo_content": "body1",
                "repo_stars": 431,
                "repo_is_private": true
            }"#,
                r#"{
                "repo_id": "repo_b",
                "repo_content": "body2",
                "repo_stars": 4562,
                "repo_is_private": false
            }"#,
                r#"{
                "repo_id": "repo_c",
                "repo_content": "body3",
                "repo_stars": 945,
                "repo_is_private": false
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Links",
                "fields": [
                    {"name": "repo_id", "type": "string", "reference": "Repos.repo_id"},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"}
                ]
            }"#,
            vec![
                r#"{
                "repo_id": "repo_a",
                "user_id": "user_b"
            }"#,
                r#"{
                "repo_id": "repo_a",
                "user_id": "user_c"
            }"#,
                r#"{
                "repo_id": "repo_b",
                "user_id": "user_a"
            }"#,
                r#"{
                "repo_id": "repo_b",
                "user_id": "user_b"
            }"#,
                r#"{
                "repo_id": "repo_b",
                "user_id": "user_d"
            }"#,
                r#"{
                "repo_id": "repo_c",
                "user_id": "user_a"
            }"#,
                r#"{
                "repo_id": "repo_c",
                "user_id": "user_b"
            }"#,
                r#"{
                "repo_id": "repo_c",
                "user_id": "user_c"
            }"#,
                r#"{
                "repo_id": "repo_c",
                "user_id": "user_d"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Organizations",
                "fields": [
                    {"name": "org_id", "type": "string"},
                    {"name": "name", "type": "object"},
                    {"name": "name.first", "type": "string"},
                    {"name": "name.last", "type": "string"}
                ],
                "enable_nested_fields": true
            }"#,
            vec![
                r#"{
                "org_id": "org_a",
                "name": {
                    "first": "type",
                    "last": "sense"
                }
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Participants",
                "fields": [
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"},
                    {"name": "org_id", "type": "string", "reference": "Organizations.org_id"}
                ]
            }"#,
            vec![
                r#"{
                "user_id": "user_a",
                "org_id": "org_a"
            }"#,
                r#"{
                "user_id": "user_b",
                "org_id": "org_a"
            }"#,
                r#"{
                "user_id": "user_d",
                "org_id": "org_a"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Customers_Optional_Reference",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float", "optional": true},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "optional": true}
                ]
            }"#,
            vec![
                r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
                r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe"
            }"#,
                r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan"
            }"#,
                r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Customers_Object_Optional_Reference",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product", "type": "object", "optional": true},
                    {"name": "product.price", "type": "float", "optional": true},
                    {"name": "product.id", "type": "string", "reference": "Products.product_id", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
            vec![
                r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product": {
                    "price": 143,
                    "id": "product_a"
                }
            }"#,
                r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe"
            }"#,
                r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan"
            }"#,
                r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product": {
                    "price": 140,
                    "id": "product_b"
                }
            }"#,
            ],
        ),
    ];
    for (schema, docs) in colls {
        let op = env.create_collection_json(parse(schema));
        assert!(op.ok(), "{}", op.error());
        let coll = op.get();
        for d in docs {
            let add_op = coll.add(parse(d).dump());
            assert!(add_op.ok(), "{}", add_op.error());
        }
    }
}

/// `JoinSortTest::setupCollection`: its collections and documents, created in order.
fn setup_sort(env: &Env) {
    env.set_model_dir(test_models_dir());
    let colls: Vec<(&str, Vec<&str>)> = vec![
        (
            r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string", "sort": true, "infix": true},
                    {"name": "product_description", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}}
                ]
            }"#,
            vec![
                r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair."
            }"#,
                r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients."
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string", "sort": true},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_available", "type": "bool"},
                    {"name": "product_location", "type": "geopoint"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "sort": true}
                ]
            }"#,
            vec![
                r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_available": true,
                "product_location": [48.872576479306765, 2.332291112241466],
                "product_id": "product_a"
            }"#,
                r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_available": false,
                "product_location": [48.888286721920934, 2.342340862419206],
                "product_id": "product_b"
            }"#,
                r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_available": true,
                "product_location": [48.872576479306765, 2.332291112241466],
                "product_id": "product_a"
            }"#,
                r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_available": false,
                "product_location": [48.888286721920934, 2.342340862419206],
                "product_id": "product_b"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Users",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "user_name", "type": "string", "sort": true}
                ]
            }"#,
            vec![
                r#"{
                "user_id": "user_a",
                "user_name": "Roshan"
            }"#,
                r#"{
                "id": "foo",
                "user_id": "user_b",
                "user_name": "Ruby"
            }"#,
                r#"{
                "user_id": "user_c",
                "user_name": "Joe"
            }"#,
                r#"{
                "user_id": "user_d",
                "user_name": "Aby"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Repos",
                "fields": [
                    {"name": "repo_id", "type": "string"},
                    {"name": "repo_content", "type": "string"},
                    {"name": "repo_stars", "type": "int32"},
                    {"name": "repo_is_private", "type": "bool"},
                    {"name": "repo_location", "type": "geopoint", "optional": true}
                ]
            }"#,
            vec![
                r#"{
                "repo_id": "repo_a",
                "repo_content": "body1",
                "repo_stars": 431,
                "repo_is_private": true,
                "repo_location": [13.22112, 80.30511]
            }"#,
                r#"{
                "repo_id": "repo_b",
                "repo_content": "body2",
                "repo_stars": 4562,
                "repo_is_private": false,
                "repo_location": [12.98973, 80.23095]
            }"#,
                r#"{
                "repo_id": "repo_c",
                "repo_content": "body3",
                "repo_stars": 945,
                "repo_is_private": false
            }"#,
                r#"{
                "repo_id": "repo_d",
                "repo_content": "body4",
                "repo_stars": 95,
                "repo_is_private": true,
                "repo_location": [13.12752, 79.90136]
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Links",
                "fields": [
                    {"name": "repo_id", "type": "string", "reference": "Repos.repo_id"},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"}
                ]
            }"#,
            vec![
                r#"{
                "repo_id": "repo_a",
                "user_id": "user_b"
            }"#,
                r#"{
                "repo_id": "repo_a",
                "user_id": "user_c"
            }"#,
                r#"{
                "repo_id": "repo_b",
                "user_id": "user_a"
            }"#,
                r#"{
                "repo_id": "repo_b",
                "user_id": "user_b"
            }"#,
                r#"{
                "repo_id": "repo_b",
                "user_id": "user_d"
            }"#,
                r#"{
                "repo_id": "repo_c",
                "user_id": "user_a"
            }"#,
                r#"{
                "repo_id": "repo_c",
                "user_id": "user_b"
            }"#,
                r#"{
                "repo_id": "repo_c",
                "user_id": "user_c"
            }"#,
                r#"{
                "repo_id": "repo_c",
                "user_id": "user_d"
            }"#,
                r#"{
                "repo_id": "repo_d",
                "user_id": "user_d"
            }"#,
            ],
        ),
        (
            r#"{
                "name": "Structures",
                "fields": [
                    {"name": "id", "type": "string"},
                    {"name": "name", "type": "string", "sort": true}
                ]
            }"#,
            vec![r#"{ "id": "struct_a", "name": "foo" }"#, r#"{ "id": "struct_b", "name": "bar" }"#],
        ),
        (
            r#"{
                "name": "Ads",
                "fields": [
                    {"name": "id", "type": "string"},
                    {"name": "structure", "type": "string", "reference": "Structures.id"}
                ]
            }"#,
            vec![r#"{ "id": "ad_a", "structure": "struct_b" }"#, r#"{ "id": "ad_b", "structure": "struct_a" }"#],
        ),
        (
            r#"{
                "name": "Candidates",
                "fields": [
                   {"name": "structure", "type": "string", "reference": "Structures.id", "optional": true},
                   {"name": "ad", "type": "string", "reference": "Ads.id", "optional": true}
                ]
            }"#,
            vec![
                r#"{ "structure": "struct_b" }"#,
                r#"{ "ad": "ad_a" }"#,
                r#"{ "structure": "struct_a" }"#,
                r#"{ "ad": "ad_b" }"#,
            ],
        ),
        (
            r#"{
                "name": "product",
                "fields": [
                    {"name": "entity_id", "type": "string"},
                    {"name": "name", "type": "string", "sort": true},
                    {"name": "location", "type": "geopoint", "optional": true}
                ]
            }"#,
            vec![
                r#"{"entity_id": "P0",  "name": "Generic brand Tablet", "location": [12.98973, 80.23095]}"#,
                r#"{"entity_id": "P1", "name": "Tablet from samsung"}"#,
                r#"{"entity_id": "P2", "name": "Tablet from apple", "location": [13.22112, 80.30511]}"#,
                r#"{"entity_id": "P3", "name": "Tablet from oppo", "location": [12.98973, 80.23095]}"#,
                r#"{"entity_id": "P4", "name": "Tablet from vivo"}"#,
                r#"{"entity_id": "P5", "name": "Phone from samsung"}"#,
                r#"{"entity_id": "P6", "name": "Tablet from xiaomi", "location": [13.12752, 79.90136]}"#,
            ],
        ),
        (
            r#"{
                "name": "stock",
                "fields": [
                    {"name": "entity_id", "type": "string", "reference": "product.entity_id"},
                    {"name": "store_.*", "type": "bool", "sort": true}
                ]
            }"#,
            vec![
                r#"{"entity_id": "P0", "store_1": true, "store_2": true}"#,
                r#"{"entity_id": "P1", "store_1": false, "store_2": false}"#,
                r#"{"entity_id": "P2", "store_1": false, "store_2": true}"#,
                r#"{"entity_id": "P4", "store_1": true, "store_2": true}"#,
                r#"{"entity_id": "P6", "store_1": false, "store_2": false}"#,
                r#"{"entity_id": "P3", "store_1": true, "store_2": false}"#,
                r#"{"entity_id": "P5", "store_1": true, "store_2": true}"#,
            ],
        ),
        (
            r#"{
                    "name": "skus",
                    "fields": [
                        {"name": "id", "type": "string"},
                        {"name": "sku_id", "type": "string"},
                        {"name": "sku_name", "type": "string"},
                        {"name": "seller_id", "type": "string"}
                    ]
                }"#,
            vec![
                r#"{"id": "x_y_1_1", "sku_id": "1", "sku_name": "Sku Name 1", "seller_id": "1"}"#,
                r#"{"id": "x_y_1_2", "sku_id": "2", "sku_name": "Sku Name 2", "seller_id": "1"}"#,
                r#"{"id": "x_y_1_3", "sku_id": "3", "sku_name": "Sku Name 3", "seller_id": "1"}"#,
                r#"{"id": "x_y_2_1", "sku_id": "1", "sku_name": "Sku Name 1", "seller_id": "2"}"#,
                r#"{"id": "x_y_2_2", "sku_id": "2", "sku_name": "Sku Name 2", "seller_id": "2"}"#,
            ],
        ),
        (
            r#"{
                    "name": "prices",
                    "fields": [
                        {"name": "id", "type": "string"},
                        {"name": "reference", "type": "string", "reference": "skus.id"},
                        {"name": "price", "type": "float"},
                        {"name": "sku_id", "type": "string"},
                        {"name": "seller_id", "type": "string"},
                        {"name": "cluster", "type": "string"},
                        {"name": "payment", "type": "string"}
                    ]
                }"#,
            vec![
                r#"{"id": "x_y_1_1_null_null", "reference": "x_y_1_1", "sku_id": "1", "seller_id": "1", "price": 1, "cluster": "null", "payment": "null"}"#,
                r#"{"id": "x_y_1_1_c1_p1", "reference": "x_y_1_1", "sku_id": "1", "seller_id": "1", "price": 1.1, "cluster": "c1", "payment": "p1"}"#,
                r#"{"id": "x_y_1_1_c2_p2", "reference": "x_y_1_1", "sku_id": "1", "seller_id": "1", "price": 1.2, "cluster": "c2", "payment": "p2"}"#,
                r#"{"id": "x_y_1_2_null_null", "reference": "x_y_1_2", "sku_id": "2", "seller_id": "1", "price": 2, "cluster": "null", "payment": "null" }"#,
                r#"{"id": "x_y_1_3_null_null", "reference": "x_y_1_3", "sku_id": "3", "seller_id": "1", "price": 3, "cluster": "null", "payment": "null" }"#,
            ],
        ),
        (
            r#"{
                    "name": "collections",
                    "fields": [
                        {"name": "id", "type": "string"},
                        {"name": "sku_id", "type": "string"},
                        {"name": "collection_id", "type": "string"},
                        {"name": "collection_name", "type": "string"},
                        {"name": "sort_in_collection", "type": "int32", "sort": true},
                        {"name": "reference", "type": "string", "reference": "skus.id"}
                    ]
                }"#,
            vec![
                r#"{"id": "1", "sku_id": "1", "collection_name": "Summer Collection", "collection_id": "abc-abc", "sort_in_collection": 1, "reference": "x_y_1_1"}"#,
                r#"{"id": "2", "sku_id": "2", "collection_name": "Summer Collection", "collection_id": "abc-abc", "sort_in_collection": 2, "reference": "x_y_1_2"}"#,
                r#"{"id": "3", "sku_id": "3", "collection_name": "Summer Collection", "collection_id": "abc-abc", "sort_in_collection": 3, "reference": "x_y_1_3"}"#,
            ],
        ),
        (
            r#"{
                    "name": "movies",
                    "fields": [
                        {"name": "movie_id", "type": "string"},
                        {"name": "title", "type": "string", "sort": true},
                        {"name": "release_year", "type": "int32"}
                    ]
                }"#,
            vec![
                r#"{"movie_id": "movie_a", "title": "Tenet", "release_year": 2020}"#,
                r#"{"movie_id": "movie_b", "title": "Oppenheimer", "release_year": 2023}"#,
                r#"{"movie_id": "movie_c", "title": "Barbie", "release_year": 2023}"#,
            ],
        ),
        (
            r#"{
                    "name": "people",
                    "fields": [
                        {"name": "person_id", "type": "string"},
                        {"name": "full_name", "type": "string"}
                    ]
                }"#,
            vec![
                r#"{"person_id": "person_a", "full_name": "Christopher Nolan"}"#,
                r#"{"person_id": "person_b", "full_name": "Greta Gerwig"}"#,
            ],
        ),
        (
            r#"{
                    "name": "movie_directors",
                    "fields": [
                        {"name": "movie_id", "type": "string", "reference": "movies.movie_id"},
                        {"name": "person_id", "type": "string", "reference": "people.person_id"}
                    ]
                }"#,
            vec![
                r#"{"person_id": "person_a", "movie_id": "movie_a"}"#,
                r#"{"person_id": "person_a", "movie_id": "movie_b"}"#,
                r#"{"person_id": "person_b", "movie_id": "movie_c"}"#,
            ],
        ),
    ];
    for (schema, docs) in colls {
        let op = env.create_collection_json(parse(schema));
        assert!(op.ok(), "{}", op.error());
        let coll = op.get();
        for d in docs {
            let add_op = coll.add(parse(d).dump());
            assert!(add_op.ok(), "{}", add_op.error());
        }
    }
}

/// The time now in microseconds (a search's `start_ts`).
fn now_micros_i64() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as i64).unwrap_or(0)
}

/// `collectionManager.do_union(req_params, embedded_params, searches, json_res, now_ts[, remove_duplicates])`.
macro_rules! union_search {
    ($env:ident, $rp:expr, $ep:expr, $s:expr, $jr:expr, $ts:expr) => {
        $env.do_union_at(&mut $rp, &$ep, &$s, &mut $jr, $ts, true)
    };
    ($env:ident, $rp:expr, $ep:expr, $s:expr, $jr:expr, $ts:expr, $rd:expr) => {
        $env.do_union_at(&mut $rp, &$ep, &$s, &mut $jr, $ts, $rd)
    };
}

/// v31's corruptor thread around an alias swap: once `child`'s `field` reference names `target`, the stored
/// `doc_id`'s helper becomes the sentinel (a scalar where an array belongs), so the swap's backfill fails on it.
/// The swap's result, and whether the corruption happened.
fn upsert_symlink_with_corruptor(
    env: &Env,
    child: &Coll<'_>,
    field: &str,
    alias: &str,
    target: &str,
    doc_id: &str,
) -> (Op<bool>, bool) {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let (stop, done) = (AtomicBool::new(false), AtomicBool::new(false));
    let mut op = None;
    std::thread::scope(|s| {
        s.spawn(|| {
            while !stop.load(SeqCst) && !done.load(SeqCst) {
                let ref_fields = child.get_reference_fields();
                if ref_fields.get(field).is_some_and(|r| r.collection == target) {
                    let seq_id_op = child.doc_id_to_seq_id(doc_id);
                    if seq_id_op.ok() {
                        let mut stored_doc = child.get(doc_id).get();
                        stored_doc[format!("{field}_sequence_id")] = json!(Join::reference_helper_sentinel_value);
                        let key =
                            format!("{}_{}", child.get_seq_id_collection_prefix(), serialize_uint32_t(seq_id_op.get()));
                        env.store_insert(key, stored_doc.dump());
                        done.store(true, SeqCst);
                    }
                    break;
                }
                std::thread::yield_now();
            }
        });
        op = Some(env.upsert_symlink(alias, target));
        stop.store(true, SeqCst);
    });
    (op.expect("swap ran"), done.load(SeqCst))
}

/// A parent collection (`name` faceted) with `docs` added in order.
fn parent_with<'a>(env: &'a Env, name: &str, docs: &[Value]) -> Coll<'a> {
    let op = env
        .create_collection_json(json!({"name": name, "fields": [{"name": "name", "type": "string", "facet": true}]}));
    assert!(op.ok(), "{}", op.error());
    let c = op.get();
    for d in docs {
        let add_op = c.add(&d.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }
    c
}

/// A child collection referencing `alias.id` from `author_ids` (`string[]`, async).
fn child_of<'a>(env: &'a Env, name: &str, alias: &str) -> Coll<'a> {
    let op = env.create_collection_json(json!({"name": name, "fields": [
        {"name": "author_ids", "type": "string[]", "reference": format!("{alias}.id"), "async_reference": true},
        {"name": "title", "type": "string"}]}));
    assert!(op.ok(), "{}", op.error());
    op.get()
}

/// `dummy-0` … `dummy-<n-1>`.
fn dummies(n: usize) -> Vec<Value> {
    (0..n).map(|i| json!({"id": format!("dummy-{i}"), "name": format!("Dummy {i}")})).collect()
}
#[test]
fn SchemaReferenceField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "product_.*", "type": "string", "reference": "Products.product_id"}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!("Wildcard field cannot have a reference.", collection_create_op.error());

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": ".*", "type": "auto", "reference": "Products.product_id"}
                ]
            }"#,
    );

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!("Field `.*` cannot be a reference field.", collection_create_op.error());

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "product_id", "type": "string", "reference": 123},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"}
                ]
            }"#,
    );

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!("Reference should be a string.", collection_create_op.error());

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "product_id", "type": "string", "reference": "foo"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"}
                ]
            }"#,
    );

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!("Invalid reference `foo`.", collection_create_op.error());

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "Object.object.field", "type": "string", "reference": "Products.product_id"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"}
                ]
            }"#,
    );

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!(
        "`Object.object.field` field cannot have a reference. Only the top-level field of an object is allowed.",
        collection_create_op.error()
    );

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "self_reference", "type": "string", "reference": "Customers.id"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"}
                ]
            }"#,
    );

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!(
        "Referencing a field of the same collection is not allowed: `self_reference` field references `Customers` collection.",
        collection_create_op.error()
    );

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "product_id", "type": "string", "reference": "Products.product_id"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut collection = collection_create_op.get();
    let mut schema = collection.get_schema();

    assert_eq!(schema.count("customer_name"), 1);
    assert!(schema["customer_name"].reference.empty());
    assert_eq!(schema.count("product_id"), 1);
    assert!(!schema["product_id"].reference.empty());

    let mut reference_fields = collection.get_reference_fields();
    assert_eq!(reference_fields.count("product_id"), 1);
    assert_eq!(reference_fields["product_id"].collection, "Products");
    assert_eq!(reference_fields["product_id"].field, "product_id");

    assert_eq!(schema.count("product_id_sequence_id"), 1);
    assert!(schema["product_id_sequence_id"].index);

    env.drop_collection("Customers");
}

#[test]
fn IndexDocumentHavingReferenceField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut customers_schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "reference_id", "type": "string", "reference": "products.product_id"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(customers_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut customer_collection = collection_create_op.get();

    let mut customer_json = parse(
        r#"{
                                        "customer_id": "customer_a",
                                        "customer_name": "Joe",
                                        "product_price": 143
                                    }"#,
    );
    let mut add_doc_op = customer_collection.add(customer_json.dump());

    assert!(!add_doc_op.ok());
    assert_eq!("Missing the required reference field `reference_id` in the document.", add_doc_op.error());

    customer_json = parse(
        r#"{
                        "customer_id": "customer_a",
                        "customer_name": "Joe",
                        "product_price": 143,
                        "reference_id": "a"
                    }"#,
    );
    add_doc_op = customer_collection.add(customer_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Referenced collection `products` not found.", add_doc_op.error());
    env.drop_collection("Customers");

    customers_schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "reference_id", "type": "string", "reference": "Products.foo"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(customers_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    customer_collection = collection_create_op.get();

    let mut products_schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string", "index": false, "optional": true},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(products_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    add_doc_op = customer_collection.add(customer_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Referenced field `foo` not found in the collection `Products`.", add_doc_op.error());
    env.drop_collection("Customers");

    customers_schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "reference_id", "type": "string", "reference": "Products.product_id"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(customers_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    customer_collection = collection_create_op.get();
    add_doc_op = customer_collection.add(customer_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Referenced field `product_id` in the collection `Products` must be indexed.", add_doc_op.error());

    env.drop_collection("Products");
    products_schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(products_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    add_doc_op = customer_collection.add(customer_json.dump());
    assert_eq!(
        "Reference document having `product_id:= `a`` not found in the collection `Products`.",
        add_doc_op.error()
    );

    let mut products: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair."
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients."
            }"#,
        ),
    ];
    for json in products.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    customer_json["reference_id"] = json!("product_a");
    add_doc_op = customer_collection.add(customer_json.dump());
    assert_eq!(
        "Multiple documents having `product_id:= `product_a`` found in the collection `Products`.",
        add_doc_op.error()
    );

    env.drop_collection("Products");
    products[1]["product_id"] = json!("product_b");
    products_schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(products_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in products.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    env.drop_collection("Customers");
    customers_schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "reference_id", "type": "string", "reference": "Products.product_id"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(customers_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    customer_collection = collection_create_op.get();
    add_doc_op = customer_collection.add(customer_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    let mut customer_doc = customer_collection.get("0").get();
    assert_eq!(0, customer_doc["reference_id_sequence_id"]);
    assert_eq!(1, customer_doc.count(".ref"));
    assert_eq!(1 as usize, customer_doc[".ref"].size());
    assert_eq!("reference_id_sequence_id", customer_doc[".ref"][0]);

    let mut product_doc = json!({});
    let mut get_op = env.get_collection("Products").unwrap().get_document_from_store(
        customer_doc["reference_id_sequence_id"].i() as u32,
        &mut product_doc,
        false,
    );
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(product_doc.count("product_id"), 1);
    assert_eq!(product_doc["product_id"], "product_a");
    assert_eq!(product_doc["product_name"], "shampoo");

    let mut id_ref_schema_json = parse(
        r#"{
                "name": "id_ref",
                "fields": [
                    {"name": "id_reference", "type": "string", "reference": "Products.id", "optional": true},
                    {"name": "multi_id_reference", "type": "string[]", "reference": "Products.id", "optional": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(id_ref_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut id_ref_collection = collection_create_op.get();
    let mut id_ref_json = parse(
        r#"{
                            "id_reference": 123
                        }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `id_reference` must have string value.", add_doc_op.error());

    id_ref_json = parse(
        r#"{
                        "id_reference": "foo"
                    }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Referenced document having `id: foo` not found in the collection `Products`.", add_doc_op.error());

    id_ref_json = parse(
        r#"{
                        "multi_id_reference": ["0", 1]
                    }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `multi_id_reference` must have string value.", add_doc_op.error());

    id_ref_json = parse(
        r#"{
                        "multi_id_reference": ["0", "foo"]
                    }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Referenced document having `id: foo` not found in the collection `Products`.", add_doc_op.error());

    env.drop_collection("id_ref");
    id_ref_schema_json = parse(
        r#"{
                "name": "id_ref",
                "fields": [
                    {"name": "id_reference", "type": "string", "reference": "Products.id", "optional": true},
                    {"name": "multi_id_reference", "type": "string[]", "reference": "Products.id", "optional": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(id_ref_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    id_ref_collection = collection_create_op.get();

    id_ref_json = parse(
        r#"{
                        "id_reference": "0"
                    }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    let mut doc = id_ref_collection.get("0").get();
    assert_eq!(0, doc["id_reference_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("id_reference_sequence_id", doc[".ref"][0]);

    id_ref_json = parse(
        r#"{
                        "multi_id_reference": ["1"]
                    }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = id_ref_collection.get("1").get();
    assert_eq!(1 as usize, doc["multi_id_reference_sequence_id"].size());
    assert_eq!(1, doc["multi_id_reference_sequence_id"][0]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("multi_id_reference_sequence_id", doc[".ref"][0]);

    id_ref_json = parse(
        r#"{
                        "multi_id_reference": ["0", "1"]
                    }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = id_ref_collection.get("2").get();
    assert_eq!(2 as usize, doc["multi_id_reference_sequence_id"].size());
    assert_eq!(0, doc["multi_id_reference_sequence_id"][0]);
    assert_eq!(1, doc["multi_id_reference_sequence_id"][1]);

    id_ref_json = parse(
        r#"{
                        "id_reference": null
                    }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = id_ref_collection.get("3").get();
    assert_eq!(0, doc.count("id_reference_sequence_id"));
    assert_eq!(0, doc.count("multi_id_reference_sequence_id"));
    assert_eq!(0, doc.count(".ref"));

    id_ref_json = parse(
        r#"{
                        "multi_id_reference": [null]
                    }"#,
    );
    add_doc_op = id_ref_collection.add(id_ref_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `multi_id_reference` must be an array of string.", add_doc_op.error());

    let mut result = search!(id_ref_collection, "*", EMPTY, "", EMPTY, EMPTY, [0]).get();
    assert_eq!(4, result["found"].i());
    assert_eq!(4 as usize, result["hits"].size());
    assert_eq!(0, result["hits"][0]["document"].count("id_reference_sequence_id"));
    assert_eq!(0, result["hits"][1]["document"].count("multi_id_reference_sequence_id"));
    assert_eq!(0, result["hits"][2]["document"].count("multi_id_reference_sequence_id"));
    assert_eq!(0, result["hits"][3]["document"].count("id_reference_sequence_id"));

    env.drop_collection("Customers");
    env.drop_collection("Products");
    env.drop_collection("id_ref");

    let mut schema_json = parse(
        r#"{
                "name": "coll1",
                "enable_nested_fields": true,
                "fields": [
                    {"name": "string_field", "type": "string", "optional": true},
                    {"name": "string_array_field", "type": "string[]", "optional": true},
                    {"name": "int32_field", "type": "int32", "optional": true},
                    {"name": "int32_array_field", "type": "int32[]", "optional": true},
                    {"name": "int64_field", "type": "int64", "optional": true},
                    {"name": "int64_array_field", "type": "int64[]", "optional": true},
                    {"name": "float_field", "type": "float", "optional": true},
                    {"name": "float_array_field", "type": "float[]", "optional": true},
                    {"name": "bool_field", "type": "bool", "optional": true},
                    {"name": "bool_array_field", "type": "bool[]", "optional": true},
                    {"name": "geopoint_field", "type": "geopoint", "optional": true},
                    {"name": "geopoint_array_field", "type": "geopoint[]", "optional": true},
                    {"name": "object_field", "type": "object", "optional": true},
                    {"name": "object_array_field", "type": "object[]", "optional": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll1 = collection_create_op.get();

    schema_json = parse(
        r#"{
                "name": "coll2",
                "enable_nested_fields": true,
                "fields": [
                    {"name": "ref_string_field", "type": "string", "optional": true, "reference": "coll1.string_field"},
                    {"name": "ref_string_array_field", "type": "string[]", "optional": true, "reference": "coll1.string_array_field"},
                    {"name": "ref_int32_field", "type": "int32", "optional": true, "reference": "coll1.int32_field"},
                    {"name": "ref_int32_array_field", "type": "int32[]", "optional": true, "reference": "coll1.int32_array_field"},
                    {"name": "ref_int64_field", "type": "int64", "optional": true, "reference": "coll1.int64_field"},
                    {"name": "ref_int64_array_field", "type": "int64[]", "optional": true, "reference": "coll1.int64_array_field"},
                    {"name": "ref_float_field", "type": "float", "optional": true, "reference": "coll1.float_field"},
                    {"name": "ref_float_array_field", "type": "float[]", "optional": true, "reference": "coll1.float_array_field"},
                    {"name": "ref_bool_field", "type": "bool", "optional": true, "reference": "coll1.bool_field"},
                    {"name": "ref_bool_array_field", "type": "bool[]", "optional": true, "reference": "coll1.bool_array_field"},
                    {"name": "ref_geopoint_field", "type": "geopoint", "optional": true, "reference": "coll1.geopoint_field"},
                    {"name": "ref_geopoint_array_field", "type": "geopoint[]", "optional": true, "reference": "coll1.geopoint_array_field"},
                    {"name": "ref_object_field", "type": "object", "optional": true, "reference": "coll1.object_field"},
                    {"name": "ref_object_array_field", "type": "object[]", "optional": true, "reference": "coll1.object_array_field"},
                    {"name": "non_indexed_object.ref_field", "type": "string", "optional": true, "reference": "coll1.string_field"},
                    {"name": "object.ref_field", "type": "string", "optional": true, "reference": "coll1.string_field"},
                    {"name": "object.ref_array_field", "type": "string[]", "optional": true, "reference": "coll1.string_array_field"},
                    {"name": "object", "type": "object", "optional": true},
                    {"name": "object_array.ref_field", "type": "string", "optional": true, "reference": "coll1.string_field"},
                    {"name": "object_array.ref_array_field", "type": "string[]", "optional": true, "reference": "coll1.string_array_field"},
                    {"name": "object_array", "type": "object[]", "optional": true}
                ]
            }"#,
    );
    let mut temp_json = schema_json.clone();
    collection_create_op = env.create_collection_json(temp_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll2 = collection_create_op.get();

    let mut doc_json = parse(
        r#"{
                        "string_field": "a",
                        "string_array_field": ["b", "c"]
                    }"#,
    );
    add_doc_op = coll1.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());
    doc_json = parse(
        r#"{
                    "string_field": "d",
                    "string_array_field": ["e", "f"]
                }"#,
    );
    add_doc_op = coll1.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_string_field": 1
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_string_field` must have `string` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_string_field": "Tomaten (g`estückelt) "
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Filter value `Tomaten (g`estückelt) ` cannot be parsed.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_string_field": "Tomaten g`estückelt "
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    // DEV typesense#3107: an unbalanced backtick is refused (v31 looks the value up as written).
    assert_eq!("Could not parse the filter query: unbalanced backticks.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_string_field": "Tomaten (gestückelt) "
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `string_field:= `Tomaten (gestückelt) `` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    doc_json = parse(
        r#"{
                    "ref_string_field": "Tomaten && gestückelt"
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `string_field:= `Tomaten && gestückelt`` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    doc_json = parse(
        r#"{
                    "ref_string_field": "Tomaten||gestückelt"
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `string_field:= `Tomaten||gestückelt`` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    doc_json = parse(
        r#"{
                    "ref_string_field": "Tomaten`||`gestückelt"
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `string_field:= Tomaten`||`gestückelt` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    doc_json = parse(
        r#"{
                    "ref_string_array_field": ["a", 1]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_string_array_field` must have `string` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_string_array_field": [null]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_string_array_field` cannot have `null` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_string_array_field": ["foo"]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `string_array_field:= `foo`` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    env.drop_collection("coll2");
    temp_json = schema_json.clone();
    collection_create_op = env.create_collection_json(temp_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    coll2 = collection_create_op.get();

    doc_json = parse(
        r#"{
                    "ref_string_field": "d"
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("0").get();
    assert_eq!(1, doc.count("ref_string_field_sequence_id"));
    assert_eq!(1, doc["ref_string_field_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("ref_string_field_sequence_id", doc[".ref"][0]);

    doc_json = parse(
        r#"{
                    "ref_string_field": null
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("1").get();
    assert_eq!(0, doc.count("ref_string_field_sequence_id"));
    assert_eq!(0, doc.count(".ref"));

    result = search!(coll2, "*", EMPTY, "", EMPTY, EMPTY, [0]).get();
    assert_eq!(0 as usize, result["hits"][0]["document"]["ref_string_array_field_sequence_id"].size());

    doc_json = parse(
        r#"{
                    "ref_string_array_field": ["b"]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("2").get();
    assert_eq!(1, doc.count("ref_string_array_field_sequence_id"));
    assert_eq!(1 as usize, doc["ref_string_array_field_sequence_id"].size());
    assert_eq!(0, doc["ref_string_array_field_sequence_id"][0]);

    doc_json = parse(
        r#"{
                    "ref_string_array_field": ["c", "e"]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("3").get();
    assert_eq!(1, doc.count("ref_string_array_field_sequence_id"));
    assert_eq!(2 as usize, doc["ref_string_array_field_sequence_id"].size());
    assert_eq!(0, doc["ref_string_array_field_sequence_id"][0]);
    assert_eq!(1, doc["ref_string_array_field_sequence_id"][1]);

    doc_json = parse(
        r#"{
                    "int32_field": 1
                }"#,
    );
    add_doc_op = coll1.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "int32_field": 1,
                    "int32_array_field": [2, -2147483648]
                }"#,
    );
    add_doc_op = coll1.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "int32_field": 4,
                    "int32_array_field": [5, 2147483647]
                }"#,
    );
    add_doc_op = coll1.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int32_field": "1"
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int32_field` must have `int32` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int32_field": 2147483648
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int32_field` must have `int32` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int32_field": 0
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Reference document having `int32_field: 0` not found in the collection `coll1`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int32_field": 1
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Multiple documents having `int32_field: 1` found in the collection `coll1`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int32_array_field": [1, "2"]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int32_array_field` must have `int32` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int32_array_field": [1, -2147483649]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int32_array_field` must have `int32` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int32_array_field": [1, 2147483648]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int32_array_field` must have `int32` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int32_array_field": [1]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `int32_array_field: 1` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    env.drop_collection("coll2");
    temp_json = schema_json.clone();
    collection_create_op = env.create_collection_json(temp_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    coll2 = collection_create_op.get();

    doc_json = parse(
        r#"{
                    "ref_int32_field": 4
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("0").get();
    assert_eq!(1, doc.count("ref_int32_field_sequence_id"));
    assert_eq!(4, doc["ref_int32_field_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("ref_int32_field_sequence_id", doc[".ref"][0]);

    doc_json = parse(
        r#"{
                    "ref_int32_array_field": [2]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("1").get();
    assert_eq!(1, doc.count("ref_int32_array_field_sequence_id"));
    assert_eq!(1 as usize, doc["ref_int32_array_field_sequence_id"].size());
    assert_eq!(3, doc["ref_int32_array_field_sequence_id"][0]);

    doc_json = parse(
        r#"{
                    "ref_int32_array_field": [2, 5]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("2").get();
    assert_eq!(1, doc.count("ref_int32_array_field_sequence_id"));
    assert_eq!(2 as usize, doc["ref_int32_array_field_sequence_id"].size());
    assert_eq!(3, doc["ref_int32_array_field_sequence_id"][0]);
    assert_eq!(4, doc["ref_int32_array_field_sequence_id"][1]);

    doc_json = parse(
        r#"{
                    "ref_int32_array_field": [-2147483648]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("3").get();
    assert_eq!(1, doc.count("ref_int32_array_field_sequence_id"));
    assert_eq!(1 as usize, doc["ref_int32_array_field_sequence_id"].size());
    assert_eq!(3, doc["ref_int32_array_field_sequence_id"][0]);

    doc_json = parse(
        r#"{
                    "int64_field": 1
                }"#,
    );
    add_doc_op = coll1.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "int64_field": 1,
                    "int64_array_field": [2, -9223372036854775808]
                }"#,
    );
    add_doc_op = coll1.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "int64_field": 4,
                    "int64_array_field": [5,  9223372036854775807]
                }"#,
    );
    add_doc_op = coll1.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int64_field": "1"
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int64_field` must have `int64` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int64_field": 0
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Reference document having `int64_field: 0` not found in the collection `coll1`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int64_field": 1
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Multiple documents having `int64_field: 1` found in the collection `coll1`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int64_array_field": [1, "2"]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int64_array_field` must have `int64` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int64_array_field": [1, -9223372036854775809]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int64_array_field` must have `int64` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int64_array_field": [1, 1.5]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `ref_int64_array_field` must have `int64` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_int64_array_field": [1]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `int64_array_field: 1` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    env.drop_collection("coll2");
    temp_json = schema_json.clone();
    collection_create_op = env.create_collection_json(temp_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    coll2 = collection_create_op.get();

    doc_json = parse(
        r#"{
                    "ref_int64_field": 4
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("0").get();
    assert_eq!(1, doc.count("ref_int64_field_sequence_id"));
    assert_eq!(7, doc["ref_int64_field_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("ref_int64_field_sequence_id", doc[".ref"][0]);

    doc_json = parse(
        r#"{
                    "ref_int64_array_field": [2]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("1").get();
    assert_eq!(1, doc.count("ref_int64_array_field_sequence_id"));
    assert_eq!(1 as usize, doc["ref_int64_array_field_sequence_id"].size());
    assert_eq!(6, doc["ref_int64_array_field_sequence_id"][0]);

    doc_json = parse(
        r#"{
                    "ref_int64_array_field": [2, 5]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("2").get();
    assert_eq!(1, doc.count("ref_int64_array_field_sequence_id"));
    assert_eq!(2 as usize, doc["ref_int64_array_field_sequence_id"].size());
    assert_eq!(6, doc["ref_int64_array_field_sequence_id"][0]);
    assert_eq!(7, doc["ref_int64_array_field_sequence_id"][1]);

    doc_json = parse(
        r#"{
                    "ref_int64_array_field": [-9223372036854775808]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("3").get();
    assert_eq!(1, doc.count("ref_int64_array_field_sequence_id"));
    assert_eq!(1 as usize, doc["ref_int64_array_field_sequence_id"].size());
    assert_eq!(6, doc["ref_int64_array_field_sequence_id"][0]);

    doc_json = parse(
        r#"{
                    "non_indexed_object": {
                        "ref_field": "foo"
                    }
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Could not find `non_indexed_object` object/object[] field in the schema.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "object": {
                        "ref_field": 1
                    }
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `object.ref_field` must have `string` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "object": {
                        "ref_array_field": [1]
                    }
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `object.ref_array_field` must have `string` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "object_array": [
                        {
                            "ref_field": 1
                        }
                    ]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Field `object_array.ref_field` must have `string` value.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "object_array": [
                        {
                            "ref_field": "foo"
                        }
                    ]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `string_field:= `foo`` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    doc_json = parse(
        r#"{
                    "object_array": [
                        {
                            "ref_field": "a"
                        }
                    ]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Field `object_array.ref_field` has an incorrect type. Hint: field inside an array of objects must be an array type as well.",
        add_doc_op.error()
    );

    doc_json = parse(
        r#"{
                    "object_array": [
                        {
                            "ref_array_field": "foo"
                        }
                    ]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `string_array_field:= `foo`` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    doc_json = parse(
        r#"{
                    "object": {
                        "ref_array_field": ["foo"]
                    }
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!(
        "Reference document having `string_array_field:= `foo`` not found in the collection `coll1`.",
        add_doc_op.error()
    );

    env.drop_collection("coll2");
    temp_json = schema_json.clone();
    collection_create_op = env.create_collection_json(temp_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    coll2 = collection_create_op.get();

    doc_json = parse(
        r#"{
                    "object": {
                        "ref_field": "d"
                    }
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("0").get();
    assert_eq!(1, doc.count("object.ref_field_sequence_id"));
    assert_eq!(1, doc["object.ref_field_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("object.ref_field_sequence_id", doc[".ref"][0]);
    assert_eq!(1, coll2.get_object_reference_fields().count("object.ref_field"));

    doc_json = parse(
        r#"{
                    "object": {
                        "ref_array_field": ["b"]
                    }
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("1").get();
    assert_eq!(1, doc.count("object.ref_array_field_sequence_id"));
    assert_eq!(1 as usize, doc["object.ref_array_field_sequence_id"].size());
    assert_eq!(0, doc["object.ref_array_field_sequence_id"][0]);

    doc_json = parse(
        r#"{
                    "object_array": [
                        {
                            "ref_array_field": "c"
                        },
                        {
                            "ref_array_field": "e"
                        }
                    ]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    doc = coll2.get("2").get();
    assert_eq!(1, doc.count("object_array.ref_array_field_sequence_id"));
    assert_eq!(2 as usize, doc["object_array.ref_array_field_sequence_id"].size());
    assert_eq!(2 as usize, doc["object_array.ref_array_field_sequence_id"][0].size());
    assert_eq!(0, doc["object_array.ref_array_field_sequence_id"][0][0]);
    assert_eq!(0, doc["object_array.ref_array_field_sequence_id"][0][1]);
    assert_eq!(2 as usize, doc["object_array.ref_array_field_sequence_id"][1].size());
    assert_eq!(1, doc["object_array.ref_array_field_sequence_id"][1][0]);
    assert_eq!(1, doc["object_array.ref_array_field_sequence_id"][1][1]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("object_array.ref_array_field_sequence_id", doc[".ref"][0]);

    doc_json = parse(
        r#"{
                    "ref_float_field": 1.5
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Cannot add a reference to `coll1.float_field` of type `float`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_float_array_field": [1.5]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Cannot add a reference to `coll1.float_array_field` of type `float[]`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_bool_field": "true"
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Cannot add a reference to `coll1.bool_field` of type `bool`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_bool_array_field": ["true"]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Cannot add a reference to `coll1.bool_array_field` of type `bool[]`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_geopoint_field": [13.12631, 80.20252]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Cannot add a reference to `coll1.geopoint_field` of type `geopoint`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_geopoint_array_field": [[13.12631, 80.20252]]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Cannot add a reference to `coll1.geopoint_array_field` of type `geopoint[]`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_object_field": {
                        "foo": "bar"
                    }
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Cannot add a reference to `coll1.object_field` of type `object`.", add_doc_op.error());

    doc_json = parse(
        r#"{
                    "ref_object_array_field": [
                        {
                            "foo": "bar"
                        }
                    ]
                }"#,
    );
    add_doc_op = coll2.add(doc_json.dump());
    assert!(!add_doc_op.ok());
    assert_eq!("Cannot add a reference to `coll1.object_array_field` of type `object[]`.", add_doc_op.error());
}

#[test]
fn IndexDocumentHavingAsyncReferenceField() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "async_reference": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    for i in 0..3 {
        let doc_id = (i).to_string();
        let mut doc = collection_create_op.get().get(doc_id.as_str()).get();
        assert_eq!(doc_id, doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("product_id_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("product_id_sequence_id"));
        assert_eq!(UINT32_MAX, doc["product_id_sequence_id"]);
    }

    schema_json = parse(
        r#"{
                "name": "coll1",
                "fields": [
                    {"name": "coll_id", "type": "string"},
                    {
                      "name": "object.reference",
                      "type": "string",
                      "reference": "Products.product_id",
                      "optional": true,
                      "async_reference": true
                    },
                    {"name": "object", "type": "object"}
                ],
                "enable_nested_fields": true
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "coll_id": "a",
                "object": {}
            }"#,
        ),
        parse(
            r#"{
                "coll_id": "b",
                "object": {
                    "reference": "product_b"
                }
            }"#,
        ),
        parse(
            r#"{
                "coll_id": "c",
                "object": {
                    "reference": "product_a"
                }
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    for i in 0..3 {
        let doc_id = (i).to_string();
        let mut doc = collection_create_op.get().get(doc_id.as_str()).get();
        assert_eq!(doc_id, doc["id"]);

        if i == 0 {
            assert_eq!(0, doc.count(".ref"));
            assert_eq!(0, doc.count("object.reference_sequence_id"));
            continue;
        }

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("object.reference_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("object.reference_sequence_id"));
        assert_eq!(UINT32_MAX, doc["object.reference_sequence_id"]);
    }

    schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_c",
                "product_name": "comb",
                "product_description": "Experience the natural elegance and gentle care of our handcrafted wooden combs – because your hair deserves the best.",
                "rating": "3"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("id:* || $Customers(id:*)")),
        (&*("include_fields"), &*("$Customers(id, strategy:nest_array) as Customers")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("Customers"));

    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("Customers"));
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!("0", res_obj["hits"][1]["document"]["Customers"][0]["id"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["Customers"][1]["id"]);

    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_id)")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());

    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["object"].count("Products"));
    assert_eq!("product_a", res_obj["hits"][0]["document"]["object"]["Products"]["product_id"]);

    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][1]["document"]["object"].count("Products"));
    assert_eq!(1, res_obj["hits"][1]["document"]["object"].count("reference"));
    assert_eq!("product_b", res_obj["hits"][1]["document"]["object"]["reference"]);
    assert_eq!(0, res_obj["hits"][1]["document"].count("Products"));

    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][2]["document"].count("Products"));
    assert_eq!(0, res_obj["hits"][2]["document"]["object"].count("reference"));

    let mut doc_json = parse(
        r#"{
                        "product_id": "product_b",
                        "product_name": "soap",
                        "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                        "rating": "4"
                    }"#,
    );
    let mut add_doc_op = collection_create_op.get().add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("id:* || $Customers(id:*)")),
        (&*("include_fields"), &*("$Customers(id, strategy:nest_array) as Customers")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());

    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("Customers"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["Customers"][0]["id"]);

    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][1]["document"].count("Customers"));

    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][2]["document"].count("Customers"));
    assert_eq!(2 as usize, res_obj["hits"][2]["document"]["Customers"].size());
    assert_eq!("0", res_obj["hits"][2]["document"]["Customers"][0]["id"]);
    assert_eq!("2", res_obj["hits"][2]["document"]["Customers"][1]["id"]);

    {
        let mut customers = env.get_collection("Customers").unwrap();

        doc_json = parse(
            r#"{
                    "customer_id": "customer_b",
                    "customer_name": "Dan",
                    "product_price": 140,
                    "product_id": "product_b"
                }"#,
        );
        add_doc_op = customers.add(doc_json.dump());
        assert!(add_doc_op.ok(), "{}", add_doc_op.error());

        let mut doc = customers.get("3").get();
        assert_eq!("3", doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("product_id_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("product_id_sequence_id"));
        assert_eq!(2, doc["product_id_sequence_id"]);
    }

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("id:* || $Customers(id:*)")),
        (&*("include_fields"), &*("$Customers(id, strategy:nest_array) as Customers")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());

    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("Customers"));
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["Customers"][0]["id"]);
    assert_eq!("3", res_obj["hits"][0]["document"]["Customers"][1]["id"]);

    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][1]["document"].count("Customers"));

    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][2]["document"].count("Customers"));
    assert_eq!(2 as usize, res_obj["hits"][2]["document"]["Customers"].size());
    assert_eq!("0", res_obj["hits"][2]["document"]["Customers"][0]["id"]);
    assert_eq!("2", res_obj["hits"][2]["document"]["Customers"][1]["id"]);

    {
        let mut coll1 = env.get_collection("coll1").unwrap();

        doc_json = parse(
            r#"{
                        "coll_id": "d",
                        "object": {
                            "reference": "product_d"
                        }
                    }"#,
        );
        add_doc_op = coll1.add(doc_json.dump());
        assert!(add_doc_op.ok(), "{}", add_doc_op.error());

        let mut doc = coll1.get("3").get();
        assert_eq!("3", doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("object.reference_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("object.reference_sequence_id"));
        assert_eq!(UINT32_MAX, doc["object.reference_sequence_id"]);

        doc_json = parse(
            r#"{
                        "product_id": "product_d",
                        "product_name": "hair oil",
                        "product_description": "Revitalize your hair with our nourishing hair oil – nature's secret to lustrous, healthy locks.",
                        "rating": "foo"
                    }"#,
        );
        add_doc_op = collection_create_op.get().add(doc_json.dump());
        assert!(!add_doc_op.ok());
        assert_eq!("Field `rating` must be an int32.", add_doc_op.error());

        doc = coll1.get("3").get();
        assert_eq!("3", doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("object.reference_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("object.reference_sequence_id"));
        assert_eq!(UINT32_MAX, doc["object.reference_sequence_id"]);

        doc_json = parse(
            r#"{
                        "product_id": "product_a",
                        "product_name": "hair oil",
                        "product_description": "Revitalize your hair with our nourishing hair oil – nature's secret to lustrous, healthy locks.",
                        "rating": "4"
                    }"#,
        );
        add_doc_op = collection_create_op.get().add(doc_json.dump());
        assert!(!add_doc_op.ok());
        assert_eq!(
            "Error while updating async reference field `product_id` of collection `Customers`: The value `product_a` of the field `product_id` is not unique in `Products` collection.",
            add_doc_op.error()
        );

        doc = coll1.get("2").get();
        assert_eq!("2", doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("object.reference_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("object.reference_sequence_id"));
        assert_eq!(0, doc["object.reference_sequence_id"]);

        doc_json = parse(
            r#"{
                        "product_id": "product_d",
                        "product_name": "hair oil",
                        "product_description": "Revitalize your hair with our nourishing hair oil – nature's secret to lustrous, healthy locks.",
                        "rating": "4"
                    }"#,
        );
        add_doc_op = collection_create_op.get().add(doc_json.dump());
        assert!(add_doc_op.ok(), "{}", add_doc_op.error());

        doc = coll1.get("3").get();
        assert_eq!("3", doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("object.reference_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("object.reference_sequence_id"));
        assert_eq!(5, doc["object.reference_sequence_id"]);
    }

    schema_json = parse(
        r#"{
                "name": "songs",
                "fields": [
                    { "name": "title", "type": "string" },
                    { "name": "genres", "type": "string[]", "reference": "genres.id", "async_reference": true}
                ]
           }"#,
    );
    documents =
        vec![parse(r#"{"title":"Dil De Rani", "genres":[]}"#), parse(r#"{"title":"Corduroy", "genres":["1"]}"#)];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    {
        let mut doc = collection_create_op.get().get("0").get();
        assert_eq!("0", doc["id"]);
        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("genres_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("genres_sequence_id"));
        assert!(doc["genres"].size() == doc["genres_sequence_id"].size());
        assert_eq!(0 as usize, doc["genres_sequence_id"].size());

        doc = collection_create_op.get().get("1").get();
        assert_eq!("1", doc["id"]);
        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("genres_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("genres_sequence_id"));
        assert!(doc["genres"].size() == doc["genres_sequence_id"].size());
        assert_eq!(1 as usize, doc["genres_sequence_id"].size());
        assert_eq!(UINT32_MAX, doc["genres_sequence_id"][0]);
    }

    schema_json = parse(
        r#"{
                "name": "genres",
                "fields": [
                    { "name": "id", "type": "string" },
                    { "name": "name", "type": "string" }
                ]
            }"#,
    );
    documents = vec![parse(r#"{"id":"0","name":"Grunge"}"#), parse(r#"{"id":"1","name":"Arena rock"}"#)];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("songs")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$genres(name, strategy:nest) as genre")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());

    assert_eq!("Corduroy", res_obj["hits"][0]["document"]["title"].s());
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["genre"].size());
    assert_eq!("Arena rock", res_obj["hits"][0]["document"]["genre"][0]["name"]);

    assert_eq!("Dil De Rani", res_obj["hits"][1]["document"]["title"].s());
    assert_eq!(0 as usize, res_obj["hits"][1]["document"]["genre"].size());

    {
        let mut songs_coll = env.get_collection("songs").unwrap();

        doc_json = parse(r#"{"title":"Achilles Last Stand", "genres":["3","0","2"]}"#);
        add_doc_op = songs_coll.add(doc_json.dump());
        assert!(add_doc_op.ok(), "{}", add_doc_op.error());

        let mut doc = songs_coll.get("2").get();
        assert_eq!("2", doc["id"]);
        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("genres_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("genres_sequence_id"));
        assert!(doc["genres"].size() == doc["genres_sequence_id"].size());
        assert_eq!(3 as usize, doc["genres_sequence_id"].size());

        assert_eq!("3", doc["genres"][0]);
        assert_eq!(UINT32_MAX, doc["genres_sequence_id"][0]);
        assert_eq!("0", doc["genres"][1]);
        assert_eq!(0, doc["genres_sequence_id"][1]);

        assert_eq!("2", doc["genres"][2]);
        assert_eq!(UINT32_MAX, doc["genres_sequence_id"][2]);

        let mut remove_op = collection_create_op.get().remove("0");
        assert!(remove_op.ok(), "{}", remove_op.error());

        doc = songs_coll.get("2").get();
        assert_eq!("2", doc["id"]);
        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("genres_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("genres_sequence_id"));
        assert!(doc["genres"].size() == doc["genres_sequence_id"].size());
        assert_eq!(2 as usize, doc["genres_sequence_id"].size());
        assert_eq!("3", doc["genres"][0]);
        assert_eq!(UINT32_MAX, doc["genres_sequence_id"][0]);

        assert_eq!("2", doc["genres"][1]);
        assert_eq!(UINT32_MAX, doc["genres_sequence_id"][1]);

        doc_json = parse(r#"{"id":"2","name":"Blues"}"#);
        add_doc_op = collection_create_op.get().add(doc_json.dump());
        assert!(add_doc_op.ok(), "{}", add_doc_op.error());

        doc = songs_coll.get("2").get();
        assert_eq!("2", doc["id"]);
        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("genres_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("genres_sequence_id"));
        assert!(doc["genres"].size() == doc["genres_sequence_id"].size());
        assert_eq!(2 as usize, doc["genres_sequence_id"].size());
        assert_eq!("3", doc["genres"][0]);
        assert_eq!(UINT32_MAX, doc["genres_sequence_id"][0]);

        assert_eq!("2", doc["genres"][1]);
        assert_eq!(2, doc["genres_sequence_id"][1]);
    }

    req_params = params(&[
        (&*("collection"), &*("songs")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$genres(name, strategy:nest) as genre")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());

    assert_eq!("Achilles Last Stand", res_obj["hits"][0]["document"]["title"].s());
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["genre"].size());
    assert_eq!("Blues", res_obj["hits"][0]["document"]["genre"][0]["name"]);

    assert_eq!("Corduroy", res_obj["hits"][1]["document"]["title"].s());
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["genre"].size());
    assert_eq!("Arena rock", res_obj["hits"][1]["document"]["genre"][0]["name"]);

    assert_eq!("Dil De Rani", res_obj["hits"][2]["document"]["title"].s());
    assert_eq!(0 as usize, res_obj["hits"][2]["document"]["genre"].size());

    drop(collection_create_op);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}
    assert!(load_op.ok(), "{}", load_op.error());

    req_params = params(&[
        (&*("collection"), &*("songs")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$genres(name, strategy:nest) as genre")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());

    assert_eq!("Achilles Last Stand", res_obj["hits"][0]["document"]["title"].s());
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["genre"].size());
    assert_eq!("Blues", res_obj["hits"][0]["document"]["genre"][0]["name"]);

    assert_eq!("Corduroy", res_obj["hits"][1]["document"]["title"].s());
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["genre"].size());
    assert_eq!("Arena rock", res_obj["hits"][1]["document"]["genre"][0]["name"]);

    assert_eq!("Dil De Rani", res_obj["hits"][2]["document"]["title"].s());
    assert_eq!(0 as usize, res_obj["hits"][2]["document"]["genre"].size());

    {
        let mut songs_coll = env.get_collection("songs").unwrap();
        let mut doc = songs_coll.get("2").get();
        assert_eq!("2", doc["id"]);
        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("genres_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("genres_sequence_id"));
        assert!(doc["genres"].size() == doc["genres_sequence_id"].size());
        assert_eq!(2 as usize, doc["genres_sequence_id"].size());
        assert_eq!("3", doc["genres"][0]);
        assert_eq!(UINT32_MAX, doc["genres_sequence_id"][0]);

        assert_eq!("2", doc["genres"][1]);
        assert_eq!(2, doc["genres_sequence_id"][1]);

        let mut genres_coll = env.get_collection("genres").unwrap();
        doc_json = parse(r#"{"id":"3","name":"Metal"}"#);
        add_doc_op = genres_coll.add(doc_json.dump());
        assert!(add_doc_op.ok(), "{}", add_doc_op.error());

        doc = songs_coll.get("2").get();
        assert_eq!("2", doc["id"]);
        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("genres_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("genres_sequence_id"));
        assert!(doc["genres"].size() == doc["genres_sequence_id"].size());
        assert_eq!(2 as usize, doc["genres_sequence_id"].size());
        assert_eq!("3", doc["genres"][0]);
        assert_eq!(3, doc["genres_sequence_id"][0]);

        assert_eq!("2", doc["genres"][1]);
        assert_eq!(2, doc["genres_sequence_id"][1]);
    }

    env.drop_collection("Customers");
    let mut products_coll = env.get_collection("Products").unwrap();

    doc_json = parse(
        r#"{
                    "product_id": "product_e",
                    "product_name": "ice cream",
                    "product_description": "refreshing.",
                    "rating": "5"
                }"#,
    );
    add_doc_op = products_coll.add(doc_json.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());
    products_coll.add(doc_json.dump());

    std::thread::scope(|s| {
        let t1 = s.spawn(|| {
            let mut schema_json = parse(
                r#"{
                "name": "coll_A",
                "fields": [
                    {"name": "coll_B_id", "type": "string", "reference": "coll_B.id", "async_reference": true}
                ]
            }"#,
            );

            let mut collection_create_op = env.create_collection_json(schema_json);
            assert!(collection_create_op.ok(), "{}", collection_create_op.error());
            for i in 0..100 {
                let mut json = json!({"coll_B_id": (i).to_string()});
                let mut add_op = collection_create_op.get().add(json.dump());
                if !add_op.ok() {}
                assert!(add_op.ok(), "{}", add_op.error());
            }
        });
        let t2 = s.spawn(|| {
            let mut schema_json = parse(
                r#"{
                "name": "coll_B",
                "fields": [
                    {"name": "id", "type": "string"}
                ]
            }"#,
            );

            let mut collection_create_op = env.create_collection_json(schema_json);
            assert!(collection_create_op.ok(), "{}", collection_create_op.error());
            for i in (1..=100).rev() {
                let mut json = json!({"id": (i).to_string()});
                let mut add_op = collection_create_op.get().add(json.dump());
                if !add_op.ok() {}
                assert!(add_op.ok(), "{}", add_op.error());
            }
        });

        t1.join().expect("t1");
        t2.join().expect("t2");
    });

    req_params =
        params(&[(&*("collection"), &*("coll_A")), (&*("q"), &*("*")), (&*("filter_by"), &*("$coll_B(id: 100)"))]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"].i());
    assert_eq!(0 as usize, res_obj["hits"].size());

    req_params =
        params(&[(&*("collection"), &*("coll_A")), (&*("q"), &*("*")), (&*("filter_by"), &*("$coll_B(id: 99)"))]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("99", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("99", res_obj["hits"][0]["document"]["coll_B"]["id"]);

    req_params =
        params(&[(&*("collection"), &*("coll_A")), (&*("q"), &*("*")), (&*("filter_by"), &*("$coll_B(id: 3)"))]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("3", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][0]["document"]["coll_B"]["id"]);

    req_params =
        params(&[(&*("collection"), &*("coll_A")), (&*("q"), &*("*")), (&*("filter_by"), &*("$coll_B(id: 0)"))]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"].i());
    assert_eq!(0 as usize, res_obj["hits"].size());
}

#[test]
fn RecreateAsyncReferencedCollection() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "async_reference": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut expected: Vec<u32> = vec![0, 1, 0, 1];
    for i in 0..expected.size() {
        let doc_id = (i).to_string();
        let mut doc = coll.get(doc_id.as_str()).get();
        assert_eq!(doc_id, doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("product_id_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("product_id_sequence_id"));
        assert_eq!(expected[i], doc["product_id_sequence_id"]);
    }

    env.drop_collection("Products");

    expected = vec![0, 1, 0, 1];
    for i in 0..expected.size() {
        let doc_id = (i).to_string();
        let mut doc = coll.get(doc_id.as_str()).get();
        assert_eq!(doc_id, doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("product_id_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("product_id_sequence_id"));
        assert_eq!(expected[i], doc["product_id_sequence_id"]);
    }

    schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_c",
                "product_name": "comb",
                "product_description": "Experience the natural elegance and gentle care of our handcrafted wooden combs – because your hair deserves the best.",
                "rating": "3"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    expected = vec![2, 0, 2, 0];
    for i in 0..expected.size() {
        let doc_id = (i).to_string();
        let mut doc = coll.get(doc_id.as_str()).get();
        assert_eq!(doc_id, doc["id"]);

        assert_eq!(1, doc.count(".ref"));
        assert_eq!(1 as usize, doc[".ref"].size());
        assert_eq!("product_id_sequence_id", doc[".ref"][0]);

        assert_eq!(1, doc.count("product_id_sequence_id"));
        assert_eq!(expected[i], doc["product_id_sequence_id"]);
    }
}

#[test]
fn UpdateDocumentHavingReferenceField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair."
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients."
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string", "sort": true},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "optional": true}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_c",
                "customer_name": "Jane",
                "product_price": 0
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params =
        params(&[(&*("collection"), &*("Customers")), (&*("q"), &*("*")), (&*("filter_by"), &*("id: 0"))]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);

    let mut coll = collection_create_op.get();
    let mut dirty_values = ("REJECT").to_string();
    let mut update_op = coll.update_matching_filter("id: 0", r#"{"product_price": 0}"#, &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());

    req_params = params(&[(&*("collection"), &*("Customers")), (&*("q"), &*("*")), (&*("filter_by"), &*("id: 0"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(0, res_obj["hits"][0]["document"]["product_price"]);

    let mut doc = coll.get("4").get();
    assert_eq!(0, doc.count("product_id_sequence_id"));

    update_op = coll.update_matching_filter("id: 4", r#"{"product_id": "product_a"}"#, &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());

    doc = coll.get("4").get();
    assert_eq!(1, doc.count("product_id_sequence_id"));
    assert_eq!(0, doc["product_id_sequence_id"]);

    update_op = coll.update_matching_filter("id: 4", r#"{"product_id": "product_b"}"#, &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());

    doc = coll.get("4").get();
    assert_eq!(1, doc.count("product_id_sequence_id"));
    assert_eq!(1, doc["product_id_sequence_id"]);

    schema_json = parse(
        r#"{
                "name": "Users",
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "user_a",
                "name": "Joe"
            }"#,
        ),
        parse(
            r#"{
                "id": "user_b",
                "name": "Dan"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Repos",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "stargazers", "type": "string[]", "reference": "Users.id"}
                ]
            }"#,
    );
    documents = vec![parse(
        r#"{
                "id": "repo_a",
                "name": "Typesense",
                "stargazers": ["user_a", "user_b"]
            }"#,
    )];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params =
        params(&[(&*("collection"), &*("Repos")), (&*("q"), &*("*")), (&*("include_fields"), &*("$Users(name)"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Users"].size());
    assert_eq!("Joe", res_obj["hits"][0]["document"]["Users"][0]["name"]);
    assert_eq!("Dan", res_obj["hits"][0]["document"]["Users"][1]["name"]);

    let mut json = parse(
        r#"{
                    "stargazers": ["user_b"]
                }"#,
    );

    let mut add_op =
        collection_create_op.get().add_with(json.dump(), index_operation_t::UPDATE, "repo_a", DIRTY_VALUES::REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    req_params =
        params(&[(&*("collection"), &*("Repos")), (&*("q"), &*("*")), (&*("include_fields"), &*("$Users(name)"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Users"].size());
    assert_eq!("Dan", res_obj["hits"][0]["document"]["Users"][0]["name"]);
}

#[test]
fn JoinAfterUpdateOfArrayField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut exercise_schema = parse(
        r#"{
                "name": "exercises",
                "enable_nested_fields": true,
                "fields": [
                    {"name":"bodyParts","reference":"bodyParts.uid","type":"string[]"},
                    {"name":"name","type":"string"}]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(exercise_schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut exercise_coll = collection_create_op.get();

    let mut body_parts_schema = parse(
        r#"{
                "name": "bodyParts",
                "enable_nested_fields": true,
                "fields": [
                    {"name":"uid","type":"string"},
                    {"name":"name","type":"string"}]
            }"#,
    );

    collection_create_op = env.create_collection_json(body_parts_schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut part_coll = collection_create_op.get();

    let mut body_part_doc = json!({});

    body_part_doc["name"] = json!("Part 1");
    body_part_doc["uid"] = json!("abcd1");
    part_coll.add(body_part_doc.dump());

    body_part_doc["name"] = json!("Part 2");
    body_part_doc["uid"] = json!("abcd2");
    part_coll.add(body_part_doc.dump());

    body_part_doc["name"] = json!("Part 3");
    body_part_doc["uid"] = json!("abcd3");
    assert!(part_coll.add(body_part_doc.dump()).ok());

    let mut exercise_doc = json!({});
    exercise_doc["id"] = json!("0");
    exercise_doc["name"] = json!("Example 1");
    exercise_doc["bodyParts"] = json!(json!(["abcd1", "abcd2", "abcd3"]));
    assert!(exercise_coll.add(exercise_doc.dump()).ok());

    let mut req_params = params(&[
        (&*("collection"), &*("exercises")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$bodyParts(uid, name, strategy:nest) as parts")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res = parse(&json_res);
    assert_eq!(3 as usize, res["hits"][0]["document"]["bodyParts"].size());
    assert_eq!(3 as usize, res["hits"][0]["document"]["parts"].size());

    exercise_doc = parse(
        r#"{
                        "id": "0",
                        "bodyParts": ["abcd1", "abcd3"]
                    }"#,
    );
    assert!(exercise_coll.add_with(exercise_doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    req_params = params(&[
        (&*("collection"), &*("exercises")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$bodyParts(uid, name, strategy:nest) as parts")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);

    res = parse(&json_res);
    assert_eq!(2 as usize, res["hits"][0]["document"]["bodyParts"].size());
    assert_eq!(2 as usize, res["hits"][0]["document"]["parts"].size());

    exercise_doc["bodyParts"] = json!(Value::Null);
    assert!(exercise_coll.add_with(exercise_doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    req_params = params(&[
        (&*("collection"), &*("exercises")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$bodyParts(uid, name, strategy:nest) as parts")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res = parse(&json_res);
    assert_eq!(0 as usize, res["hits"][0]["document"]["bodyParts"].size());
    assert_eq!(0 as usize, res["hits"][0]["document"]["parts"].size());

    exercise_doc["bodyParts"] = json!(json!(["abcd1"]));
    assert!(exercise_coll.add_with(exercise_doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    req_params = params(&[
        (&*("collection"), &*("exercises")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$bodyParts(uid, name, strategy:nest) as parts")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res = parse(&json_res);
    assert_eq!(1 as usize, res["hits"][0]["document"]["bodyParts"].size());
    assert_eq!(1 as usize, res["hits"][0]["document"]["parts"].size());

    exercise_doc["bodyParts"] = json!(json!([]));
    assert!(exercise_coll.add_with(exercise_doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    req_params = params(&[
        (&*("collection"), &*("exercises")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$bodyParts(uid, name, strategy:nest) as parts")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res = parse(&json_res);
    assert_eq!(0 as usize, res["hits"][0]["document"]["bodyParts"].size());
    assert_eq!(0 as usize, res["hits"][0]["document"]["parts"].size());
}

#[test]
fn FilterByReference_SingleMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Dummy",
                "fields": [
                    {"name": "dummy_id", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut coll = env.get_collection("Products").unwrap();
    let mut search_op = search!(
        coll,
        "s",
        ["product_name"],
        "$foo:=customer_a",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    );
    assert!(!search_op.ok());
    assert_eq!(search_op.error(), "Could not parse the reference filter: `$foo:=customer_a`.");

    search_op = search!(
        coll,
        "s",
        ["product_name"],
        "$foo(:=customer_a",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    );
    assert!(!search_op.ok());
    assert_eq!(search_op.error(), "Could not parse the reference filter: `$foo(:=customer_a`.");

    search_op = search!(
        coll,
        "s",
        ["product_name"],
        "$foo(:=customer_a)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    );
    assert!(!search_op.ok());
    assert_eq!(search_op.error(), "Referenced collection `foo` not found.");

    search_op = search!(
        coll,
        "s",
        ["product_name"],
        "$Dummy(dummy_id:=customer_a)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    );
    assert!(!search_op.ok());
    assert_eq!(search_op.error(), "Failed to join on `Dummy`: No reference field found.");

    search_op = search!(
        coll,
        "s",
        ["product_name"],
        "$Customers(foo:=customer_a)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    );
    assert!(!search_op.ok());
    assert_eq!(
        search_op.error(),
        "Failed to join on `Customers` collection: Could not find a filter field named `foo` in the schema."
    );

    let mut result = search!(
        coll,
        "s",
        ["product_name"],
        "$Customers(customer_id:=customer_a && product_price:<100)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("soap", result["hits"][0]["document"]["product_name"].s());

    let mut req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("Dan")),
        (&*("query_by"), &*("customer_name")),
        (&*("filter_by"), &*("$Products(foo:>3)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op_bool = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op_bool.ok());
    assert_eq!(
        search_op_bool.error(),
        "Failed to join on `Products` collection: Could not find a filter field named `foo` in the schema."
    );

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("Dan")),
        (&*("query_by"), &*("customer_name")),
        (&*("filter_by"), &*("$Products(rating:>3)")),
        (&*("include_fields"), &*("$Products(*, strategy:merge)")),
    ]);

    search_op_bool = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op_bool.ok(), "{}", search_op_bool.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"].s());

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("Dan")),
        (&*("query_by"), &*("customer_name")),
        (&*("filter_by"), &*("$Products(id:*) && product_price:>100")),
        (&*("include_fields"), &*("$Products(*, strategy:merge)")),
    ]);

    search_op_bool = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op_bool.ok(), "{}", search_op_bool.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"].s());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a) && $Customers(product_price:<100)")),
    ]);

    search_op_bool = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op_bool.ok(), "{}", search_op_bool.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(6 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!("customer_a", res_obj["hits"][0]["document"]["Customers"]["customer_id"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["Customers"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a) || $Customers(product_price:<100)")),
    ]);

    search_op_bool = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op_bool.ok(), "{}", search_op_bool.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(6 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!("customer_a", res_obj["hits"][0]["document"]["Customers"]["customer_id"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["Customers"]["product_price"]);

    assert_eq!(6 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!("customer_a", res_obj["hits"][1]["document"]["Customers"][0]["customer_id"]);
    assert_eq!(75, res_obj["hits"][1]["document"]["Customers"][1]["product_price"]);

    let mut customers_coll = env.get_collection("Customers").unwrap();
    customers_coll.remove("0");
    customers_coll.remove("2");
    let mut filter_result = FilterResult::default();
    env.get_collection("Products").unwrap().get_filter_ids_with_lock("id:* || $Customers(id:*)", &mut filter_result);
    assert!(filter_result.coll_to_references.is_some());
    assert_eq!(2, filter_result.count);
    assert_eq!(0, filter_result.docs[0]);
    assert!(filter_result.coll_to_references[0].empty());

    assert_eq!(1, filter_result.docs[1]);
    assert_eq!(1, filter_result.coll_to_references[1].count("Customers"));
    assert_eq!(2, filter_result.coll_to_references[1]["Customers"].count); // Doc 1 and 3 reference product_b.

    env.drop_collection("Customers");
    env.drop_collection("Products");
}

#[test]
fn FilterByReference_MultipleMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Users",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "user_name", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "user_id": "user_a",
                "user_name": "Roshan"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_b",
                "user_name": "Ruby"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_c",
                "user_name": "Joe"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_d",
                "user_name": "Aby"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Repos",
                "fields": [
                    {"name": "repo_id", "type": "string"},
                    {"name": "repo_content", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "repo_id": "repo_a",
                "repo_content": "body1"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "repo_content": "body2"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "repo_content": "body3"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Links",
                "fields": [
                    {"name": "repo_id", "type": "string", "reference": "Repos.repo_id"},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "repo_id": "repo_a",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_a",
                "user_id": "user_c"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_a"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_d"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_a"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_c"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_d"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut coll = env.get_collection("Users").unwrap();

    let mut result = search!(
        coll,
        "R",
        ["user_name"],
        "$Links(repo_id:=repo_b)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    )
    .get();

    assert_eq!(2, result["found"].i());
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("user_b", result["hits"][0]["document"]["user_id"].s());
    assert_eq!("user_a", result["hits"][1]["document"]["user_id"].s());

    env.drop_collection("Users");
    env.drop_collection("Repos");
    env.drop_collection("Links");
}

#[test]
fn AndFilterResults_NoReference() {
    let a = filter_result_t::new(&(0..9).collect::<Vec<u32>>(), None);
    let b = filter_result_t::new(&(2..10u32).filter(|i| i % 3 == 0).collect::<Vec<u32>>(), None);
    // a.docs: [0..8] , b.docs: [3, 6, 9]
    let mut result = filter_result_t::default();
    filter_result_t::and_filter_results(&a, &b, &mut result);
    assert_eq!(2, result.count);
    assert!(result.coll_to_references.is_none());
    let docs = vec![3u32, 6];
    for i in 0..result.count {
        assert_eq!(docs[i], result.docs[i]);
    }
}

#[test]
fn AndFilterResults_WithReferences() {
    let a_docs: Vec<u32> = (0..9).collect();
    let a_refs = a_docs.iter().map(|i| refmap(vec![("foo", rfr(&[10 - i]))])).collect();
    let a = filter_result_t::new(&a_docs, Some(a_refs));
    let b_docs: Vec<u32> = (2..10u32).filter(|i| i % 3 == 0).collect();
    let b_refs = b_docs.iter().map(|i| refmap(vec![("bar", rfr(&[2 * i]))])).collect();
    let b = filter_result_t::new(&b_docs, Some(b_refs));
    // a.docs: [0..8] , b.docs: [3, 6, 9]
    let mut result = filter_result_t::default();
    filter_result_t::and_filter_results(&a, &b, &mut result);
    assert_eq!(2, result.count);
    let refs = result.coll_to_references.as_ref().expect("references");
    assert_eq!(2, refs[0].len());
    assert!(refs[0].contains_key("foo"));
    assert!(refs[0].contains_key("bar"));
    let (docs, foo_reference, bar_reference) = (vec![3u32, 6], vec![7u32, 4], vec![6u32, 12]);
    for i in 0..result.count {
        assert_eq!(docs[i], result.docs[i]);
        assert_eq!(1, refs[i]["foo"].count);
        assert_eq!(foo_reference[i], refs[i]["foo"].docs[0]);
        assert_eq!(1, refs[i]["bar"].count);
        assert_eq!(bar_reference[i], refs[i]["bar"].docs[0]);
    }
}

#[test]
fn OrFilterResults_NoReference() {
    let a = filter_result_t::new(&(2..10u32).filter(|i| i % 3 == 0).collect::<Vec<u32>>(), None);
    let mut b = filter_result_t::default();
    // a.docs: [3, 6, 9], b.docs: []
    let mut result1 = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result1);
    assert_eq!(3, result1.count);
    assert!(result1.coll_to_references.is_none());
    let mut expected = vec![3u32, 6, 9];
    for i in 0..result1.count {
        assert_eq!(expected[i], result1.docs[i]);
    }
    b = filter_result_t::new(&(0..9).collect::<Vec<u32>>(), None);
    // a.docs: [3, 6, 9], b.docs: [0..8]
    let mut result2 = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result2);
    assert_eq!(10, result2.count);
    assert!(result2.coll_to_references.is_none());
    expected = (0..10).collect();
    for i in 0..result2.count {
        assert_eq!(expected[i], result2.docs[i]);
    }
    // v31's test writes the vector into `a.docs` (`a.docs[j++] = i`), so `c` stays empty.
    let c = filter_result_t::default();
    let mut result3 = filter_result_t::default();
    // b.docs: [0..8], c.docs: [0, 4, 5]
    filter_result_t::or_filter_results(&b, &c, &mut result3);
    assert_eq!(9, result3.count);
    assert!(result3.coll_to_references.is_none());
    expected = (0..9).collect();
    for i in 0..result3.count {
        assert_eq!(expected[i], result3.docs[i]);
    }
}

#[test]
fn OrFilterResults_WithReferences() {
    let a_docs: Vec<u32> = (2..10u32).filter(|i| i % 3 == 0).collect();
    let a = filter_result_t::new(&a_docs, Some(a_docs.iter().map(|i| refmap(vec![("foo", rfr(&[2 * i]))])).collect()));
    let mut b = filter_result_t::default();
    // a.docs: [3, 6, 9], b.docs: []
    let mut result1 = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result1);
    assert_eq!(3, result1.count);
    let refs1 = result1.coll_to_references.as_ref().expect("references");
    assert_eq!(1, refs1[0].len());
    assert!(refs1[0].contains_key("foo"));
    let (mut expected, foo_reference) = (vec![3u32, 6, 9], vec![6u32, 12, 18]);
    for i in 0..result1.count {
        assert_eq!(expected[i], result1.docs[i]);
        assert_eq!(1, refs1[i]["foo"].count);
        assert_eq!(foo_reference[i], refs1[i]["foo"].docs[0]);
    }
    let b_docs: Vec<u32> = (0..9).collect();
    b = filter_result_t::new(&b_docs, Some(b_docs.iter().map(|i| refmap(vec![("bar", rfr(&[10 - i]))])).collect()));
    // a.docs: [3, 6, 9], b.docs: [0..8]
    let mut result2 = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result2);
    assert_eq!(10, result2.count);
    expected = (0..10).collect();
    let foo_map: std::collections::BTreeMap<u32, u32> = [(3, 6), (6, 12), (9, 18)].into_iter().collect();
    let bar_map: std::collections::BTreeMap<u32, u32> =
        [(0, 10), (1, 9), (2, 8), (3, 7), (4, 6), (5, 5), (6, 4), (7, 3), (8, 2)].into_iter().collect();
    let refs2 = result2.coll_to_references.as_ref().expect("references");
    for i in 0..result2.count {
        let d = i as u32;
        assert_eq!(expected[i], result2.docs[i]);
        match foo_map.get(&d) {
            Some(r) => {
                assert_eq!(1, refs2[i]["foo"].count);
                assert_eq!(*r, refs2[i]["foo"].docs[0]);
            }
            None => assert!(!refs2[i].contains_key("foo")),
        }
        match bar_map.get(&d) {
            Some(r) => {
                assert_eq!(1, refs2[i]["bar"].count);
                assert_eq!(*r, refs2[i]["bar"].docs[0]);
            }
            None => assert!(!refs2[i].contains_key("bar")),
        }
    }
    let baz_map: std::collections::BTreeMap<u32, u32> = [(0, 2), (4, 0), (5, 8)].into_iter().collect();
    let c_docs: Vec<u32> = baz_map.keys().copied().collect();
    let c = filter_result_t::new(&c_docs, Some(baz_map.values().map(|r| refmap(vec![("baz", rfr(&[*r]))])).collect()));
    let mut result3 = filter_result_t::default();
    // b.docs: [0..8], c.docs: [0, 4, 5]
    filter_result_t::or_filter_results(&b, &c, &mut result3);
    assert_eq!(9, result3.count);
    expected = (0..9).collect();
    let refs3 = result3.coll_to_references.as_ref().expect("references");
    for i in 0..result3.count {
        let d = i as u32;
        assert_eq!(expected[i], result3.docs[i]);
        match bar_map.get(&d) {
            Some(r) => {
                assert_eq!(1, refs3[i]["bar"].count);
                assert_eq!(*r, refs3[i]["bar"].docs[0]);
            }
            None => assert!(!refs3[i].contains_key("bar")),
        }
        match baz_map.get(&d) {
            Some(r) => {
                assert_eq!(1, refs3[i]["baz"].count);
                assert_eq!(*r, refs3[i]["baz"].docs[0]);
            }
            None => assert!(!refs3[i].contains_key("baz")),
        }
    }
}

#[test]
fn OrFilterResults_NullReferencesOnLeft() {
    let a = filter_result_t::new(&[1, 2, 4], None);
    let b = filter_result_t::new(
        &[2, 3],
        Some(vec![
            refmap(vec![("foo", rfr_nested(&[20], vec![refmap(vec![("bar", rfr(&[200]))])]))]),
            refmap(vec![("foo", rfr_nested(&[30], vec![refmap(vec![("bar", rfr(&[300]))])]))]),
        ]),
    );
    let mut result = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result);
    assert_eq!(4, result.count);
    let refs = result.coll_to_references.as_ref().expect("references");
    assert_eq!(1, result.docs[0]);
    assert!(refs[0].is_empty());
    for (i, doc, foo, bar) in [(1usize, 2u32, 20u32, 200u32), (2, 3, 30, 300)] {
        assert_eq!(doc, result.docs[i]);
        assert!(refs[i].contains_key("foo"));
        let foo_reference = &refs[i]["foo"];
        assert_eq!(1, foo_reference.count);
        assert_eq!(foo, foo_reference.docs[0]);
        let nested = foo_reference.coll_to_references.as_ref().expect("nested references");
        assert!(nested[0].contains_key("bar"));
        assert_eq!(bar, nested[0]["bar"].docs[0]);
    }
    assert_eq!(4, result.docs[3]);
    assert!(refs[3].is_empty());
}

#[test]
fn OrFilterResults_NullReferencesOnRight() {
    let a = filter_result_t::new(
        &[2, 3],
        Some(vec![
            refmap(vec![("foo", rfr_nested(&[20], vec![refmap(vec![("bar", rfr(&[200]))])]))]),
            refmap(vec![("foo", rfr_nested(&[30], vec![refmap(vec![("bar", rfr(&[300]))])]))]),
        ]),
    );
    let b = filter_result_t::new(&[1, 2, 4], None);
    let mut result = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result);
    assert_eq!(4, result.count);
    let refs = result.coll_to_references.as_ref().expect("references");
    assert_eq!(1, result.docs[0]);
    assert!(refs[0].is_empty());
    for (i, doc, foo, bar) in [(1usize, 2u32, 20u32, 200u32), (2, 3, 30, 300)] {
        assert_eq!(doc, result.docs[i]);
        assert!(refs[i].contains_key("foo"));
        let foo_reference = &refs[i]["foo"];
        assert_eq!(1, foo_reference.count);
        assert_eq!(foo, foo_reference.docs[0]);
        let nested = foo_reference.coll_to_references.as_ref().expect("nested references");
        assert!(nested[0].contains_key("bar"));
        assert_eq!(bar, nested[0]["bar"].docs[0]);
    }
    assert_eq!(4, result.docs[3]);
    assert!(refs[3].is_empty());
}

#[test]
fn AndFilterResults_WithNestedReferences() {
    let l2 = |doc: u32, l3: &str, l3doc: u32| {
        refmap(vec![("L2", rfr_nested(&[doc], vec![refmap(vec![(l3, rfr(&[l3doc]))])]))])
    };
    let mut a = filter_result_t::new(&[1, 3], Some(vec![l2(2, "L3_1", 1), l2(0, "L3_1", 0)]));
    let mut b = filter_result_t::new(&[2, 3], Some(vec![l2(1, "L3_2", 1), l2(0, "L3_2", 1)]));
    let mut result_1 = filter_result_t::default();
    filter_result_t::and_filter_results(&a, &b, &mut result_1);
    assert_eq!(1, result_1.count);
    assert_eq!(3, result_1.docs[0]);
    let refs = result_1.coll_to_references.as_ref().expect("references");
    assert_eq!(1, refs[0].len());
    let doc_3_l2 = &refs[0]["L2"];
    assert_eq!(1, doc_3_l2.count);
    assert_eq!(0, doc_3_l2.docs[0]);
    let nested = doc_3_l2.coll_to_references.as_ref().expect("nested");
    assert_eq!(2, nested[0].len());
    // Since the ANDed results don't have any common references, we combine the reference result.
    assert_eq!(1, nested[0]["L3_1"].count);
    assert_eq!(0, nested[0]["L3_1"].docs[0]);
    assert!(nested[0]["L3_1"].coll_to_references.is_none());
    assert_eq!(1, nested[0]["L3_2"].count);
    assert_eq!(1, nested[0]["L3_2"].docs[0]);
    assert!(nested[0]["L3_2"].coll_to_references.is_none());

    a = filter_result_t::new(&[1, 3], Some(vec![l2(1, "L3_1", 1), l2(0, "L3_1", 3)]));
    b = filter_result_t::new(&[1, 3], Some(vec![l2(1, "L3_1", 0), l2(0, "L3_1", 3)]));
    let mut result_2 = filter_result_t::default();
    filter_result_t::and_filter_results(&a, &b, &mut result_2);
    assert_eq!(1, result_2.count);
    assert_eq!(3, result_2.docs[0]);
    let refs = result_2.coll_to_references.as_ref().expect("references");
    assert_eq!(1, refs[0].len());
    let doc_3_l2 = &refs[0]["L2"];
    assert_eq!(1, doc_3_l2.count);
    assert_eq!(0, doc_3_l2.docs[0]);
    let nested = doc_3_l2.coll_to_references.as_ref().expect("nested");
    assert_eq!(1, nested[0].len());
    assert_eq!(1, nested[0]["L3_1"].count);
    assert_eq!(3, nested[0]["L3_1"].docs[0]);
    assert!(nested[0]["L3_1"].coll_to_references.is_none());
}

#[test]
fn OrFilterResults_WithNestedReferences() {
    let l2 = |doc: u32, l3: &str, l3doc: u32| {
        refmap(vec![("L2", rfr_nested(&[doc], vec![refmap(vec![(l3, rfr(&[l3doc]))])]))])
    };
    let a_result = filter_result_t::new(&[1, 3], Some(vec![l2(2, "L3_1", 1), l2(0, "L3_1", 0)]));
    let b_result = filter_result_t::new(&[2, 3], Some(vec![l2(1, "L3_2", 1), l2(0, "L3_2", 0)]));
    let mut or_result = filter_result_t::default();
    filter_result_t::or_filter_results(&a_result, &b_result, &mut or_result);
    assert_eq!(3, or_result.count);
    let expected = vec![1u32, 2, 3];
    for i in 0..expected.len() {
        assert_eq!(expected[i], or_result.docs[i]);
    }
    let refs = or_result.coll_to_references.as_ref().expect("references");
    for (i, l2doc, l3, l3doc) in [(0usize, 2u32, "L3_1", 1u32), (1, 1, "L3_2", 1)] {
        assert_eq!(1, refs[i].len());
        let r = &refs[i]["L2"];
        assert_eq!(1, r.count);
        assert_eq!(l2doc, r.docs[0]);
        let nested = r.coll_to_references.as_ref().expect("nested");
        assert_eq!(1, nested[0].len());
        assert_eq!(1, nested[0][l3].count);
        assert_eq!(l3doc, nested[0][l3].docs[0]);
        assert!(nested[0][l3].coll_to_references.is_none());
    }
    assert_eq!(1, refs[2].len());
    let r = &refs[2]["L2"];
    assert_eq!(1, r.count);
    assert_eq!(0, r.docs[0]);
    let nested = r.coll_to_references.as_ref().expect("nested");
    assert_eq!(2, nested[0].len());
    for l3 in ["L3_1", "L3_2"] {
        assert_eq!(1, nested[0][l3].count);
        assert_eq!(0, nested[0][l3].docs[0]);
        assert!(nested[0][l3].coll_to_references.is_none());
    }

    // Regression case for OR-ing the same joined collection when each reference doc
    // also carries nested references of its own.
    let a = filter_result_t::new(
        &[10],
        Some(vec![refmap(vec![("foo", rfr_nested(&[101], vec![refmap(vec![("bar", rfr(&[1001]))])]))])]),
    );
    let b = filter_result_t::new(
        &[10],
        Some(vec![refmap(vec![("foo", rfr_nested(&[202], vec![refmap(vec![("bar", rfr(&[2002]))])]))])]),
    );
    let mut result = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result);
    assert_eq!(1, result.count);
    assert_eq!(10, result.docs[0]);
    let refs = result.coll_to_references.as_ref().expect("references");
    let foo_result = &refs[0]["foo"];
    assert_eq!(2, foo_result.count);
    assert_eq!(101, foo_result.docs[0]);
    assert_eq!(202, foo_result.docs[1]);
    let nested = foo_result.coll_to_references.as_ref().expect("nested");
    assert_eq!(1001, nested[0]["bar"].docs[0]);
    assert_eq!(2002, nested[1]["bar"].docs[0]);
}

#[test]
fn FilterByNReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Users",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "user_name", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "user_id": "user_a",
                "user_name": "Roshan"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_b",
                "user_name": "Ruby"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_c",
                "user_name": "Joe"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_d",
                "user_name": "Aby"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Repos",
                "fields": [
                    {"name": "repo_id", "type": "string"},
                    {"name": "repo_content", "type": "string"},
                    {"name": "repo_stars", "type": "int32"},
                    {"name": "repo_is_private", "type": "bool"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "repo_id": "repo_a",
                "repo_content": "body1",
                "repo_stars": 431,
                "repo_is_private": true
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "repo_content": "body2",
                "repo_stars": 4562,
                "repo_is_private": false
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "repo_content": "body3",
                "repo_stars": 945,
                "repo_is_private": false
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Links",
                "fields": [
                    {"name": "repo_id", "type": "string", "reference": "Repos.repo_id"},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "repo_id": "repo_a",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_a",
                "user_id": "user_c"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_a"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_d"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_a"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_c"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_d"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Organizations",
                "fields": [
                    {"name": "org_id", "type": "string"},
                    {"name": "org_name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![parse(
        r#"{
                "org_id": "org_a",
                "org_name": "Typesense"
            }"#,
    )];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Participants",
                "fields": [
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"},
                    {"name": "org_id", "type": "string", "reference": "Organizations.org_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "user_id": "user_a",
                "org_id": "org_a"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_b",
                "org_id": "org_a"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_d",
                "org_id": "org_a"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut coll = env.get_collection("Users").unwrap();

    let mut result = search!(
        coll,
        "R",
        ["user_name"],
        "$Participants(org_id:=org_a) && $Links(repo_id:=repo_b)",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    )
    .get();

    assert_eq!(2, result["found"].i());
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("user_b", result["hits"][0]["document"]["user_id"].s());
    assert_eq!("user_a", result["hits"][1]["document"]["user_id"].s());

    env.drop_collection("Users");
    env.drop_collection("Repos");
    env.drop_collection("Links");
}

#[test]
fn FilterByNestedReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Coll_A",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "title": "coll_a_0"
            }"#,
        ),
        parse(
            r#"{
                "title": "coll_a_1"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }
    schema_json = parse(
        r#"{
                "name": "Coll_B",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "ref_coll_a", "type": "string", "reference": "Coll_A.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "title": "coll_b_0",
                "ref_coll_a": "1"
            }"#,
        ),
        parse(
            r#"{
                "title": "coll_b_1",
                "ref_coll_a": "0"
            }"#,
        ),
        parse(
            r#"{
                "title": "coll_b_2",
                "ref_coll_a": "0"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }
    schema_json = parse(
        r#"{
                "name": "Coll_C",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "ref_coll_b", "type": "string[]", "reference": "Coll_B.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "title": "coll_c_0",
                "ref_coll_b": ["0"]
            }"#,
        ),
        parse(
            r#"{
                "title": "coll_c_1",
                "ref_coll_b": ["1"]
            }"#,
        ),
        parse(
            r#"{
                "title": "coll_c_2",
                "ref_coll_b": ["0", "1"]
            }"#,
        ),
        parse(
            r#"{
                "title": "coll_c_3",
                "ref_coll_b": ["2"]
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Coll_A")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Coll_B($Coll_C(id: [1, 3]))")),
        (&*("include_fields"), &*("title, $Coll_B(title, $Coll_C(title))")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("coll_a_0", res_obj["hits"][0]["document"]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Coll_B"].size());
    assert_eq!("coll_b_1", res_obj["hits"][0]["document"]["Coll_B"][0]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_B"][0]["Coll_C"].size());
    assert_eq!("coll_c_1", res_obj["hits"][0]["document"]["Coll_B"][0]["Coll_C"][0]["title"]);
    assert_eq!("coll_b_2", res_obj["hits"][0]["document"]["Coll_B"][1]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_B"][1]["Coll_C"].size());
    assert_eq!("coll_c_3", res_obj["hits"][0]["document"]["Coll_B"][1]["Coll_C"][0]["title"]);

    req_params = params(&[
        (&*("collection"), &*("Coll_A")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Coll_B($Coll_C(id: != 0))")),
        (&*("include_fields"), &*("title, $Coll_B(title, $Coll_C(title), strategy:nest_array)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("coll_a_1", res_obj["hits"][0]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_B"].size());
    assert_eq!("coll_b_0", res_obj["hits"][0]["document"]["Coll_B"][0]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_B"][0]["Coll_C"].size());
    assert_eq!("coll_c_2", res_obj["hits"][0]["document"]["Coll_B"][0]["Coll_C"][0]["title"]);

    assert_eq!("coll_a_0", res_obj["hits"][1]["document"]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Coll_B"].size());
    assert_eq!("coll_b_1", res_obj["hits"][1]["document"]["Coll_B"][0]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Coll_B"][0]["Coll_C"].size());
    assert_eq!("coll_c_1", res_obj["hits"][1]["document"]["Coll_B"][0]["Coll_C"][0]["title"]);
    assert_eq!("coll_c_2", res_obj["hits"][1]["document"]["Coll_B"][0]["Coll_C"][1]["title"]);
    assert_eq!("coll_b_2", res_obj["hits"][1]["document"]["Coll_B"][1]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["Coll_B"][1]["Coll_C"].size());
    assert_eq!("coll_c_3", res_obj["hits"][1]["document"]["Coll_B"][1]["Coll_C"][0]["title"]);

    req_params = params(&[
        (&*("collection"), &*("Coll_C")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Coll_B($Coll_A(id: 0))")),
        (&*("include_fields"), &*("title, $Coll_B(title, $Coll_A(title))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("coll_c_3", res_obj["hits"][0]["document"]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Coll_B"].size());
    assert_eq!("coll_b_2", res_obj["hits"][0]["document"]["Coll_B"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_B"]["Coll_A"].size());
    assert_eq!("coll_a_0", res_obj["hits"][0]["document"]["Coll_B"]["Coll_A"]["title"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("coll_c_2", res_obj["hits"][1]["document"]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Coll_B"].size());
    assert_eq!("coll_b_1", res_obj["hits"][1]["document"]["Coll_B"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["Coll_B"]["Coll_A"].size());
    assert_eq!("coll_a_0", res_obj["hits"][1]["document"]["Coll_B"]["Coll_A"]["title"]);

    assert_eq!(2 as usize, res_obj["hits"][2]["document"].size());
    assert_eq!("coll_c_1", res_obj["hits"][2]["document"]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][2]["document"]["Coll_B"].size());
    assert_eq!("coll_b_1", res_obj["hits"][2]["document"]["Coll_B"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["Coll_B"]["Coll_A"].size());
    assert_eq!("coll_a_0", res_obj["hits"][2]["document"]["Coll_B"]["Coll_A"]["title"]);

    schema_json = parse(
        r#"{
                "name": "Coll_D",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "ref_coll_c", "type": "string[]", "reference": "Coll_C.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "title": "coll_d_0",
                "ref_coll_c": []
            }"#,
        ),
        parse(
            r#"{
                "title": "coll_d_1",
                "ref_coll_c": ["1", "3"]
            }"#,
        ),
        parse(
            r#"{
                "title": "coll_d_2",
                "ref_coll_c": ["2", "3"]
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Coll_B")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Coll_C($Coll_D(id: *))")),
        (&*("include_fields"), &*("title, $Coll_C(title, $Coll_D(title, strategy:nest_array), strategy:nest_array)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("coll_b_2", res_obj["hits"][0]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_C"].size());
    assert_eq!("coll_c_3", res_obj["hits"][0]["document"]["Coll_C"][0]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Coll_C"][0]["Coll_D"].size());
    assert_eq!("coll_d_1", res_obj["hits"][0]["document"]["Coll_C"][0]["Coll_D"][0]["title"]);
    assert_eq!("coll_d_2", res_obj["hits"][0]["document"]["Coll_C"][0]["Coll_D"][1]["title"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("coll_b_1", res_obj["hits"][1]["document"]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Coll_C"].size());
    assert_eq!("coll_c_1", res_obj["hits"][1]["document"]["Coll_C"][0]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["Coll_C"][0]["Coll_D"].size());
    assert_eq!("coll_d_1", res_obj["hits"][1]["document"]["Coll_C"][0]["Coll_D"][0]["title"]);
    assert_eq!("coll_c_2", res_obj["hits"][1]["document"]["Coll_C"][1]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["Coll_C"][1]["Coll_D"].size());
    assert_eq!("coll_d_2", res_obj["hits"][1]["document"]["Coll_C"][1]["Coll_D"][0]["title"]);

    assert_eq!(2 as usize, res_obj["hits"][2]["document"].size());
    assert_eq!("coll_b_0", res_obj["hits"][2]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["Coll_C"].size());
    assert_eq!("coll_c_2", res_obj["hits"][2]["document"]["Coll_C"][0]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["Coll_C"][0]["Coll_D"].size());
    assert_eq!("coll_d_2", res_obj["hits"][2]["document"]["Coll_C"][0]["Coll_D"][0]["title"]);

    req_params = params(&[
        (&*("collection"), &*("Coll_D")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Coll_C($Coll_B(id: [0, 1]))")),
        (&*("include_fields"), &*("title, $Coll_C(title, $Coll_B(title, strategy:nest_array), strategy:nest_array)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("coll_d_2", res_obj["hits"][0]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_C"].size());
    assert_eq!("coll_c_2", res_obj["hits"][0]["document"]["Coll_C"][0]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Coll_C"][0]["Coll_B"].size());
    assert_eq!("coll_b_0", res_obj["hits"][0]["document"]["Coll_C"][0]["Coll_B"][0]["title"]);
    assert_eq!("coll_b_1", res_obj["hits"][0]["document"]["Coll_C"][0]["Coll_B"][1]["title"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("coll_d_1", res_obj["hits"][1]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["Coll_C"].size());
    assert_eq!("coll_c_1", res_obj["hits"][1]["document"]["Coll_C"][0]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["Coll_C"][0]["Coll_B"].size());
    assert_eq!("coll_b_1", res_obj["hits"][1]["document"]["Coll_C"][0]["Coll_B"][0]["title"]);

    let mut doc = parse(
        r#"{
                "title": "coll_b_3",
                "ref_coll_a": "0"
            }"#,
    );
    let mut doc_add_op = env.get_collection("Coll_B").unwrap().add(doc.dump());
    if !doc_add_op.ok() {}
    assert!(doc_add_op.ok(), "{}", doc_add_op.error());

    doc = parse(
        r#"{
                "title": "coll_c_4",
                "ref_coll_b": ["3"]
            }"#,
    );
    doc_add_op = env.get_collection("Coll_C").unwrap().add(doc.dump());
    if !doc_add_op.ok() {}
    assert!(doc_add_op.ok(), "{}", doc_add_op.error());

    doc = parse(
        r#"{
                "title": "coll_d_3",
                "ref_coll_c": ["4"]
            }"#,
    );
    doc_add_op = env.get_collection("Coll_D").unwrap().add(doc.dump());
    if !doc_add_op.ok() {}
    assert!(doc_add_op.ok(), "{}", doc_add_op.error());

    req_params = params(&[
        (&*("collection"), &*("Coll_D")),
        (&*("q"), &*("coll_d_3")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*("$Coll_C(id:*)")),
        (&*("include_fields"), &*("title, $Coll_C(title), $Coll_B(title, $Coll_A(title))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("coll_d_3", res_obj["hits"][0]["document"]["title"]);

    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_C"].size());
    assert_eq!("coll_c_4", res_obj["hits"][0]["document"]["Coll_C"]["title"]);

    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_B"].size());
    assert_eq!("coll_b_3", res_obj["hits"][0]["document"]["Coll_B"][0]["title"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["Coll_B"][0].count("Coll_A"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_B"][0]["Coll_A"].size());
    assert_eq!("coll_a_0", res_obj["hits"][0]["document"]["Coll_B"][0]["Coll_A"]["title"]);

    schema_json = parse(
        r#"{
                "name": "Coll_E",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "ref_coll_b", "type": "string", "reference": "Coll_B.id"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    doc = parse(
        r#"{
                "title": "coll_e_0",
                "ref_coll_b": "3"
            }"#,
    );
    doc_add_op = env.get_collection("Coll_E").unwrap().add(doc.dump());
    if !doc_add_op.ok() {}
    assert!(doc_add_op.ok(), "{}", doc_add_op.error());

    req_params = params(&[
        (&*("collection"), &*("Coll_D")),
        (&*("q"), &*("coll_d_3")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*("$Coll_C(id:*)")),
        (&*("include_fields"), &*("title, $Coll_C(title), $Coll_B(title, $Coll_E(title))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("coll_d_3", res_obj["hits"][0]["document"]["title"]);

    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_C"].size());
    assert_eq!("coll_c_4", res_obj["hits"][0]["document"]["Coll_C"]["title"]);

    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Coll_B"].size());
    assert_eq!("coll_b_3", res_obj["hits"][0]["document"]["Coll_B"][0]["title"]);
    assert_eq!(0, res_obj["hits"][0]["document"]["Coll_B"][0].count("Coll_E"));

    schema_json = parse(
        r#"{
                "name": "products",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "title": "shampoo"
            }"#,
        ),
        parse(
            r#"{
                "title": "soap"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "product_variants",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "product_id", "type": "string", "reference": "products.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "title": "panteen",
                "product_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "title": "loreal",
                "product_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "title": "pears",
                "product_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "title": "lifebuoy",
                "product_id": "1"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "retailers",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "location", "type": "geopoint"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "title": "retailer 1",
                "location": [48.872576479306765, 2.332291112241466]
            }"#,
        ),
        parse(
            r#"{
                "title": "retailer 2",
                "location": [48.888286721920934, 2.342340862419206]
            }"#,
        ),
        parse(
            r#"{
                "title": "retailer 3",
                "location": [48.87538726829884, 2.296113163780903]
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "inventory",
                "fields": [
                    {"name": "qty", "type": "int32"},
                    {"name": "retailer_id", "type": "string", "reference": "retailers.id"},
                    {"name": "product_variant_id", "type": "string", "reference": "product_variants.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "qty": "1",
                "retailer_id": "0",
                "product_variant_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "qty": "2",
                "retailer_id": "0",
                "product_variant_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "qty": "3",
                "retailer_id": "0",
                "product_variant_id": "2"
            }"#,
        ),
        parse(
            r#"{
                "qty": "4",
                "retailer_id": "0",
                "product_variant_id": "3"
            }"#,
        ),
        parse(
            r#"{
                "qty": "5",
                "retailer_id": "1",
                "product_variant_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "qty": "6",
                "retailer_id": "1",
                "product_variant_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "qty": "7",
                "retailer_id": "1",
                "product_variant_id": "2"
            }"#,
        ),
        parse(
            r#"{
                "qty": "8",
                "retailer_id": "1",
                "product_variant_id": "3"
            }"#,
        ),
        parse(
            r#"{
                "qty": "9",
                "retailer_id": "2",
                "product_variant_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "qty": "10",
                "retailer_id": "2",
                "product_variant_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "qty": "11",
                "retailer_id": "2",
                "product_variant_id": "2"
            }"#,
        ),
        parse(
            r#"{
                "qty": "12",
                "retailer_id": "2",
                "product_variant_id": "3"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("products")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("$product_variants($inventory($retailers(location:(48.87538726829884, 2.296113163780903,1 km))))"),
        ),
        (&*("include_fields"), &*("$product_variants(id,$inventory(qty,sku,$retailers(id,title)))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("soap", res_obj["hits"][0]["document"]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["product_variants"].size());

    assert_eq!("2", res_obj["hits"][0]["document"]["product_variants"][0]["id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["product_variants"][0]["inventory"].size());
    assert_eq!(11, res_obj["hits"][0]["document"]["product_variants"][0]["inventory"]["qty"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["product_variants"][0]["inventory"]["retailers"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["product_variants"][0]["inventory"]["retailers"]["id"]);
    assert_eq!("retailer 3", res_obj["hits"][0]["document"]["product_variants"][0]["inventory"]["retailers"]["title"]);

    assert_eq!("3", res_obj["hits"][0]["document"]["product_variants"][1]["id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["product_variants"][1]["inventory"].size());
    assert_eq!(12, res_obj["hits"][0]["document"]["product_variants"][1]["inventory"]["qty"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["product_variants"][1]["inventory"]["retailers"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["product_variants"][1]["inventory"]["retailers"]["id"]);
    assert_eq!("retailer 3", res_obj["hits"][0]["document"]["product_variants"][1]["inventory"]["retailers"]["title"]);

    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["title"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["product_variants"].size());

    assert_eq!("0", res_obj["hits"][1]["document"]["product_variants"][0]["id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["product_variants"][0]["inventory"].size());
    assert_eq!(9, res_obj["hits"][1]["document"]["product_variants"][0]["inventory"]["qty"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["product_variants"][0]["inventory"]["retailers"].size());
    assert_eq!("2", res_obj["hits"][1]["document"]["product_variants"][0]["inventory"]["retailers"]["id"]);
    assert_eq!("retailer 3", res_obj["hits"][1]["document"]["product_variants"][0]["inventory"]["retailers"]["title"]);

    assert_eq!("1", res_obj["hits"][1]["document"]["product_variants"][1]["id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["product_variants"][1]["inventory"].size());
    assert_eq!(10, res_obj["hits"][1]["document"]["product_variants"][1]["inventory"]["qty"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["product_variants"][1]["inventory"]["retailers"].size());
    assert_eq!("2", res_obj["hits"][1]["document"]["product_variants"][1]["inventory"]["retailers"]["id"]);
    assert_eq!("retailer 3", res_obj["hits"][1]["document"]["product_variants"][1]["inventory"]["retailers"]["title"]);

    req_params = params(&[
        (&*("collection"), &*("products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$product_variants($inventory($retailers(id: [0, 1]) && qty: [4..5]))")),
        (&*("include_fields"), &*("$product_variants(id,$inventory(qty,sku,$retailers(id,title)))")),
        (&*("exclude_fields"), &*("$product_variants($inventory($retailers(id)))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("soap", res_obj["hits"][0]["document"]["title"]);
    assert_eq!("3", res_obj["hits"][0]["document"]["product_variants"]["id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["product_variants"]["inventory"].size());
    assert_eq!(4, res_obj["hits"][0]["document"]["product_variants"]["inventory"]["qty"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["product_variants"]["inventory"]["retailers"].size());
    assert_eq!("retailer 1", res_obj["hits"][0]["document"]["product_variants"]["inventory"]["retailers"]["title"]);

    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["title"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["product_variants"]["id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["product_variants"]["inventory"].size());
    assert_eq!(5, res_obj["hits"][1]["document"]["product_variants"]["inventory"]["qty"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["product_variants"]["inventory"]["retailers"].size());
    assert_eq!("retailer 2", res_obj["hits"][1]["document"]["product_variants"]["inventory"]["retailers"]["title"]);
}

#[test]
fn OrFilterWithWildcardPreservesNestedJoinReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "product_without_variations",
                "title": "standalone product"
            }"#,
        ),
        parse(
            r#"{
                "id": "product_with_variations",
                "title": "product with variations"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "CategoryDiscounts",
                "fields": [
                    {"name": "label", "type": "string"}
                ]
            }"#,
    );
    documents = vec![parse(
        r#"{
                "id": "discount_10",
                "label": "ten percent"
            }"#,
    )];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Variations",
                "fields": [
                    {"name": "sku", "type": "string"},
                    {"name": "product_id", "type": "string", "reference": "Products.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "variation_without_discount",
                "sku": "plain",
                "product_id": "product_with_variations"
            }"#,
        ),
        parse(
            r#"{
                "id": "variation_with_discount",
                "sku": "discounted",
                "product_id": "product_with_variations"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "CategoryDiscounts_Variations",
                "fields": [
                    {"name": "category_discount_id", "type": "string", "reference": "CategoryDiscounts.id"},
                    {"name": "variation_id", "type": "string", "reference": "Variations.id"}
                ]
            }"#,
    );
    documents = vec![parse(
        r#"{
                "id": "discount_variation_link",
                "category_discount_id": "discount_10",
                "variation_id": "variation_with_discount"
            }"#,
    )];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("id:* || $Variations(id:* || $CategoryDiscounts_Variations($CategoryDiscounts(id:*)))")),
        (
            &*("include_fields"),
            &*("id,title,$Variations(id,sku,$CategoryDiscounts_Variations(id,$CategoryDiscounts(id,label),strategy:nest_array),strategy:nest_array)"),
        ),
        (&*("per_page"), &*("10")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());

    let mut products_by_id: std::collections::BTreeMap<String, Value> = Default::default();
    for hit in res_obj["hits"].iter() {
        products_by_id.emplace(hit["document"]["id"].s(), &hit["document"]);
    }

    assert_eq!(1, products_by_id.count("product_without_variations"));
    assert_eq!(0, products_by_id["product_without_variations"].count("Variations"));

    assert_eq!(1, products_by_id.count("product_with_variations"));
    let mut product = products_by_id["product_with_variations"].clone();
    assert_eq!(1, product.count("Variations"));
    assert_eq!(2 as usize, product["Variations"].size());

    let mut variations_by_id: std::collections::BTreeMap<String, Value> = Default::default();
    for variation in product["Variations"].iter() {
        variations_by_id.emplace(variation["id"].s(), variation);
    }

    assert_eq!(1, variations_by_id.count("variation_without_discount"));
    assert_eq!(1, variations_by_id.count("variation_with_discount"));

    let mut discounted_variation = variations_by_id["variation_with_discount"].clone();
    assert_eq!("discounted", discounted_variation["sku"]);
    assert_eq!(1, discounted_variation.count("CategoryDiscounts_Variations"));
    assert_eq!(1 as usize, discounted_variation["CategoryDiscounts_Variations"].size());

    let mut discount_link = discounted_variation["CategoryDiscounts_Variations"][0].clone();
    assert_eq!("discount_variation_link", discount_link["id"]);
    assert_eq!(1, discount_link.count("CategoryDiscounts"));
    assert_eq!("discount_10", discount_link["CategoryDiscounts"]["id"]);
    assert_eq!("ten percent", discount_link["CategoryDiscounts"]["label"]);
}

#[test]
fn JoinIncludeExcludeFieldsTest_ErrorHandling() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("$foo.bar")),
    ]);

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(
        "Invalid reference `$foo.bar` in include_fields/exclude_fields, expected `$CollectionName(fieldA, ...)`.",
        search_op.error()
    );

    req_params.insert(("include_fields").to_string(), ("$foo(bar").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(
        "Invalid reference `$foo(bar` in include_fields/exclude_fields, expected `$CollectionName(fieldA, ...)`.",
        search_op.error()
    );

    req_params.insert(("include_fields").to_string(), ("$foo(bar)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Referenced collection `foo` in `include_fields` not found.", search_op.error());
}

#[test]
fn IncludeStrategies() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("product_price"));

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("*, $Customers(*, strategy:nest_array) as Customers")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"][0].count("customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"][0].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"][0].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"][0].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"][0].count("product_price"));

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("*, $Customers(*, strategy:merge) as Customers")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(11 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("Customers.customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("Customers.customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("Customers.id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("Customers.product_price"));

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("$Customers(bar, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(6 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("$Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("$Customers(product_price, customer_id, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(8 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("customer_id"));
    assert_eq!("customer_a", res_obj["hits"][0]["document"]["customer_id"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("*, $Customers(product_price, customer_id, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(8 as usize, res_obj["hits"][0]["document"].size());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("$Customers(product*, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("$Customers(product*, strategy:merge)")),
        (&*("exclude_fields"), &*("$Customers(product_id_sequence_id)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("Dan")),
        (&*("query_by"), &*("customer_name")),
        (&*("filter_by"), &*("$Products(rating:>3)")),
        (&*("include_fields"), &*("$Products(product_name, strategy:merge), product_price")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(140, res_obj["hits"][0]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("Joe")),
        (&*("query_by"), &*("customer_name")),
        (&*("filter_by"), &*("product_price:<100")),
        (&*("include_fields"), &*("$Products(product_name, strategy: merge), product_price")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
}

#[test]
fn Alias() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("soap")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(id:*)")),
        (&*("include_fields"), &*("id, $Customers(id , strategy:merge)")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(
        "Could not include the value of `id` key of the reference document of `Customers` collection. Expected `id` to be an array. Try adding an alias.",
        search_op.error()
    );

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("soap")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(id:*)")),
        (&*("include_fields"), &*("id, $Customers(id , strategy:nest) as id")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(
        "Could not include the reference document of `Customers` collection. Expected `id` to be an array. Try renaming the alias.",
        search_op.error()
    );

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("Joe")),
        (&*("query_by"), &*("customer_name")),
        (&*("filter_by"), &*("product_price:<100")),
        (&*("include_fields"), &*("$Products(product_name, strategy:merge) as prod, product_price")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("prod.product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["prod.product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("Joe")),
        (&*("query_by"), &*("customer_name")),
        (&*("filter_by"), &*("product_price:<100")),
        (&*("include_fields"), &*("$Products(product_name, strategy:nest) as prod, product_price")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("prod"));
    assert_eq!(1, res_obj["hits"][0]["document"]["prod"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["prod"]["product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("soap")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(id:*)")),
        (
            &*("include_fields"),
            &*("$Customers(customer_name, product_price , strategy:nest) as CustomerPrices, product_name"),
        ),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("CustomerPrices"));
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["CustomerPrices"].size());

    assert_eq!("Joe", res_obj["hits"][0]["document"]["CustomerPrices"][0]["customer_name"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["CustomerPrices"][0]["product_price"]);

    assert_eq!("Dan", res_obj["hits"][0]["document"]["CustomerPrices"][1]["customer_name"]);
    assert_eq!(140, res_obj["hits"][0]["document"]["CustomerPrices"][1]["product_price"]);
}

#[test]
fn JoinIncludeExcludeFieldsTest_IntegrationWithOtherFeatures() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("-shampoo")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(product_price:<100)")),
        (&*("include_fields"), &*("product_name")),
        (&*("exclude_fields"), &*("$Customers(*)")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(1 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*(r#""soap""#)),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(product_price:<100)")),
        (&*("include_fields"), &*("product_name")),
        (&*("exclude_fields"), &*("$Customers(*)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(1 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("product_name:soap && $Customers(product_price:>100)")),
        (&*("include_fields"), &*("product_name, $Customers(product_price, strategy:merge)")),
        (&*("exclude_fields"), &*("")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(140, res_obj["hits"][0]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("soap")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(product_price: >0)")),
        (&*("include_fields"), &*("product_name, $Customers(customer_name, product_price, strategy:merge)")),
        (&*("exclude_fields"), &*("")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("customer_name"));
    assert_eq!("Joe", res_obj["hits"][0]["document"]["customer_name"][0]);
    assert_eq!("Dan", res_obj["hits"][0]["document"]["customer_name"][1]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"][0]);
    assert_eq!(140, res_obj["hits"][0]["document"]["product_price"][1]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("natural products")),
        (&*("query_by"), &*("embedding")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("product_name, $Customers(product_price, strategy:merge)")),
        (&*("exclude_fields"), &*("")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);

    let mut model_config = parse(
        r#"{
        "model_name": "ts/e5-small"
    }"#,
    );
    let mut query_embedding =
        env.embedder_manager().get_text_embedder(model_config).get().embed_query("natural products");
    let mut vec_string = ("[").to_string();
    for i in query_embedding.embedding.iter() {
        vec_string.push_str(&((i).to_string()));
        vec_string.push_str(&(","));
    }
    vec_string.pop();
    vec_string.push(']');

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("vector_query"), &*(format!("{}{}{}", "embedding:(", vec_string, ", flat_search_cutoff: 0)"))),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("product_name, $Customers(product_price, strategy : merge)")),
        (&*("exclude_fields"), &*("")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("soap")),
        (&*("query_by"), &*("product_name, embedding")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("product_name, $Customers(product_price, strategy: merge)")),
        (&*("exclude_fields"), &*("")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
    assert_ne!(0, res_obj["hits"][0]["text_match"]);
    assert_ne!(0, res_obj["hits"][0]["vector_distance"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("natural products")),
        (&*("query_by"), &*("product_name, embedding")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("product_name, $Customers(product_price , strategy:merge)")),
        (&*("exclude_fields"), &*("")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!(0, res_obj["hits"][0]["text_match"]);
    assert_ne!(0, res_obj["hits"][0]["vector_distance"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("ap")),
        (&*("query_by"), &*("product_name")),
        (&*("infix"), &*("always")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("product_name, $Customers(product_price, strategy:merge)")),
        (&*("exclude_fields"), &*("")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
}

#[test]
fn MultipleJoins() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Users")),
        (&*("q"), &*("R")),
        (&*("query_by"), &*("user_name")),
        (&*("filter_by"), &*("$Participants(org_id:=org_a) && $Links(repo_id:=repo_b)")),
        (
            &*("include_fields"),
            &*("user_id, user_name, $Repos(repo_content, strategy:merge), $Organizations(name, strategy:merge) as org"),
        ),
        (&*("exclude_fields"), &*("$Participants(*), $Links(*), ")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][0]["document"].size());

    assert_eq!("user_b", res_obj["hits"][0]["document"]["user_id"]);
    assert_eq!("Ruby", res_obj["hits"][0]["document"]["user_name"]);
    assert_eq!("body2", res_obj["hits"][0]["document"]["repo_content"]);
    assert_eq!("type", res_obj["hits"][0]["document"]["org.name"]["first"]);
    assert_eq!("sense", res_obj["hits"][0]["document"]["org.name"]["last"]);

    assert_eq!("user_a", res_obj["hits"][1]["document"]["user_id"]);
    assert_eq!("Roshan", res_obj["hits"][1]["document"]["user_name"]);
    assert_eq!("body2", res_obj["hits"][1]["document"]["repo_content"]);
    assert_eq!("type", res_obj["hits"][0]["document"]["org.name"]["first"]);
    assert_eq!("sense", res_obj["hits"][0]["document"]["org.name"]["last"]);
}

#[test]
fn OptionalRefrenceField() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Customers_Optional_Reference")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_name, strategy: merge), customer_name")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("customer_name"));
    assert_eq!("Dan", res_obj["hits"][0]["document"]["customer_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);

    assert_eq!(1, res_obj["hits"][1]["document"].count("customer_name"));
    assert_eq!("Dan", res_obj["hits"][1]["document"]["customer_name"]);
    assert_eq!(0, res_obj["hits"][1]["document"].count("product_name"));

    assert_eq!(1, res_obj["hits"][2]["document"].count("customer_name"));
    assert_eq!("Joe", res_obj["hits"][2]["document"]["customer_name"]);
    assert_eq!(0, res_obj["hits"][2]["document"].count("product_name"));

    assert_eq!(1, res_obj["hits"][3]["document"].count("customer_name"));
    assert_eq!("Joe", res_obj["hits"][3]["document"]["customer_name"]);
    assert_eq!(1, res_obj["hits"][3]["document"].count("product_name"));
    assert_eq!("shampoo", res_obj["hits"][3]["document"]["product_name"]);

    req_params = params(&[
        (&*("collection"), &*("Customers_Object_Optional_Reference")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_name, strategy: merge), customer_name")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("customer_name"));
    assert_eq!("Dan", res_obj["hits"][0]["document"]["customer_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product"));
    assert_eq!(1, res_obj["hits"][0]["document"]["product"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][0]["document"]["product"]["product_name"]);

    assert_eq!(1, res_obj["hits"][1]["document"].count("customer_name"));
    assert_eq!("Dan", res_obj["hits"][1]["document"]["customer_name"]);
    assert_eq!(0, res_obj["hits"][1]["document"].count("product"));

    assert_eq!(1, res_obj["hits"][2]["document"].count("customer_name"));
    assert_eq!("Joe", res_obj["hits"][2]["document"]["customer_name"]);
    assert_eq!(0, res_obj["hits"][2]["document"].count("product"));

    assert_eq!(1, res_obj["hits"][3]["document"].count("customer_name"));
    assert_eq!("Joe", res_obj["hits"][3]["document"]["customer_name"]);
    assert_eq!(1, res_obj["hits"][3]["document"].count("product"));
    assert_eq!(1, res_obj["hits"][3]["document"]["product"].count("product_name"));
    assert_eq!("shampoo", res_obj["hits"][3]["document"]["product"]["product_name"]);
}

#[test]
fn UnindexedField() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "foo", "type": "string", "index": false, "optional": true}
        ]
    }"#,
    );

    let mut customers = env.get_collection("Customers").unwrap();
    let mut alter_op = customers.alter(&mut schema_changes);

    let mut doc = parse(
        r#"{
                    "id": "1",
                    "foo": "bar"
                }"#,
    );
    let mut add_op = customers.add_with(doc.dump(), index_operation_t::UPDATE, "1", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("$Customers(*)")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(6 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("foo"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("product_price"));
}

#[test]
fn NestedReferencesOrCrash() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "products",
                "fields": [
                    {"name": "product_name", "type": "string", "facet": true},
                    {"name": "brand_id", "type": "int32", "facet": true},
                    {"name": "active", "type": "bool"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for i in 1..=10 {
        let mut document = json!({"id": format!("{}{}", "P", (i).to_string()), "product_name": format!("{}{}", "Product ", (i).to_string()), "brand_id": (i % 2) + 1, "active": (i % 2 == 0)});

        let mut add_op = collection_create_op.get().add(document.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "sku_sellers",
                "fields": [
                    {"name": "product_id", "type": "string", "reference": "products.id"},
                    {"name": "seller_id", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for i in 1..=10 {
        for seller_id in ["S1", "S2"].iter() {
            let mut document = json!({"id": format!("{}{}{}{}", "SS_", (i).to_string(), "_", seller_id), "product_id": format!("{}{}", "P", (i).to_string()), "seller_id": seller_id.clone()});

            let mut add_op = collection_create_op.get().add(document.dump());
            if !add_op.ok() {}
            assert!(add_op.ok(), "{}", add_op.error());
        }
    }

    schema_json = parse(
        r#"{
                "name": "offers_S1",
                "fields": [
                    {"name": "sku_seller_id", "type": "string", "reference": "sku_sellers.id"},
                    {"name": "price", "type": "float"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for i in 1..=10 {
        let mut document = json!({"id": format!("{}{}", "OF_S1_", (i).to_string()), "sku_seller_id": format!("{}{}{}", "SS_", (i).to_string(), "_S1"), "price": 10.5 * (i as f64)});

        let mut add_op = collection_create_op.get().add(document.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "offers_S2",
                "fields": [
                    {"name": "sku_seller_id", "type": "string", "reference": "sku_sellers.id"},
                    {"name": "price", "type": "float"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for i in 1..=10 {
        let mut document = json!({"id": format!("{}{}", "OF_S2_", (i).to_string()), "sku_seller_id": format!("{}{}{}", "SS_", (i).to_string(), "_S2"), "price": 12.0 * (i as f64)});

        let mut add_op = collection_create_op.get().add(document.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("products")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("active:true && ($sku_sellers(seller_id:=S1 && $offers_S1(id: *))||(brand_id:[1] && $sku_sellers(seller_id:=S2 && $offers_S2(id: *))))"),
        ),
        (
            &*("include_fields"),
            &*("*,$sku_sellers(seller_id,$offers_S1(price,clusters),$offers_S2(price,clusters), strategy: nest_array)"),
        ),
        (&*("page"), &*("1")),
        (&*("per_page"), &*("10")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);

    for (i, j) in (2..=10usize).rev().step_by(2).zip(0usize..) {
        assert_eq!(format!("{}{}", "P", (i).to_string()), res_obj["hits"][j]["document"]["id"]);
        assert!(res_obj["hits"][j]["document"]["active"].b());
        assert_eq!(2 as usize, res_obj["hits"][j]["document"]["sku_sellers"].size());
        assert_eq!("S1", res_obj["hits"][j]["document"]["sku_sellers"][0]["seller_id"]);
        assert_eq!(10.5 * (i as f64), res_obj["hits"][j]["document"]["sku_sellers"][0]["offers_S1"]["price"]);
        assert_eq!("S2", res_obj["hits"][j]["document"]["sku_sellers"][1]["seller_id"]);
        assert_eq!(12.0 * (i as f64), res_obj["hits"][j]["document"]["sku_sellers"][1]["offers_S2"]["price"]);
    }
}

#[test]
fn FilterByReferenceArrayField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "genres",
                "fields": [
                    { "name": "id", "type": "string" },
                    { "name": "name", "type": "string" }
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(r#"{"id":"0", "name":"Grunge"}"#),
        parse(r#"{"id":"1", "name":"Arena rock"}"#),
        parse(r#"{"id":"2", "name":"Blues"}"#),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "songs",
                "fields": [
                    { "name": "title", "type": "string" },
                    { "name": "genres", "type": "string[]", "reference": "genres.id"}
                ]
           }"#,
    );
    documents = vec![
        parse(r#"{"title":"Dil De Rani", "genres":[]}"#),
        parse(r#"{"title":"Corduroy", "genres":["0"]}"#),
        parse(r#"{"title":"Achilles Last Stand", "genres":["1","2"]}"#),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("songs")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$genres(name, strategy:merge) as genre")),
        (&*("exclude_fields"), &*("genres_sequence_id")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op_bool = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op_bool.ok(), "{}", search_op_bool.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());

    assert_eq!("Achilles Last Stand", res_obj["hits"][0]["document"]["title"].s());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["genre.name"].size());
    assert_eq!("Arena rock", res_obj["hits"][0]["document"]["genre.name"][0]);
    assert_eq!("Blues", res_obj["hits"][0]["document"]["genre.name"][1]);

    assert_eq!("Corduroy", res_obj["hits"][1]["document"]["title"].s());
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["genre.name"].size());
    assert_eq!("Grunge", res_obj["hits"][1]["document"]["genre.name"][0]);

    assert_eq!("Dil De Rani", res_obj["hits"][2]["document"]["title"].s());
    assert_eq!(0 as usize, res_obj["hits"][2]["document"]["genre.name"].size());

    req_params = params(&[
        (&*("collection"), &*("genres")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$songs(id: *)")),
        (&*("include_fields"), &*("$songs(title, strategy:merge) as song")),
    ]);
    search_op_bool = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op_bool.ok(), "{}", search_op_bool.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());

    assert_eq!("Blues", res_obj["hits"][0]["document"]["name"].s());
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["song.title"].size());
    assert_eq!("Achilles Last Stand", res_obj["hits"][0]["document"]["song.title"][0]);

    assert_eq!("Arena rock", res_obj["hits"][1]["document"]["name"].s());
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["song.title"].size());
    assert_eq!("Achilles Last Stand", res_obj["hits"][1]["document"]["song.title"][0]);

    assert_eq!("Grunge", res_obj["hits"][2]["document"]["name"].s());
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["song.title"].size());
    assert_eq!("Corduroy", res_obj["hits"][2]["document"]["song.title"][0]);
}

#[test]
fn FilterByObjectReferenceField() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "price", "type": "int32"},
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "price": 50,
                "name": "soap"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "price": 10,
                "name": "shampoo"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_c",
                "price": 120,
                "name": "milk"
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "coll1",
                "fields": [
                    {"name": "coll_id", "type": "string"},
                    {"name": "object.reference", "type": "string", "reference": "Products.product_id", "optional": true},
                    {"name": "object", "type": "object"}
                ],
                "enable_nested_fields": true
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "coll_id": "a",
                "object": {}
            }"#,
        ),
        parse(
            r#"{
                "coll_id": "b",
                "object": {
                    "reference": "product_c"
                }
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_id)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("b", res_obj["hits"][0]["document"]["coll_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["object"].size());
    assert_eq!("product_c", res_obj["hits"][0]["document"]["object"]["reference"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["object"].count("Products"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["object"]["Products"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["object"]["Products"].count("product_id"));
    assert_eq!("product_c", res_obj["hits"][0]["document"]["object"]["Products"]["product_id"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("a", res_obj["hits"][1]["document"]["coll_id"]);
    assert_eq!(0 as usize, res_obj["hits"][1]["document"]["object"].size());

    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_id)")),
        (&*("exclude_fields"), &*("object")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("object"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["object"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["object"].count("Products"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["object"]["Products"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["object"]["Products"].count("product_id"));
    assert_eq!("product_c", res_obj["hits"][0]["document"]["object"]["Products"]["product_id"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("object"));
    assert_eq!(0 as usize, res_obj["hits"][1]["document"]["object"].size());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$coll1(id: *)")),
        (&*("include_fields"), &*("$coll1(coll_id)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(5 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_c", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("coll1"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["coll1"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["coll1"].count("coll_id"));
    assert_eq!("b", res_obj["hits"][0]["document"]["coll1"]["coll_id"]);

    schema_json = parse(
        r#"{
                "name": "coll2",
                "fields": [
                    {"name": "coll_id", "type": "string"},
                    {"name": "object.reference_array", "type": "string[]", "reference": "Products.product_id", "optional": true},
                    {"name": "object", "type": "object"}
                ],
                "enable_nested_fields": true
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "coll_id": "a",
                "object": {}
            }"#,
        ),
        parse(
            r#"{
                "coll_id": "b",
                "object": {
                    "reference_array": ["product_a", "product_b"]
                }
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("coll2")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_id)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("b", res_obj["hits"][0]["document"]["coll_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["object"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["object"]["reference_array"][0]);
    assert_eq!("product_b", res_obj["hits"][0]["document"]["object"]["reference_array"][1]);
    assert_eq!(1, res_obj["hits"][0]["document"]["object"].count("Products"));
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["object"]["Products"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["object"]["Products"][0].count("product_id"));
    assert_eq!("product_a", res_obj["hits"][0]["document"]["object"]["Products"][0]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["object"]["Products"][1].count("product_id"));
    assert_eq!("product_b", res_obj["hits"][0]["document"]["object"]["Products"][1]["product_id"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("a", res_obj["hits"][1]["document"]["coll_id"]);
    assert_eq!(0 as usize, res_obj["hits"][1]["document"]["object"].size());

    req_params = params(&[
        (&*("collection"), &*("coll2")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_id)")),
        (&*("exclude_fields"), &*("object")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("object"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["object"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["object"].count("Products"));
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["object"]["Products"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["object"]["Products"][0].count("product_id"));
    assert_eq!("product_a", res_obj["hits"][0]["document"]["object"]["Products"][0]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["object"]["Products"][1].count("product_id"));
    assert_eq!("product_b", res_obj["hits"][0]["document"]["object"]["Products"][1]["product_id"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("object"));
    assert_eq!(0 as usize, res_obj["hits"][1]["document"]["object"].size());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$coll2(id: *)")),
        (&*("include_fields"), &*("$coll2(coll_id)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(5 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("coll2"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["coll2"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["coll2"][0].count("coll_id"));
    assert_eq!("b", res_obj["hits"][0]["document"]["coll2"][0]["coll_id"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("coll2"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["coll2"].size());
    assert_eq!(1, res_obj["hits"][1]["document"]["coll2"][0].count("coll_id"));
    assert_eq!("b", res_obj["hits"][1]["document"]["coll2"][0]["coll_id"]);

    schema_json = parse(
        r#"{
                "name": "coll3",
                "fields": [
                    {"name": "coll_id", "type": "string"},
                    {"name": "object.reference_array", "type": "string[]", "reference": "Products.id", "optional": true},
                    {"name": "object", "type": "object"}
                ],
                "enable_nested_fields": true
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "coll_id": "a",
                "object": {}
            }"#,
        ),
        parse(
            r#"{
                "coll_id": "b",
                "object": {
                    "reference_array": ["0", "1"]
                }
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("coll3")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_id)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("b", res_obj["hits"][0]["document"]["coll_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["object"].size());
    assert_eq!("0", res_obj["hits"][0]["document"]["object"]["reference_array"][0]);
    assert_eq!("1", res_obj["hits"][0]["document"]["object"]["reference_array"][1]);
    assert_eq!(1, res_obj["hits"][0]["document"]["object"].count("Products"));
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["object"]["Products"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["object"]["Products"][0].count("product_id"));
    assert_eq!("product_a", res_obj["hits"][0]["document"]["object"]["Products"][0]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["object"]["Products"][1].count("product_id"));
    assert_eq!("product_b", res_obj["hits"][0]["document"]["object"]["Products"][1]["product_id"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("a", res_obj["hits"][1]["document"]["coll_id"]);
    assert_eq!(0 as usize, res_obj["hits"][1]["document"]["object"].size());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$coll3(id: *)")),
        (&*("include_fields"), &*("$coll3(coll_id)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(5 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("coll3"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["coll3"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["coll3"][0].count("coll_id"));
    assert_eq!("b", res_obj["hits"][0]["document"]["coll3"][0]["coll_id"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("coll3"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["coll3"].size());
    assert_eq!(1, res_obj["hits"][1]["document"]["coll3"][0].count("coll_id"));
    assert_eq!("b", res_obj["hits"][1]["document"]["coll3"][0]["coll_id"]);

    schema_json = parse(
        r#"{
                "name": "Portions",
                "fields": [
                    {"name": "portion_id", "type": "string"},
                    {"name": "quantity", "type": "int32"},
                    {"name": "unit", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "portion_id": "portion_a",
                "quantity": 500,
                "unit": "g"
            }"#,
        ),
        parse(
            r#"{
                "portion_id": "portion_b",
                "quantity": 1,
                "unit": "lt"
            }"#,
        ),
        parse(
            r#"{
                "portion_id": "portion_c",
                "quantity": 500,
                "unit": "ml"
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Foods",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "portions", "type": "object[]"},
                    {"name": "portions.portion_id", "type": "string[]", "reference": "Portions.portion_id", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "name": "Bread",
                "portions": [
                    {
                        "portion_id": "portion_a",
                        "count": 10
                    }
                ]
            }"#,
        ),
        parse(
            r#"{
                "name": "Milk",
                "portions": [
                    {
                        "portion_id": "portion_b",
                        "count": 3
                    },
                    {
                        "count": 3
                    },
                    {
                        "portion_id": "portion_c",
                        "count": 1
                    }
                ]
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add_with(json.dump(), CREATE, "", DIRTY_VALUES::REJECT);
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Foods")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Portions(*, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("name"));

    assert_eq!("Milk", res_obj["hits"][0]["document"]["name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("portions"));
    assert_eq!(3 as usize, res_obj["hits"][0]["document"]["portions"].size());

    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["portions"][0].size());
    assert_eq!("portion_b", res_obj["hits"][0]["document"]["portions"][0]["portion_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["portions"][0]["quantity"]);
    assert_eq!("lt", res_obj["hits"][0]["document"]["portions"][0]["unit"]);
    assert_eq!(3, res_obj["hits"][0]["document"]["portions"][0]["count"]);

    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["portions"][1].size());
    assert_eq!(3, res_obj["hits"][0]["document"]["portions"][1]["count"]);

    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["portions"][2].size());
    assert_eq!("portion_c", res_obj["hits"][0]["document"]["portions"][2]["portion_id"]);
    assert_eq!(500, res_obj["hits"][0]["document"]["portions"][2]["quantity"]);
    assert_eq!("ml", res_obj["hits"][0]["document"]["portions"][2]["unit"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["portions"][2]["count"]);

    assert_eq!("Bread", res_obj["hits"][1]["document"]["name"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("portions"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["portions"].size());

    assert_eq!(5 as usize, res_obj["hits"][1]["document"]["portions"][0].size());
    assert_eq!("portion_a", res_obj["hits"][1]["document"]["portions"][0]["portion_id"]);
    assert_eq!(500, res_obj["hits"][1]["document"]["portions"][0]["quantity"]);
    assert_eq!("g", res_obj["hits"][1]["document"]["portions"][0]["unit"]);
    assert_eq!(10, res_obj["hits"][1]["document"]["portions"][0]["count"]);

    req_params = params(&[
        (&*("collection"), &*("Foods")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Portions(*, strategy:merge)")),
        (&*("exclude_fields"), &*("portions")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());

    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("portions"));
    assert_eq!(3 as usize, res_obj["hits"][0]["document"]["portions"].size());

    assert_eq!(4 as usize, res_obj["hits"][0]["document"]["portions"][0].size());
    assert_eq!("portion_b", res_obj["hits"][0]["document"]["portions"][0]["portion_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["portions"][0]["quantity"]);
    assert_eq!("lt", res_obj["hits"][0]["document"]["portions"][0]["unit"]);

    assert_eq!(0 as usize, res_obj["hits"][0]["document"]["portions"][1].size());

    assert_eq!(4 as usize, res_obj["hits"][0]["document"]["portions"][2].size());
    assert_eq!("portion_c", res_obj["hits"][0]["document"]["portions"][2]["portion_id"]);
    assert_eq!(500, res_obj["hits"][0]["document"]["portions"][2]["quantity"]);
    assert_eq!("ml", res_obj["hits"][0]["document"]["portions"][2]["unit"]);

    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("portions"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["portions"].size());

    assert_eq!(4 as usize, res_obj["hits"][1]["document"]["portions"][0].size());
    assert_eq!("portion_a", res_obj["hits"][1]["document"]["portions"][0]["portion_id"]);
    assert_eq!(500, res_obj["hits"][1]["document"]["portions"][0]["quantity"]);
    assert_eq!("g", res_obj["hits"][1]["document"]["portions"][0]["unit"]);

    drop(collection_create_op);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}
    assert!(load_op.ok(), "{}", load_op.error());

    req_params = params(&[
        (&*("collection"), &*("Foods")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Portions(*, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("name"));

    assert_eq!("Milk", res_obj["hits"][0]["document"]["name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("portions"));
    assert_eq!(3 as usize, res_obj["hits"][0]["document"]["portions"].size());

    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["portions"][0].size());
    assert_eq!("portion_b", res_obj["hits"][0]["document"]["portions"][0]["portion_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["portions"][0]["quantity"]);
    assert_eq!("lt", res_obj["hits"][0]["document"]["portions"][0]["unit"]);
    assert_eq!(3, res_obj["hits"][0]["document"]["portions"][0]["count"]);

    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["portions"][1].size());
    assert_eq!(3, res_obj["hits"][0]["document"]["portions"][1]["count"]);

    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["portions"][2].size());
    assert_eq!("portion_c", res_obj["hits"][0]["document"]["portions"][2]["portion_id"]);
    assert_eq!(500, res_obj["hits"][0]["document"]["portions"][2]["quantity"]);
    assert_eq!("ml", res_obj["hits"][0]["document"]["portions"][2]["unit"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["portions"][2]["count"]);

    assert_eq!("Bread", res_obj["hits"][1]["document"]["name"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("portions"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["portions"].size());

    assert_eq!(5 as usize, res_obj["hits"][1]["document"]["portions"][0].size());
    assert_eq!("portion_a", res_obj["hits"][1]["document"]["portions"][0]["portion_id"]);
    assert_eq!(500, res_obj["hits"][1]["document"]["portions"][0]["quantity"]);
    assert_eq!("g", res_obj["hits"][1]["document"]["portions"][0]["unit"]);
    assert_eq!(10, res_obj["hits"][1]["document"]["portions"][0]["count"]);

    let mut doc = parse(
        r#"{
                    "name": "Milk",
                    "portions": [
                        {
                            "portion_id": "portion_c",
                            "count": 1
                        }
                    ]
                }"#,
    );

    let mut add_op =
        env.get_collection("Foods").unwrap().add_with(doc.dump(), index_operation_t::UPDATE, "1", DIRTY_VALUES::REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    req_params = params(&[
        (&*("collection"), &*("Foods")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Portions(*, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("name"));

    assert_eq!("Milk", res_obj["hits"][0]["document"]["name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("portions"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["portions"].size());

    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["portions"][0].size());
    assert_eq!("portion_c", res_obj["hits"][0]["document"]["portions"][0]["portion_id"]);
    assert_eq!(500, res_obj["hits"][0]["document"]["portions"][0]["quantity"]);
    assert_eq!("ml", res_obj["hits"][0]["document"]["portions"][0]["unit"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["portions"][0]["count"]);

    assert_eq!("Bread", res_obj["hits"][1]["document"]["name"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("portions"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["portions"].size());

    assert_eq!(5 as usize, res_obj["hits"][1]["document"]["portions"][0].size());
    assert_eq!("portion_a", res_obj["hits"][1]["document"]["portions"][0]["portion_id"]);
    assert_eq!(500, res_obj["hits"][1]["document"]["portions"][0]["quantity"]);
    assert_eq!("g", res_obj["hits"][1]["document"]["portions"][0]["unit"]);
    assert_eq!(10, res_obj["hits"][1]["document"]["portions"][0]["count"]);
}

#[test]
fn FilterByObjectArrayJoinCorrelation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "profiles",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "tags", "type": "string[]"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut documents: Vec<Value> = vec![
        parse(r#"{"id": "profile_active", "name": "Active", "tags": ["ACTIVE"]}"#),
        parse(r#"{"id": "profile_inactive", "name": "Inactive", "tags": ["INACTIVE"]}"#),
        parse(r#"{"id": "profile_mixed", "name": "Mixed", "tags": ["INACTIVE", "ACTIVE"]}"#),
    ];
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "people",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "locations", "type": "object[]"},
                    {"name": "locations.isPrimary", "type": "bool[]", "optional": true},
                    {"name": "locations.profileId", "type": "string[]", "reference": "profiles.id", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    documents = vec![
        parse(
            r#"{
                "id": "1",
                "name": "ActiveOnly",
                "locations": [{"isPrimary": true, "profileId": "profile_active"}]
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "name": "InactiveOnly",
                "locations": [{"isPrimary": true, "profileId": "profile_inactive"}]
            }"#,
        ),
        parse(
            r#"{
                "id": "3",
                "name": "Both",
                "locations": [
                    {"isPrimary": true, "profileId": "profile_active"},
                    {"isPrimary": true, "profileId": "profile_inactive"}
                ]
            }"#,
        ),
        parse(
            r#"{
                "id": "4",
                "name": "MixedOnly",
                "locations": [{"isPrimary": true, "profileId": "profile_mixed"}]
            }"#,
        ),
        parse(
            r#"{
                "id": "5",
                "name": "NonPrimaryActive",
                "locations": [{"isPrimary": false, "profileId": "profile_active"}]
            }"#,
        ),
        parse(
            r#"{
                "id": "6",
                "name": "PrimaryNoProfile",
                "locations": [{"isPrimary": true}]
            }"#,
        ),
        parse(
            r#"{
                "id": "7",
                "name": "PrimaryInactiveSecondaryActive",
                "locations": [
                    {"isPrimary": true, "profileId": "profile_inactive"},
                    {"isPrimary": false, "profileId": "profile_active"}
                ]
            }"#,
        ),
    ];
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("people")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("locations.{isPrimary:true && $profiles(tags:ACTIVE)}")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = 0;

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);

    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    let mut expected: Vec<String> = strs(&["4", "3", "1"]);
    for i in 0..expected.size() {
        assert_eq!(expected[i], res_obj["hits"][i]["document"]["id"]);
    }
    let mut expected_names: Vec<String> = strs(&["MixedOnly", "Both", "ActiveOnly"]);
    for i in 0..expected_names.size() {
        assert_eq!(expected_names[i], res_obj["hits"][i]["document"]["name"]);
    }

    req_params.insert(("filter_by").to_string(), ("locations.{isPrimary:true && $profiles(tags:INACTIVE)}").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);

    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    expected = strs(&["7", "4", "3", "2"]);
    for i in 0..expected.size() {
        assert_eq!(expected[i], res_obj["hits"][i]["document"]["id"]);
    }
    expected_names = strs(&["PrimaryInactiveSecondaryActive", "MixedOnly", "Both", "InactiveOnly"]);
    for i in 0..expected_names.size() {
        assert_eq!(expected_names[i], res_obj["hits"][i]["document"]["name"]);
    }
}

#[test]
fn CascadeDeleteOption() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "coll_a",
                "fields": [
                    {"name": "ref_b", "type": "string", "cascade_delete": false}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!(
        "The `cascade_delete` property of the field `ref_b` is only applicable if `reference` is specified.",
        collection_create_op.error()
    );

    schema_json = parse(
        r#"{
                "name": "coll_a",
                "fields": [
                    {"name": "ref_b", "type": "string", "reference": "coll_b.id", "cascade_delete": false}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!(
        "The `cascade_delete: false` option of the field `ref_b` is only applicable if `async_reference` is true.",
        collection_create_op.error()
    );

    schema_json = parse(
        r#"{
                "name": "coll_a",
                "fields": [
                    {"name": "ref_b", "type": "string", "reference": "coll_b.id", "async_reference": true, "cascade_delete": false},
                    {"name": "ref_c", "type": "string[]", "reference": "coll_c.id", "async_reference": true, "cascade_delete": false}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll_a = collection_create_op.get();

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "ref_b": "b_1",
                "ref_c": ["c_0"]
            }"#,
        ),
        parse(
            r#"{
                "ref_b": "b_0",
                "ref_c": ["c_1", "c_2"]
            }"#,
        ),
    ];
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "coll_b",
                "fields": [
                    {"name": "id", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    documents = vec![
        parse(
            r#"{
                "id": "b_0"
            }"#,
        ),
        parse(
            r#"{
                "id": "b_1"
            }"#,
        ),
    ];
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "coll_c",
                "fields": [
                    {"name": "id", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    documents = vec![
        parse(
            r#"{
                "id": "c_0"
            }"#,
        ),
        parse(
            r#"{
                "id": "c_1"
            }"#,
        ),
        parse(
            r#"{
                "id": "c_2"
            }"#,
        ),
    ];
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut doc = coll_a.get("0").get();
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(2 as usize, doc[".ref"].size());
    assert_eq!("ref_c_sequence_id", doc[".ref"][0]);
    assert_eq!("ref_b_sequence_id", doc[".ref"][1]);
    assert_eq!(1, doc["ref_b_sequence_id"]);
    assert_eq!(1 as usize, doc["ref_c_sequence_id"].size());
    assert_eq!(0, doc["ref_c_sequence_id"][0]);

    doc = coll_a.get("1").get();
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(2 as usize, doc[".ref"].size());
    assert_eq!("ref_c_sequence_id", doc[".ref"][0]);
    assert_eq!("ref_b_sequence_id", doc[".ref"][1]);
    assert_eq!(0, doc["ref_b_sequence_id"]);
    assert_eq!(2 as usize, doc["ref_c_sequence_id"].size());
    assert_eq!(1, doc["ref_c_sequence_id"][0]);
    assert_eq!(2, doc["ref_c_sequence_id"][1]);

    let mut req_params = params(&[
        (&*("collection"), &*("coll_a")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("id: 1")),
        (&*("include_fields"), &*("$coll_b(*), $coll_c(*)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("b_0", res_obj["hits"][0]["document"]["ref_b"]);
    assert_eq!("b_0", res_obj["hits"][0]["document"]["coll_b"]["id"]);

    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["ref_c"].size());
    assert_eq!("c_1", res_obj["hits"][0]["document"]["ref_c"][0]);
    assert_eq!("c_2", res_obj["hits"][0]["document"]["ref_c"][1]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["coll_c"].size());
    assert_eq!("c_1", res_obj["hits"][0]["document"]["coll_c"][0]["id"]);
    assert_eq!("c_2", res_obj["hits"][0]["document"]["coll_c"][1]["id"]);

    assert!(!coll_a.get_schema()["ref_b"].cascade_delete);
    assert_eq!("ref_b", coll_a.get_summary_json()["fields"][0]["name"]);
    assert!(!coll_a.get_summary_json()["fields"][0]["cascade_delete"].b());
    env.get_collection("coll_b").unwrap().remove("b_1");
    doc = coll_a.get("0").get();
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(2 as usize, doc[".ref"].size());
    assert_eq!("ref_c_sequence_id", doc[".ref"][0]);
    assert_eq!("ref_b_sequence_id", doc[".ref"][1]);
    assert_eq!(Join::reference_helper_sentinel_value, doc["ref_b_sequence_id"]);
    assert_eq!(1 as usize, doc["ref_c_sequence_id"].size());
    assert_eq!(0, doc["ref_c_sequence_id"][0]);

    env.get_collection("coll_c").unwrap().remove("c_1");
    doc = coll_a.get("1").get();
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(2 as usize, doc[".ref"].size());
    assert_eq!("ref_c_sequence_id", doc[".ref"][0]);
    assert_eq!("ref_b_sequence_id", doc[".ref"][1]);
    assert_eq!(0, doc["ref_b_sequence_id"]);
    assert_eq!(2 as usize, doc["ref_c_sequence_id"].size());
    assert_eq!(Join::reference_helper_sentinel_value, doc["ref_c_sequence_id"][0]);
    assert_eq!(2, doc["ref_c_sequence_id"][1]);

    drop(collection_create_op);
    drop(coll_a);
    env.restart();

    let mut coll_a = env.get_collection("coll_a").unwrap();
    assert!(!coll_a.get_schema()["ref_b"].cascade_delete);
    assert_eq!("ref_b", coll_a.get_summary_json()["fields"][0]["name"]);
    assert!(!coll_a.get_summary_json()["fields"][0]["cascade_delete"].b());

    env.get_collection("coll_b").unwrap().remove("b_0");

    doc = coll_a.get("1").get();
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(2 as usize, doc[".ref"].size());
    assert_eq!("ref_c_sequence_id", doc[".ref"][0]);
    assert_eq!("ref_b_sequence_id", doc[".ref"][1]);
    assert_eq!(Join::reference_helper_sentinel_value, doc["ref_b_sequence_id"]);
    assert_eq!(2 as usize, doc["ref_c_sequence_id"].size());
    assert_eq!(Join::reference_helper_sentinel_value, doc["ref_c_sequence_id"][0]);
    assert_eq!(2, doc["ref_c_sequence_id"][1]);

    req_params = params(&[
        (&*("collection"), &*("coll_a")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("id: 1")),
        (&*("include_fields"), &*("$coll_b(*), $coll_c(*)")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("b_0", res_obj["hits"][0]["document"]["ref_b"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("coll_b")); // b_0 has been deleted

    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["ref_c"].size());
    assert_eq!("c_1", res_obj["hits"][0]["document"]["ref_c"][0]);
    assert_eq!("c_2", res_obj["hits"][0]["document"]["ref_c"][1]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["coll_c"].size()); // c_1 has been deleted
    assert_eq!("c_2", res_obj["hits"][0]["document"]["coll_c"][0]["id"]);

    let mut coll_c = env.get_collection("coll_c").unwrap();
    let mut op = coll_c.add(r#"{ "id": "c_1" }"#);
    assert!(op.ok(), "{}", op.error());

    doc = coll_a.get("1").get();
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(2 as usize, doc[".ref"].size());
    assert_eq!("ref_c_sequence_id", doc[".ref"][0]);
    assert_eq!("ref_b_sequence_id", doc[".ref"][1]);
    assert_eq!(Join::reference_helper_sentinel_value, doc["ref_b_sequence_id"]);
    assert_eq!(2 as usize, doc["ref_c_sequence_id"].size());
    assert_eq!(3, doc["ref_c_sequence_id"][0]); // c_1 has been re-indexed
    assert_eq!(2, doc["ref_c_sequence_id"][1]);

    req_params = params(&[
        (&*("collection"), &*("coll_a")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("id: 1")),
        (&*("include_fields"), &*("$coll_b(*), $coll_c(*)")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("b_0", res_obj["hits"][0]["document"]["ref_b"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("coll_b")); // b_0 has been deleted

    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["ref_c"].size());
    assert_eq!("c_1", res_obj["hits"][0]["document"]["ref_c"][0]);
    assert_eq!("c_2", res_obj["hits"][0]["document"]["ref_c"][1]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["coll_c"].size()); // c_1 has been re-indexed
    assert_eq!("c_2", res_obj["hits"][0]["document"]["coll_c"][0]["id"]);
    assert_eq!("c_1", res_obj["hits"][0]["document"]["coll_c"][1]["id"]);
}

#[test]
fn CascadeDeletion() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_idx", "type": "string"},
                    {"name": "product_name", "type": "string", "infix": true},
                    {"name": "product_description", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_idx": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair."
            }"#,
        ),
        parse(
            r#"{
                "product_idx": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients."
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Users",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "user_name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "user_id": "user_a",
                "user_name": "Joe"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_b",
                "user_name": "Dan"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "CustomerProductPrices",
                "fields": [
                    {"name": "product_price", "type": "float"},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_idx"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "user_id": "user_a",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_a",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_b",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_b",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$CustomerProductPrices(user_id:= user_a)")),
        (&*("include_fields"), &*("$CustomerProductPrices(product_price)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_idx"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_idx"]);

    req_params = params(&[(&*("collection"), &*("CustomerProductPrices")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);

    req_params = params(&[(&*("collection"), &*("Products")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_idx"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_idx"]);

    env.get_collection("Products").unwrap().remove("0");

    req_params = params(&[(&*("collection"), &*("Products")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_idx"]);

    req_params = params(&[(&*("collection"), &*("CustomerProductPrices")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);

    let mut collection = env.get_collection("CustomerProductPrices").unwrap();
    let mut docs_count = collection.stored_doc_count();
    assert_eq!(2, docs_count);

    env.get_collection("Users").unwrap().remove("1");

    req_params = params(&[(&*("collection"), &*("Users")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!("user_a", res_obj["hits"][0]["document"]["user_id"]);

    req_params = params(&[(&*("collection"), &*("CustomerProductPrices")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!("user_a", res_obj["hits"][0]["document"]["user_id"]);

    schema_json = parse(
        r#"{
                "name": "document",
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "1",
                "name": "doc_1"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "name": "doc_2"
            }"#,
        ),
        parse(
            r#"{
                "id": "3",
                "name": "doc_3"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "lead",
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "1",
                "name": "lead_1"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "name": "lead_2"
            }"#,
        ),
        parse(
            r#"{
                "id": "3",
                "name": "lead_3"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "lead_document",
                "fields": [
                    {"name": "leadId", "type": "string", "reference":"lead.id"},
                    {"name": "documentId", "type": "string", "reference":"document.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "1",
                "leadId": "1",
                "documentId": "1"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "leadId": "2",
                "documentId": "2"
            }"#,
        ),
        parse(
            r#"{
                "id": "3",
                "leadId": "3",
                "documentId": "2"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[(&*("collection"), &*("lead_document")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());

    assert_eq!("3", res_obj["hits"][0]["document"]["leadId"]);
    assert_eq!("2", res_obj["hits"][0]["document"]["documentId"]);

    assert_eq!("2", res_obj["hits"][1]["document"]["leadId"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["documentId"]);

    assert_eq!("1", res_obj["hits"][2]["document"]["leadId"]);
    assert_eq!("1", res_obj["hits"][2]["document"]["documentId"]);

    env.get_collection("document").unwrap().remove("1");

    req_params = params(&[(&*("collection"), &*("lead_document")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());

    assert_eq!("3", res_obj["hits"][0]["document"]["leadId"]);
    assert_eq!("2", res_obj["hits"][0]["document"]["documentId"]);

    assert_eq!("2", res_obj["hits"][1]["document"]["leadId"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["documentId"]);

    let mut doc = parse(
        r#"{
                "id": "1",
                "leadId": "1",
                "documentId": "3"
            }"#,
    );
    let mut add_doc_op = env.get_collection("lead_document").unwrap().add(doc.dump());
    assert!(add_doc_op.ok(), "{}", add_doc_op.error());

    req_params = params(&[(&*("collection"), &*("lead_document")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());

    assert_eq!("1", res_obj["hits"][0]["document"]["leadId"]);
    assert_eq!("3", res_obj["hits"][0]["document"]["documentId"]);

    assert_eq!("3", res_obj["hits"][1]["document"]["leadId"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["documentId"]);

    assert_eq!("2", res_obj["hits"][2]["document"]["leadId"]);
    assert_eq!("2", res_obj["hits"][2]["document"]["documentId"]);

    env.get_collection("lead").unwrap().remove("1");

    req_params = params(&[(&*("collection"), &*("lead_document")), (&*("q"), &*("*"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());

    assert_eq!("3", res_obj["hits"][0]["document"]["leadId"]);
    assert_eq!("2", res_obj["hits"][0]["document"]["documentId"]);

    assert_eq!("2", res_obj["hits"][1]["document"]["leadId"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["documentId"]);

    schema_json = parse(
        r#"{
                "name":  "split_members",
                "fields": [
                    { "name": "user_id", "type": "string" }
                ]
            }"#,
    );

    documents =
        vec![parse(r#"{"user_id": "user_a"}"#), parse(r#"{"user_id": "user_b"}"#), parse(r#"{"user_id": "user_c"}"#)];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name":  "splits",
                "fields": [
                    { "name": "name", "type": "string" },
                    { "name": "members", "type": "string[]", "reference": "split_members.user_id" }
                ]
            }"#,
    );

    documents = vec![
        parse(
            r#"{
                "name": "foo",
                "members": ["user_a", "user_b", "user_c"]
            }"#,
        ),
        parse(
            r#"{
                "name": "bar",
                "members": ["user_b"]
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("splits")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$split_members(*)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());

    assert_eq!("bar", res_obj["hits"][0]["document"]["name"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["split_members"].size());
    assert_eq!("user_b", res_obj["hits"][0]["document"]["split_members"][0]["user_id"]);

    assert_eq!("foo", res_obj["hits"][1]["document"]["name"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"]["split_members"].size());
    assert_eq!("user_a", res_obj["hits"][1]["document"]["split_members"][0]["user_id"]);
    assert_eq!("user_b", res_obj["hits"][1]["document"]["split_members"][1]["user_id"]);
    assert_eq!("user_c", res_obj["hits"][1]["document"]["split_members"][2]["user_id"]);

    env.get_collection("split_members").unwrap().remove("1");

    req_params = params(&[
        (&*("collection"), &*("splits")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$split_members(*)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());

    assert_eq!("foo", res_obj["hits"][0]["document"]["name"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["split_members"].size());
    assert_eq!("user_a", res_obj["hits"][0]["document"]["split_members"][0]["user_id"]);
    assert_eq!("user_c", res_obj["hits"][0]["document"]["split_members"][1]["user_id"]);

    env.drop_collection("Users");
    schema_json = parse(
        r#"{
                "name": "Users",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "user_name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "user_id": "user_a",
                "user_name": "Roshan"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_b",
                "user_name": "Ruby"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_c",
                "user_name": "Joe"
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_d",
                "user_name": "Aby"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Repos",
                "fields": [
                    {"name": "repo_id", "type": "string"},
                    {"name": "repo_content", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "repo_id": "repo_a",
                "repo_content": "body1"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "repo_content": "body2"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "repo_content": "body3"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Links",
                "fields": [
                    {"name": "repo_id", "type": "string", "reference": "Repos.repo_id", "optional": true},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "repo_id": "repo_a",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_a",
                "user_id": "user_c"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_a"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_b",
                "user_id": "user_d"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_a"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_b"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_c"
            }"#,
        ),
        parse(
            r#"{
                "repo_id": "repo_c",
                "user_id": "user_d"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut links_collection = env.get_collection("Links").unwrap();
    let mut links_doc = links_collection.get("0").get();
    assert_eq!(1, links_doc.count(".ref"));
    assert_eq!(2 as usize, links_doc[".ref"].size());
    assert_eq!("user_id_sequence_id", links_doc[".ref"][0]);
    assert_eq!("repo_id_sequence_id", links_doc[".ref"][1]);
    assert_eq!(1, links_doc.count("user_id_sequence_id"));
    assert_eq!(1, links_doc["user_id_sequence_id"]);
    assert_eq!(1, links_doc.count("repo_id_sequence_id"));
    assert_eq!(0, links_doc["repo_id_sequence_id"]);

    links_doc = links_collection.get("1").get();
    assert_eq!(1, links_doc.count(".ref"));
    assert_eq!(2 as usize, links_doc[".ref"].size());
    assert_eq!("user_id_sequence_id", links_doc[".ref"][0]);
    assert_eq!("repo_id_sequence_id", links_doc[".ref"][1]);
    assert_eq!(1, links_doc.count("user_id_sequence_id"));
    assert_eq!(2, links_doc["user_id_sequence_id"]);
    assert_eq!(1, links_doc.count("repo_id_sequence_id"));
    assert_eq!(0, links_doc["repo_id_sequence_id"]);

    env.get_collection("Repos").unwrap().remove("0");

    links_collection = env.get_collection("Links").unwrap();
    links_doc = links_collection.get("0").get();
    assert_eq!(1, links_doc.count(".ref"));
    assert_eq!(1 as usize, links_doc[".ref"].size());
    assert_eq!("user_id_sequence_id", links_doc[".ref"][0]);
    assert_eq!(1, links_doc.count("user_id_sequence_id"));
    assert_eq!(1, links_doc["user_id_sequence_id"]);
    assert_eq!(0, links_doc.count("repo_id_sequence_id"));

    links_doc = links_collection.get("1").get();
    assert_eq!(1, links_doc.count(".ref"));
    assert_eq!(1 as usize, links_doc[".ref"].size());
    assert_eq!("user_id_sequence_id", links_doc[".ref"][0]);
    assert_eq!(1, links_doc.count("user_id_sequence_id"));
    assert_eq!(2, links_doc["user_id_sequence_id"]);
    assert_eq!(0, links_doc.count("repo_id_sequence_id"));

    env.get_collection("Users").unwrap().remove("2");

    links_doc = links_collection.get("0").get();
    assert_eq!(1, links_doc.count(".ref"));
    assert_eq!(1 as usize, links_doc[".ref"].size());
    assert_eq!("user_id_sequence_id", links_doc[".ref"][0]);
    assert_eq!(1, links_doc.count("user_id_sequence_id"));
    assert_eq!(1, links_doc["user_id_sequence_id"]);

    let mut get_op = links_collection.get("1");
    assert!(!get_op.ok());
    assert_eq!("Could not find a document with id: 1", get_op.error());

    get_op = links_collection.get("7");
    assert!(!get_op.ok());
    assert_eq!("Could not find a document with id: 7", get_op.error());

    schema_json = parse(
        r#"{
                "name": "Links_2",
                "fields": [
                    {"name": "repo_id", "type": "string", "reference": "Repos.repo_id", "optional": true},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id", "optional": true}
                ]
            }"#,
    );

    documents = vec![parse(
        r#"{
                "repo_id": "repo_b",
                "user_id": "user_b"
            }"#,
    )];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut links_2_collection = env.get_collection("Links_2").unwrap();
    let mut links_2_doc = links_2_collection.get("0").get();
    assert_eq!(1, links_2_doc.count(".ref"));
    assert_eq!(2 as usize, links_2_doc[".ref"].size());
    assert_eq!("user_id_sequence_id", links_2_doc[".ref"][0]);
    assert_eq!("repo_id_sequence_id", links_2_doc[".ref"][1]);
    assert_eq!(1, links_2_doc.count("user_id_sequence_id"));
    assert_eq!(1, links_2_doc["user_id_sequence_id"]);
    assert_eq!(1, links_2_doc.count("repo_id_sequence_id"));
    assert_eq!(1, links_2_doc["repo_id_sequence_id"]);

    env.get_collection("Users").unwrap().remove("1");

    links_2_doc = links_2_collection.get("0").get();
    assert_eq!(1, links_2_doc.count(".ref"));
    assert_eq!(1 as usize, links_2_doc[".ref"].size());
    assert_eq!("repo_id_sequence_id", links_2_doc[".ref"][0]);
    assert_eq!(0, links_2_doc.count("user_id_sequence_id"));
    assert_eq!(1, links_2_doc.count("repo_id_sequence_id"));
    assert_eq!(1, links_2_doc["repo_id_sequence_id"]);

    env.get_collection("Repos").unwrap().remove("1");

    get_op = links_2_collection.get("0");
    assert!(!get_op.ok());
    assert_eq!("Could not find a document with id: 0", get_op.error());
}

#[test]
fn JoinSortTest_ErrorHandling() {
    let env = Env::new();
    setup_sort(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$foo(product_price:asc")),
    ]);

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Parameter `sort_by` is malformed.", search_op.error());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(product_price)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Reference `sort_by` is malformed.", search_op.error());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$foo(product_price:asc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Referenced collection `foo` in `sort_by` not found.", search_op.error());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(foo:asc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(
        "Referenced collection `Customers`: Could not find a field named `foo` in the schema for sorting.",
        search_op.error()
    );

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(id: *)")),
        (&*("sort_by"), &*("$Customers(_eval(product_available):asc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(
        "Referenced collection `Customers`: Error parsing eval expression in sort_by clause.",
        search_op.error()
    );

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(id: *)")),
        (&*("sort_by"), &*("$Customers(_eval([(): 3]):asc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Referenced collection `Customers`: The eval expression in sort_by is empty.", search_op.error());

    req_params = params(&[
        (&*("collection"), &*("product")),
        (&*("q"), &*("tablet")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("$stock(id: *)")),
        (&*("sort_by"), &*("_eval($stock(store_1:true || store_2:true)):desc")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Parameter `sort_by` is malformed.", search_op.error());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(id: *)")),
        (
            &*("sort_by"),
            &*("$Customers(_eval([(customer_name: Dan && product_price: > 100): 3, (customer_name): 2]):asc)"),
        ),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(
        "Referenced collection `Customers`: Error parsing eval expression in sort_by clause.",
        search_op.error()
    );
}

#[test]
fn SortByReferencedCollField() {
    let env = Env::new();
    setup_sort(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(product_price:asc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(product_id:asc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(product_location(48.87709, 2.33495, precision: 1km):asc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!(1, res_obj["hits"][0].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][0]["geo_distance_meters"].count("product_location"));
    assert_eq!(538, res_obj["hits"][0]["geo_distance_meters"]["product_location"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);
    assert_eq!(1356, res_obj["hits"][1]["geo_distance_meters"]["product_location"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(product_location(48.87709, 2.33495, precision: 1km):desc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!(1, res_obj["hits"][0].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][0]["geo_distance_meters"].count("product_location"));
    assert_eq!(1356, res_obj["hits"][0]["geo_distance_meters"]["product_location"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][1]["document"]["product_price"]);
    assert_eq!(538, res_obj["hits"][1]["geo_distance_meters"]["product_location"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(_eval(product_available:true):asc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(_eval(product_available:true):desc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id: customer_a)")),
        (&*("sort_by"), &*("_eval(id:!foo):desc, $Customers(_eval(product_location:(48.87709, 2.33495, 1km)):desc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("customer_name:= [Joe, Dan] && product_price:<100")),
        (&*("include_fields"), &*("$Products(product_name, strategy:merge), product_price")),
        (&*("sort_by"), &*("$Products(product_name:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);
    assert_eq!(75, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("customer_name:= [Joe, Dan] && product_price:<100")),
        (&*("include_fields"), &*("$Products(product_name, strategy:merge), product_price")),
        (&*("sort_by"), &*("$Products(product_name:asc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("shampoo", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(75, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("soap", res_obj["hits"][1]["document"]["product_name"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("$Products(product_name, strategy:merge), customer_name, id")),
        (&*("sort_by"), &*("$Products(product_name:asc), customer_name:desc")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("0", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("Joe", res_obj["hits"][0]["document"]["customer_name"]);
    assert_eq!("shampoo", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("2", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("Dan", res_obj["hits"][1]["document"]["customer_name"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);
    assert_eq!(3 as usize, res_obj["hits"][2]["document"].size());
    assert_eq!("1", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("Joe", res_obj["hits"][2]["document"]["customer_name"]);
    assert_eq!("soap", res_obj["hits"][2]["document"]["product_name"]);
    assert_eq!(3 as usize, res_obj["hits"][3]["document"].size());
    assert_eq!("3", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("Dan", res_obj["hits"][3]["document"]["customer_name"]);
    assert_eq!("soap", res_obj["hits"][3]["document"]["product_name"]);

    req_params = params(&[
        (&*("collection"), &*("Candidates")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Ads(id:*) || $Structures(id:*)")),
        (&*("sort_by"), &*("$Structures(name: asc)")),
        (&*("include_fields"), &*("$Ads($Structures(*))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("0", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("bar", res_obj["hits"][0]["document"]["Structures"]["name"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("Ads"));

    assert_eq!("2", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("foo", res_obj["hits"][1]["document"]["Structures"]["name"]);
    assert_eq!(0, res_obj["hits"][1]["document"].count("Ads"));

    assert_eq!("3", res_obj["hits"][2]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][2]["document"].count("Structures"));
    assert_eq!(1, res_obj["hits"][2]["document"].count("Ads"));
    assert_eq!(1, res_obj["hits"][2]["document"]["Ads"].count("Structures"));
    assert_eq!("foo", res_obj["hits"][2]["document"]["Ads"]["Structures"]["name"]);

    assert_eq!("1", res_obj["hits"][3]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][3]["document"].count("Structures"));
    assert_eq!(1, res_obj["hits"][3]["document"].count("Ads"));
    assert_eq!(1, res_obj["hits"][3]["document"]["Ads"].count("Structures"));
    assert_eq!("bar", res_obj["hits"][3]["document"]["Ads"]["Structures"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("product")),
        (&*("q"), &*("tablet")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("$stock(id: *)")),
        (&*("sort_by"), &*("$stock(_eval(store_1:true || store_2:true):desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(6 as usize, res_obj["hits"].size());
    assert_eq!("4", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("2", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("6", res_obj["hits"][4]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][5]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("product")),
        (&*("q"), &*("tablet")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("$stock(id: *)")),
        (
            &*("sort_by"),
            &*("$stock(_eval([(store_1:true && store_2:true):3, (store_1:true || store_2:true):2 ]):desc)"),
        ),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(6 as usize, res_obj["hits"].size());
    assert_eq!("4", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("2", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("6", res_obj["hits"][4]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][5]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("product")),
        (&*("q"), &*("tablet")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("$stock(id: *)")),
        (
            &*("sort_by"),
            &*("_text_match:desc, $stock(_eval([(store_1:true && store_2:true):3, (store_1:true || store_2:true):2 ]):desc)"),
        ),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(6 as usize, res_obj["hits"].size());
    assert_eq!("4", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("2", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("6", res_obj["hits"][4]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][5]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("stock")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("entity_id: [P0, P2, P3, P6]")),
        (&*("sort_by"), &*("$product(location(13.12631, 80.20252):asc, name: desc) ")),
        (&*("include_fields"), &*("$product(name)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["product"].size());
    assert_eq!("Tablet from apple", res_obj["hits"][0]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][0].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][0]["geo_distance_meters"].size());
    assert_eq!(15310, res_obj["hits"][0]["geo_distance_meters"]["location"]);

    assert_eq!("5", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["product"].size());
    assert_eq!("Tablet from oppo", res_obj["hits"][1]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][1].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][1]["geo_distance_meters"].size());
    assert_eq!(15492, res_obj["hits"][1]["geo_distance_meters"]["location"]);

    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][2]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["product"].size());
    assert_eq!("Generic brand Tablet", res_obj["hits"][2]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][2].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][2]["geo_distance_meters"].size());
    assert_eq!(15492, res_obj["hits"][2]["geo_distance_meters"]["location"]);

    assert_eq!("4", res_obj["hits"][3]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][3]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][3]["document"]["product"].size());
    assert_eq!("Tablet from xiaomi", res_obj["hits"][3]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][3].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][3]["geo_distance_meters"].size());
    assert_eq!(32605, res_obj["hits"][3]["geo_distance_meters"]["location"]);

    req_params = params(&[
        (&*("collection"), &*("stock")),
        (&*("q"), &*("*")),
        (&*("sort_by"), &*("$product(location(13.12631, 80.20252, precision: 15km):asc, name: desc) ")),
        (&*("include_fields"), &*("$product(name)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(7, res_obj["found"].i());
    assert_eq!(7 as usize, res_obj["hits"].size());

    assert_eq!("5", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["product"].size());
    assert_eq!("Tablet from oppo", res_obj["hits"][0]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][0].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][0]["geo_distance_meters"].size());
    assert_eq!(15492, res_obj["hits"][0]["geo_distance_meters"]["location"]);

    assert_eq!("2", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["product"].size());
    assert_eq!("Tablet from apple", res_obj["hits"][1]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][1].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][1]["geo_distance_meters"].size());
    assert_eq!(15310, res_obj["hits"][1]["geo_distance_meters"]["location"]);

    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][2]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["product"].size());
    assert_eq!("Generic brand Tablet", res_obj["hits"][2]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][2].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][2]["geo_distance_meters"].size());
    assert_eq!(15492, res_obj["hits"][2]["geo_distance_meters"]["location"]);

    assert_eq!("4", res_obj["hits"][3]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][3]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][3]["document"]["product"].size());
    assert_eq!("Tablet from xiaomi", res_obj["hits"][3]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][3].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][3]["geo_distance_meters"].size());
    assert_eq!(32605, res_obj["hits"][3]["geo_distance_meters"]["location"]);

    assert_eq!("4", res_obj["hits"][3]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][3]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][3]["document"]["product"].size());
    assert_eq!("Tablet from xiaomi", res_obj["hits"][3]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][3].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][3]["geo_distance_meters"].size());
    assert_eq!(32605, res_obj["hits"][3]["geo_distance_meters"]["location"]);

    assert_eq!("3", res_obj["hits"][4]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][4]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][4]["document"]["product"].size());
    assert_eq!("Tablet from vivo", res_obj["hits"][4]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][4].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][4]["geo_distance_meters"].size());
    assert_eq!(2147483647, res_obj["hits"][4]["geo_distance_meters"]["location"]);

    assert_eq!("1", res_obj["hits"][5]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][5]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][5]["document"]["product"].size());
    assert_eq!("Tablet from samsung", res_obj["hits"][5]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][5].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][5]["geo_distance_meters"].size());
    assert_eq!(2147483647, res_obj["hits"][5]["geo_distance_meters"]["location"]);

    assert_eq!("6", res_obj["hits"][6]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][6]["document"].count("product"));
    assert_eq!(1 as usize, res_obj["hits"][6]["document"]["product"].size());
    assert_eq!("Phone from samsung", res_obj["hits"][6]["document"]["product"]["name"]);
    assert_eq!(1, res_obj["hits"][6].count("geo_distance_meters"));
    assert_eq!(1 as usize, res_obj["hits"][6]["geo_distance_meters"].size());
    assert_eq!(2147483647, res_obj["hits"][6]["geo_distance_meters"]["location"]);
}

#[test]
fn JoinSortTest_IntegrationWithOtherFeatures() {
    let env = Env::new();
    setup_sort(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*(r#""our""#)),
        (&*("query_by"), &*("product_description")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("natural products")),
        (&*("query_by"), &*("embedding")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);
    let mut product_a_score = res_obj["hits"][0]["vector_distance"].clone();
    let mut product_b_score = res_obj["hits"][1]["vector_distance"].clone();
    assert!(product_b_score.f() < product_a_score.f());

    let mut model_config = parse(
        r#"{
        "model_name": "ts/e5-small"
    }"#,
    );
    let mut query_embedding =
        env.embedder_manager().get_text_embedder(model_config).get().embed_query("natural products");
    let mut vec_string = ("[").to_string();
    for i in query_embedding.embedding.iter() {
        vec_string.push_str(&((i).to_string()));
        vec_string.push_str(&(","));
    }
    vec_string.pop();
    vec_string.push(']');

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("vector_query"), &*(format!("{}{}{}", "embedding:(", vec_string, ", flat_search_cutoff: 0)"))),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);
    product_a_score = res_obj["hits"][0]["vector_distance"].clone();
    product_b_score = res_obj["hits"][1]["vector_distance"].clone();
    assert!(product_b_score.f() < product_a_score.f());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("soap")),
        (&*("query_by"), &*("product_name, embedding")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);
    product_a_score = res_obj["hits"][0]["text_match"].clone();
    product_b_score = res_obj["hits"][1]["text_match"].clone();
    assert!(product_b_score.f() > product_a_score.f());
    product_a_score = res_obj["hits"][0]["vector_distance"].clone();
    product_b_score = res_obj["hits"][1]["vector_distance"].clone();
    assert!(product_b_score.f() < product_a_score.f());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("natural products")),
        (&*("query_by"), &*("product_name, embedding")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);
    product_a_score = res_obj["hits"][0]["vector_distance"].clone();
    product_b_score = res_obj["hits"][1]["vector_distance"].clone();
    assert!(product_b_score.f() < product_a_score.f());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("p")),
        (&*("query_by"), &*("product_name")),
        (&*("infix"), &*("always")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price, strategy:merge)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(143, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(73.5, res_obj["hits"][1]["document"]["product_price"]);
}

#[test]
fn SortByNestedReferencedCollField() {
    let env = Env::new();
    setup_sort(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Users")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Links(repo_id:=[repo_a, repo_d])")),
        (&*("include_fields"), &*("user_id, user_name, $Repos(repo_content, repo_stars, strategy:merge), ")),
        (&*("exclude_fields"), &*("$Links(*), ")),
        (&*("sort_by"), &*("$Repos(repo_stars: asc)")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("user_d", res_obj["hits"][0]["document"]["user_id"]);
    assert_eq!("Aby", res_obj["hits"][0]["document"]["user_name"]);
    assert_eq!("body4", res_obj["hits"][0]["document"]["repo_content"]);
    assert_eq!(95, res_obj["hits"][0]["document"]["repo_stars"]);

    assert_eq!("user_c", res_obj["hits"][1]["document"]["user_id"]);
    assert_eq!("Joe", res_obj["hits"][1]["document"]["user_name"]);
    assert_eq!("body1", res_obj["hits"][1]["document"]["repo_content"]);
    assert_eq!(431, res_obj["hits"][1]["document"]["repo_stars"]);

    assert_eq!("user_b", res_obj["hits"][2]["document"]["user_id"]);
    assert_eq!("Ruby", res_obj["hits"][2]["document"]["user_name"]);
    assert_eq!("body1", res_obj["hits"][2]["document"]["repo_content"]);
    assert_eq!(431, res_obj["hits"][2]["document"]["repo_stars"]);

    req_params = params(&[
        (&*("collection"), &*("Users")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Links(repo_id:=[repo_a, repo_d])")),
        (&*("include_fields"), &*("user_id, user_name, $Repos(repo_content, repo_stars, strategy:merge), ")),
        (&*("exclude_fields"), &*("$Links(*), ")),
        (&*("sort_by"), &*("$Repos(repo_stars: desc), user_name:desc")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("user_b", res_obj["hits"][0]["document"]["user_id"]);
    assert_eq!("Ruby", res_obj["hits"][0]["document"]["user_name"]);
    assert_eq!("body1", res_obj["hits"][0]["document"]["repo_content"]);
    assert_eq!(431, res_obj["hits"][0]["document"]["repo_stars"]);

    assert_eq!("user_c", res_obj["hits"][1]["document"]["user_id"]);
    assert_eq!("Joe", res_obj["hits"][1]["document"]["user_name"]);
    assert_eq!("body1", res_obj["hits"][1]["document"]["repo_content"]);
    assert_eq!(431, res_obj["hits"][1]["document"]["repo_stars"]);

    assert_eq!("user_d", res_obj["hits"][2]["document"]["user_id"]);
    assert_eq!("Aby", res_obj["hits"][2]["document"]["user_name"]);
    assert_eq!("body4", res_obj["hits"][2]["document"]["repo_content"]);
    assert_eq!(95, res_obj["hits"][2]["document"]["repo_stars"]);

    req_params = params(&[
        (&*("collection"), &*("Users")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Links(repo_id:=[repo_a, repo_d])")),
        (&*("include_fields"), &*("user_id, user_name, $Repos(repo_content, repo_stars, strategy:merge), ")),
        (&*("exclude_fields"), &*("$Links(*), ")),
        (&*("sort_by"), &*("$Repos(repo_location(13.12631, 80.20252): asc), user_name:desc")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("user_b", res_obj["hits"][0]["document"]["user_id"]);
    assert_eq!("Ruby", res_obj["hits"][0]["document"]["user_name"]);
    assert_eq!("body1", res_obj["hits"][0]["document"]["repo_content"]);
    assert_eq!(1, res_obj["hits"][0].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][0]["geo_distance_meters"].count("repo_location"));
    assert_eq!(15310, res_obj["hits"][0]["geo_distance_meters"]["repo_location"]);

    assert_eq!(4 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("user_c", res_obj["hits"][1]["document"]["user_id"]);
    assert_eq!("Joe", res_obj["hits"][1]["document"]["user_name"]);
    assert_eq!("body1", res_obj["hits"][1]["document"]["repo_content"]);
    assert_eq!(1, res_obj["hits"][1].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][1]["geo_distance_meters"].count("repo_location"));
    assert_eq!(15310, res_obj["hits"][1]["geo_distance_meters"]["repo_location"]);

    assert_eq!(4 as usize, res_obj["hits"][2]["document"].size());
    assert_eq!("user_d", res_obj["hits"][2]["document"]["user_id"]);
    assert_eq!("Aby", res_obj["hits"][2]["document"]["user_name"]);
    assert_eq!("body4", res_obj["hits"][2]["document"]["repo_content"]);
    assert_eq!(1, res_obj["hits"][2].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][2]["geo_distance_meters"].count("repo_location"));
    assert_eq!(32605, res_obj["hits"][2]["geo_distance_meters"]["repo_location"]);

    {
        let mut users_coll = env.get_collection("Users").unwrap();
        let mut doc_json = parse(
            r#"{
                                        "user_id": "user_e",
                                        "user_name": "Andy"
                                    }"#,
        );
        let mut add_doc_op = users_coll.add(doc_json.dump());
        assert!(add_doc_op.ok(), "{}", add_doc_op.error());

        let mut links_coll = env.get_collection("Links").unwrap();
        let mut documents = vec![
            parse(
                r#"{
                    "repo_id": "repo_c",
                    "user_id": "user_e"
                }"#,
            ),
            parse(
                r#"{
                    "repo_id": "repo_d",
                    "user_id": "user_e"
                }"#,
            ),
        ];
        for doc in documents.iter() {
            add_doc_op = links_coll.add(doc.dump());
            assert!(add_doc_op.ok(), "{}", add_doc_op.error());
        }
    }

    req_params = params(&[
        (&*("collection"), &*("Users")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("user_id: != [user_b, user_d] && $Links(repo_id:!=[repo_c])")),
        (&*("include_fields"), &*("user_id, user_name, $Repos(repo_content, repo_stars, strategy:merge), ")),
        (&*("exclude_fields"), &*("$Links(*), ")),
        (&*("sort_by"), &*("$Repos(repo_location(13.12631, 80.20252): asc), user_name:desc")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("user_c", res_obj["hits"][0]["document"]["user_id"]);
    assert_eq!("Joe", res_obj["hits"][0]["document"]["user_name"]);
    assert_eq!("body1", res_obj["hits"][0]["document"]["repo_content"]);
    assert_eq!(1, res_obj["hits"][0].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][0]["geo_distance_meters"].count("repo_location"));
    assert_eq!(15310, res_obj["hits"][0]["geo_distance_meters"]["repo_location"]);

    assert_eq!(4 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("user_a", res_obj["hits"][1]["document"]["user_id"]);
    assert_eq!("Roshan", res_obj["hits"][1]["document"]["user_name"]);
    assert_eq!("body2", res_obj["hits"][1]["document"]["repo_content"]);
    assert_eq!(1, res_obj["hits"][1].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][1]["geo_distance_meters"].count("repo_location"));
    assert_eq!(15492, res_obj["hits"][1]["geo_distance_meters"]["repo_location"]);

    assert_eq!(4 as usize, res_obj["hits"][2]["document"].size());
    assert_eq!("user_e", res_obj["hits"][2]["document"]["user_id"]);
    assert_eq!("Andy", res_obj["hits"][2]["document"]["user_name"]);
    assert_eq!("body4", res_obj["hits"][2]["document"]["repo_content"]);
    assert_eq!(1, res_obj["hits"][2].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][2]["geo_distance_meters"].count("repo_location"));
    assert_eq!(32605, res_obj["hits"][2]["geo_distance_meters"]["repo_location"]);

    req_params = params(&[
        (&*("collection"), &*("Candidates")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Ads(id:*) || $Structures(id:*)")),
        (&*("sort_by"), &*("$Ads($Structures(name: asc))")),
        (&*("include_fields"), &*("$Ads($Structures(*))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("Structures"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("Ads"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Ads"].count("Structures"));
    assert_eq!("bar", res_obj["hits"][0]["document"]["Ads"]["Structures"]["name"]);

    assert_eq!("3", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][1]["document"].count("Structures"));
    assert_eq!(1, res_obj["hits"][1]["document"].count("Ads"));
    assert_eq!(1, res_obj["hits"][1]["document"]["Ads"].count("Structures"));
    assert_eq!("foo", res_obj["hits"][1]["document"]["Ads"]["Structures"]["name"]);

    assert_eq!("2", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("foo", res_obj["hits"][2]["document"]["Structures"]["name"]);
    assert_eq!(0, res_obj["hits"][2]["document"].count("Ads"));

    assert_eq!("0", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("bar", res_obj["hits"][3]["document"]["Structures"]["name"]);
    assert_eq!(0, res_obj["hits"][3]["document"].count("Ads"));

    {
        let mut documents: Vec<Value> = vec![
            parse(
                r#"{
                "product_id": "product_c",
                "product_name": "comb",
                "product_description": "Experience the natural elegance and gentle care of our handcrafted wooden combs – because your hair deserves the best."
            }"#,
            ),
            parse(
                r#"{
                "product_id": "product_d",
                "product_name": "hair oil",
                "product_description": "Revitalize your hair with our nourishing hair oil – nature's secret to lustrous, healthy locks."
            }"#,
            ),
        ];
        let products_coll = env.get_collection("Products").unwrap();
        for json in documents.iter() {
            let mut add_op = products_coll.add(json.dump());
            if !add_op.ok() {}
            assert!(add_op.ok(), "{}", add_op.error());
        }

        let mut schema_json = parse(
            r#"{
                 "name": "Orders",
                 "fields": [
                   {"name": "product", "type": "string", "reference": "Products.product_id" },
                   {"name": "amount", "type": "int32" }
                 ]
               }"#,
        );
        documents = vec![
            parse(
                r#"{
                "product": "product_a",
                "amount": 1000
            }"#,
            ),
            parse(
                r#"{
                "product": "product_b",
                "amount": 100
            }"#,
            ),
            parse(
                r#"{
                "product": "product_d",
                "amount": -100
            }"#,
            ),
        ];
        let mut collection_create_op = env.create_collection_json(schema_json.clone());
        assert!(collection_create_op.ok(), "{}", collection_create_op.error());

        let mut c = collection_create_op.get();
        for json in documents.iter() {
            let mut add_op = collection_create_op.get().add(json.dump());
            if !add_op.ok() {}
            assert!(add_op.ok(), "{}", add_op.error());
        }
    }

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("id:* || $Orders(amount:>0)")),
        (&*("sort_by"), &*("$Orders(amount:desc)")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());

    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("Orders"));
    assert_eq!(1000, res_obj["hits"][0]["document"]["Orders"]["amount"]);

    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("Orders"));
    assert_eq!(100, res_obj["hits"][1]["document"]["Orders"]["amount"]);

    assert_eq!("product_d", res_obj["hits"][2]["document"]["product_id"]);
    assert_eq!(0, res_obj["hits"][2]["document"].count("Orders"));
    assert_eq!("product_c", res_obj["hits"][3]["document"]["product_id"]);
    assert_eq!(0, res_obj["hits"][3]["document"].count("Orders"));

    req_params = params(&[
        (&*("collection"), &*("Orders")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Products($Customers(customer_id: customer_b))")),
        (&*("sort_by"), &*("$Products($Customers(product_location(48.87709, 2.33495, precision: 1km):asc))")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("Products"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Products"].count("Customers"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Products"]["Customers"].count("product_price"));
    assert_eq!(75, res_obj["hits"][0]["document"]["Products"]["Customers"]["product_price"]);
    assert_eq!(1, res_obj["hits"][0].count("geo_distance_meters"));
    assert_eq!(1, res_obj["hits"][0]["geo_distance_meters"].count("product_location"));
    assert_eq!(538, res_obj["hits"][0]["geo_distance_meters"]["product_location"]);

    assert_eq!("product_b", res_obj["hits"][1]["document"]["product"]);
    assert_eq!(140, res_obj["hits"][1]["document"]["Products"]["Customers"]["product_price"]);
    assert_eq!(1356, res_obj["hits"][1]["geo_distance_meters"]["product_location"]);

    req_params = params(&[
        (&*("collection"), &*("prices")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$skus($collections(collection_id:=abc-abc))")),
        (&*("sort_by"), &*("$skus($collections(sort_in_collection:asc))")),
        (&*("include_fields"), &*("$skus($collections(*, strategy:merge), strategy:merge)")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());

    assert_eq!(1, res_obj["hits"][0]["document"]["sort_in_collection"]);
    assert_eq!("x_y_1_1", res_obj["hits"][0]["document"]["reference"]);
    assert_eq!(1.2, res_obj["hits"][0]["document"]["price"]);
    assert_eq!("p2", res_obj["hits"][0]["document"]["payment"]);

    assert_eq!(1, res_obj["hits"][1]["document"]["sort_in_collection"]);
    assert_eq!("x_y_1_1", res_obj["hits"][1]["document"]["reference"]);
    assert_eq!(1.1, res_obj["hits"][1]["document"]["price"]);
    assert_eq!("p1", res_obj["hits"][1]["document"]["payment"]);

    assert_eq!(1, res_obj["hits"][2]["document"]["sort_in_collection"]);
    assert_eq!("x_y_1_1", res_obj["hits"][2]["document"]["reference"]);
    assert_eq!(1, res_obj["hits"][2]["document"]["price"]);
    assert_eq!("null", res_obj["hits"][2]["document"]["payment"]);

    assert_eq!(2, res_obj["hits"][3]["document"]["sort_in_collection"]);
    assert_eq!("x_y_1_2", res_obj["hits"][3]["document"]["reference"]);
    assert_eq!(2, res_obj["hits"][3]["document"]["price"]);
    assert_eq!("null", res_obj["hits"][3]["document"]["payment"]);

    assert_eq!(3, res_obj["hits"][4]["document"]["sort_in_collection"]);
    assert_eq!("x_y_1_3", res_obj["hits"][4]["document"]["reference"]);
    assert_eq!(3, res_obj["hits"][4]["document"]["price"]);
    assert_eq!("null", res_obj["hits"][4]["document"]["payment"]);

    req_params = params(&[
        (&*("collection"), &*("Users")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Links(id: *)")),
        (&*("include_fields"), &*("user_id, user_name, $Repos(repo_content, repo_stars, strategy:merge), ")),
        (&*("exclude_fields"), &*("$Links(*), ")),
        (&*("sort_by"), &*("$Repos(repo_stars: asc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("user_e", res_obj["hits"][0]["document"]["user_id"]);
    assert_eq!("Andy", res_obj["hits"][0]["document"]["user_name"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["repo_content"].size());
    assert_eq!("body3", res_obj["hits"][0]["document"]["repo_content"][0]);
    assert_eq!("body4", res_obj["hits"][0]["document"]["repo_content"][1]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["repo_stars"].size());
    assert_eq!(945, res_obj["hits"][0]["document"]["repo_stars"][0]);
    assert_eq!(95, res_obj["hits"][0]["document"]["repo_stars"][1]);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("user_d", res_obj["hits"][1]["document"]["user_id"]);
    assert_eq!("Aby", res_obj["hits"][1]["document"]["user_name"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"]["repo_content"].size());
    assert_eq!("body2", res_obj["hits"][1]["document"]["repo_content"][0]);
    assert_eq!("body3", res_obj["hits"][1]["document"]["repo_content"][1]);
    assert_eq!("body4", res_obj["hits"][1]["document"]["repo_content"][2]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"]["repo_stars"].size());
    assert_eq!(4562, res_obj["hits"][1]["document"]["repo_stars"][0]);
    assert_eq!(945, res_obj["hits"][1]["document"]["repo_stars"][1]);
    assert_eq!(95, res_obj["hits"][1]["document"]["repo_stars"][2]);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][2]["document"].size());
    assert_eq!("user_c", res_obj["hits"][2]["document"]["user_id"]);
    assert_eq!("Joe", res_obj["hits"][2]["document"]["user_name"]);
    assert_eq!(2 as usize, res_obj["hits"][2]["document"]["repo_content"].size());
    assert_eq!("body1", res_obj["hits"][2]["document"]["repo_content"][0]);
    assert_eq!("body3", res_obj["hits"][2]["document"]["repo_content"][1]);
    assert_eq!(2 as usize, res_obj["hits"][2]["document"]["repo_stars"].size());
    assert_eq!(431, res_obj["hits"][2]["document"]["repo_stars"][0]);
    assert_eq!(945, res_obj["hits"][2]["document"]["repo_stars"][1]);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][3]["document"].size());
    assert_eq!("user_b", res_obj["hits"][3]["document"]["user_id"]);
    assert_eq!("Ruby", res_obj["hits"][3]["document"]["user_name"]);
    assert_eq!(3 as usize, res_obj["hits"][3]["document"]["repo_content"].size());
    assert_eq!("body1", res_obj["hits"][3]["document"]["repo_content"][0]);
    assert_eq!("body2", res_obj["hits"][3]["document"]["repo_content"][1]);
    assert_eq!("body3", res_obj["hits"][3]["document"]["repo_content"][2]);
    assert_eq!(3 as usize, res_obj["hits"][3]["document"]["repo_stars"].size());
    assert_eq!(431, res_obj["hits"][3]["document"]["repo_stars"][0]);
    assert_eq!(4562, res_obj["hits"][3]["document"]["repo_stars"][1]);
    assert_eq!(945, res_obj["hits"][3]["document"]["repo_stars"][2]);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][4]["document"].size());
    assert_eq!("user_a", res_obj["hits"][4]["document"]["user_id"]);
    assert_eq!("Roshan", res_obj["hits"][4]["document"]["user_name"]);
    assert_eq!(2 as usize, res_obj["hits"][4]["document"]["repo_content"].size());
    assert_eq!("body2", res_obj["hits"][4]["document"]["repo_content"][0]);
    assert_eq!("body3", res_obj["hits"][4]["document"]["repo_content"][1]);
    assert_eq!(2 as usize, res_obj["hits"][4]["document"]["repo_stars"].size());
    assert_eq!(4562, res_obj["hits"][4]["document"]["repo_stars"][0]);
    assert_eq!(945, res_obj["hits"][4]["document"]["repo_stars"][1]);

    req_params = params(&[
        (&*("collection"), &*("Users")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Links(id: *)")),
        (&*("include_fields"), &*("user_id, user_name, $Repos(repo_content, repo_stars, strategy:merge), ")),
        (&*("exclude_fields"), &*("$Links(*), ")),
        (&*("sort_by"), &*("$Repos(repo_stars: desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("user_d", res_obj["hits"][0]["document"]["user_id"]);
    assert_eq!("Aby", res_obj["hits"][0]["document"]["user_name"]);
    assert_eq!(3 as usize, res_obj["hits"][0]["document"]["repo_content"].size());
    assert_eq!("body2", res_obj["hits"][0]["document"]["repo_content"][0]);
    assert_eq!("body3", res_obj["hits"][0]["document"]["repo_content"][1]);
    assert_eq!("body4", res_obj["hits"][0]["document"]["repo_content"][2]);
    assert_eq!(3 as usize, res_obj["hits"][0]["document"]["repo_stars"].size());
    assert_eq!(4562, res_obj["hits"][0]["document"]["repo_stars"][0]);
    assert_eq!(945, res_obj["hits"][0]["document"]["repo_stars"][1]);
    assert_eq!(95, res_obj["hits"][0]["document"]["repo_stars"][2]);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("user_b", res_obj["hits"][1]["document"]["user_id"]);
    assert_eq!("Ruby", res_obj["hits"][1]["document"]["user_name"]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"]["repo_content"].size());
    assert_eq!("body1", res_obj["hits"][1]["document"]["repo_content"][0]);
    assert_eq!("body2", res_obj["hits"][1]["document"]["repo_content"][1]);
    assert_eq!("body3", res_obj["hits"][1]["document"]["repo_content"][2]);
    assert_eq!(3 as usize, res_obj["hits"][1]["document"]["repo_stars"].size());
    assert_eq!(431, res_obj["hits"][1]["document"]["repo_stars"][0]);
    assert_eq!(4562, res_obj["hits"][1]["document"]["repo_stars"][1]);
    assert_eq!(945, res_obj["hits"][1]["document"]["repo_stars"][2]);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][2]["document"].size());
    assert_eq!("user_a", res_obj["hits"][2]["document"]["user_id"]);
    assert_eq!("Roshan", res_obj["hits"][2]["document"]["user_name"]);
    assert_eq!(2 as usize, res_obj["hits"][2]["document"]["repo_content"].size());
    assert_eq!("body2", res_obj["hits"][2]["document"]["repo_content"][0]);
    assert_eq!("body3", res_obj["hits"][2]["document"]["repo_content"][1]);
    assert_eq!(2 as usize, res_obj["hits"][2]["document"]["repo_stars"].size());
    assert_eq!(4562, res_obj["hits"][2]["document"]["repo_stars"][0]);
    assert_eq!(945, res_obj["hits"][2]["document"]["repo_stars"][1]);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][3]["document"].size());
    assert_eq!("user_e", res_obj["hits"][3]["document"]["user_id"]);
    assert_eq!("Andy", res_obj["hits"][3]["document"]["user_name"]);
    assert_eq!(2 as usize, res_obj["hits"][3]["document"]["repo_content"].size());
    assert_eq!("body3", res_obj["hits"][3]["document"]["repo_content"][0]);
    assert_eq!("body4", res_obj["hits"][3]["document"]["repo_content"][1]);
    assert_eq!(2 as usize, res_obj["hits"][3]["document"]["repo_stars"].size());
    assert_eq!(945, res_obj["hits"][3]["document"]["repo_stars"][0]);
    assert_eq!(95, res_obj["hits"][3]["document"]["repo_stars"][1]);

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!(4 as usize, res_obj["hits"][4]["document"].size());
    assert_eq!("user_c", res_obj["hits"][4]["document"]["user_id"]);
    assert_eq!("Joe", res_obj["hits"][4]["document"]["user_name"]);
    assert_eq!(2 as usize, res_obj["hits"][4]["document"]["repo_content"].size());
    assert_eq!("body1", res_obj["hits"][4]["document"]["repo_content"][0]);
    assert_eq!("body3", res_obj["hits"][4]["document"]["repo_content"][1]);
    assert_eq!(2 as usize, res_obj["hits"][4]["document"]["repo_stars"].size());
    assert_eq!(431, res_obj["hits"][4]["document"]["repo_stars"][0]);
    assert_eq!(945, res_obj["hits"][4]["document"]["repo_stars"][1]);
}

#[test]
fn SortByMultipleReferenceMatches() {
    let env = Env::new();
    setup_sort(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Users")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Links(repo_id:=[repo_a, repo_b, repo_d])")),
        (&*("include_fields"), &*("user_id, user_name, $Repos(repo_content, repo_stars, strategy:nest_array), ")),
        (&*("exclude_fields"), &*("$Links(*), ")),
        (&*("sort_by"), &*("$Repos(repo_location(13.12631, 80.20252): asc), user_name:desc")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!(3 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("Ruby", res_obj["hits"][0]["document"]["user_name"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Repos"].size());
    assert_eq!("body1", res_obj["hits"][0]["document"]["Repos"][0]["repo_content"]);
    assert_eq!("body2", res_obj["hits"][0]["document"]["Repos"][1]["repo_content"]);
    assert_eq!(15310, res_obj["hits"][0]["geo_distance_meters"]["repo_location"]);

    assert_eq!(3 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("Joe", res_obj["hits"][1]["document"]["user_name"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["Repos"].size());
    assert_eq!("body1", res_obj["hits"][1]["document"]["Repos"][0]["repo_content"]);
    assert_eq!(15310, res_obj["hits"][1]["geo_distance_meters"]["repo_location"]);

    assert_eq!(3 as usize, res_obj["hits"][2]["document"].size());
    assert_eq!("Roshan", res_obj["hits"][2]["document"]["user_name"]);
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["Repos"].size());
    assert_eq!("body2", res_obj["hits"][2]["document"]["Repos"][0]["repo_content"]);
    assert_eq!(15492, res_obj["hits"][2]["geo_distance_meters"]["repo_location"]);

    assert_eq!("Aby", res_obj["hits"][3]["document"]["user_name"]);
    assert_eq!(2 as usize, res_obj["hits"][3]["document"]["Repos"].size());
    assert_eq!("body2", res_obj["hits"][3]["document"]["Repos"][0]["repo_content"]);
    assert_eq!("body4", res_obj["hits"][3]["document"]["Repos"][1]["repo_content"]);
    assert_eq!(15492, res_obj["hits"][3]["geo_distance_meters"]["repo_location"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(product_price: >0)")),
        (&*("sort_by"), &*("$Customers(product_price:asc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(73.5, res_obj["hits"][0]["document"]["Customers"][0]["product_price"]);
    assert_eq!(140, res_obj["hits"][0]["document"]["Customers"][1]["product_price"]);

    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!(143, res_obj["hits"][1]["document"]["Customers"][0]["product_price"]);
    assert_eq!(75, res_obj["hits"][1]["document"]["Customers"][1]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(product_price: >0)")),
        (&*("sort_by"), &*("$Customers(product_price:desc)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(143, res_obj["hits"][0]["document"]["Customers"][0]["product_price"]);
    assert_eq!(75, res_obj["hits"][0]["document"]["Customers"][1]["product_price"]);

    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!(73.5, res_obj["hits"][1]["document"]["Customers"][0]["product_price"]);
    assert_eq!(140, res_obj["hits"][1]["document"]["Customers"][1]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*(r#""our""#)),
        (&*("query_by"), &*("product_description")),
        (&*("filter_by"), &*("$Customers(product_price: >0)")),
        (&*("include_fields"), &*("product_id, $Customers(product_price)")),
        (&*("sort_by"), &*("$Customers(customer_name:asc, product_price:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(143, res_obj["hits"][0]["document"]["Customers"][0]["product_price"]);
    assert_eq!(75, res_obj["hits"][0]["document"]["Customers"][1]["product_price"]);

    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!(73.5, res_obj["hits"][1]["document"]["Customers"][0]["product_price"]);
    assert_eq!(140, res_obj["hits"][1]["document"]["Customers"][1]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("natural products")),
        (&*("query_by"), &*("embedding")),
        (&*("filter_by"), &*("$Customers(product_price:>0)")),
        (&*("include_fields"), &*("product_id, $Customers(product_available, customer_name)")),
        (&*("sort_by"), &*("$Customers(_eval(product_available:true && customer_name:Dan): desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!("Joe", res_obj["hits"][0]["document"]["Customers"][0]["customer_name"]);
    assert_eq!(true, res_obj["hits"][0]["document"]["Customers"][0]["product_available"]);
    assert_eq!("Dan", res_obj["hits"][0]["document"]["Customers"][1]["customer_name"]);
    assert_eq!(true, res_obj["hits"][0]["document"]["Customers"][1]["product_available"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!("Joe", res_obj["hits"][1]["document"]["Customers"][0]["customer_name"]);
    assert_eq!(false, res_obj["hits"][1]["document"]["Customers"][0]["product_available"]);
    assert_eq!("Dan", res_obj["hits"][1]["document"]["Customers"][1]["customer_name"]);
    assert_eq!(false, res_obj["hits"][1]["document"]["Customers"][1]["product_available"]);

    let mut model_config = parse(
        r#"{
        "model_name": "ts/e5-small"
    }"#,
    );
    let mut query_embedding =
        env.embedder_manager().get_text_embedder(model_config).get().embed_query("natural products");
    let mut vec_string = ("[").to_string();
    for i in query_embedding.embedding.iter() {
        vec_string.push_str(&((i).to_string()));
        vec_string.push_str(&(","));
    }
    vec_string.pop();
    vec_string.push(']');

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("vector_query"), &*(format!("{}{}{}", "embedding:(", vec_string, ", flat_search_cutoff: 0)"))),
        (&*("filter_by"), &*("$Customers(product_price:>0)")),
        (&*("include_fields"), &*("product_id, $Customers(product_available, customer_name)")),
        (&*("sort_by"), &*("$Customers(_eval(product_available:true && customer_name:Dan): asc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!("Joe", res_obj["hits"][0]["document"]["Customers"][0]["customer_name"]);
    assert_eq!(false, res_obj["hits"][0]["document"]["Customers"][0]["product_available"]);
    assert_eq!("Dan", res_obj["hits"][0]["document"]["Customers"][1]["customer_name"]);
    assert_eq!(false, res_obj["hits"][0]["document"]["Customers"][1]["product_available"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("product_a", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!("Joe", res_obj["hits"][1]["document"]["Customers"][0]["customer_name"]);
    assert_eq!(true, res_obj["hits"][1]["document"]["Customers"][0]["product_available"]);
    assert_eq!("Dan", res_obj["hits"][1]["document"]["Customers"][1]["customer_name"]);
    assert_eq!(true, res_obj["hits"][1]["document"]["Customers"][1]["product_available"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("soap")),
        (&*("query_by"), &*("product_name, embedding")),
        (&*("filter_by"), &*("$Customers(product_price: >0)")),
        (&*("include_fields"), &*("product_id, $Customers(product_available, product_price)")),
        (&*("sort_by"), &*("$Customers(_eval([ (product_available:true): 3, (product_price:>100): 2 ]): desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(143, res_obj["hits"][0]["document"]["Customers"][0]["product_price"]);
    assert_eq!(true, res_obj["hits"][0]["document"]["Customers"][0]["product_available"]);
    assert_eq!(75, res_obj["hits"][0]["document"]["Customers"][1]["product_price"]);
    assert_eq!(true, res_obj["hits"][0]["document"]["Customers"][1]["product_available"]);
    assert_eq!(0.15000000596046448, res_obj["hits"][0]["hybrid_search_info"]["rank_fusion_score"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!(73.5, res_obj["hits"][1]["document"]["Customers"][0]["product_price"]);
    assert_eq!(false, res_obj["hits"][1]["document"]["Customers"][0]["product_available"]);
    assert_eq!(140, res_obj["hits"][1]["document"]["Customers"][1]["product_price"]);
    assert_eq!(false, res_obj["hits"][1]["document"]["Customers"][1]["product_available"]);
    assert_eq!(1 as f64, res_obj["hits"][1]["hybrid_search_info"]["rank_fusion_score"].f());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("p")),
        (&*("query_by"), &*("product_name")),
        (&*("infix"), &*("always")),
        (&*("filter_by"), &*("$Customers(product_price: >0)")),
        (&*("include_fields"), &*("product_id, $Customers(product_available, product_price)")),
        (&*("sort_by"), &*("$Customers(product_available:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(143, res_obj["hits"][0]["document"]["Customers"][0]["product_price"]);
    assert_eq!(true, res_obj["hits"][0]["document"]["Customers"][0]["product_available"]);
    assert_eq!(75, res_obj["hits"][0]["document"]["Customers"][1]["product_price"]);
    assert_eq!(true, res_obj["hits"][0]["document"]["Customers"][1]["product_available"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("product_b", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["Customers"].size());
    assert_eq!(73.5, res_obj["hits"][1]["document"]["Customers"][0]["product_price"]);
    assert_eq!(false, res_obj["hits"][1]["document"]["Customers"][0]["product_available"]);
    assert_eq!(140, res_obj["hits"][1]["document"]["Customers"][1]["product_price"]);
    assert_eq!(false, res_obj["hits"][1]["document"]["Customers"][1]["product_available"]);

    req_params = params(&[
        (&*("collection"), &*("movies")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$movie_directors(id: *)")),
        (&*("include_fields"), &*("title, $movie_directors(person_id)")),
        (&*("sort_by"), &*("$movie_directors(_eval(person_id: person_a):desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("Oppenheimer", res_obj["hits"][0]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["movie_directors"].size());
    assert_eq!("person_a", res_obj["hits"][0]["document"]["movie_directors"]["person_id"]);

    assert_eq!("Tenet", res_obj["hits"][1]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["movie_directors"].size());
    assert_eq!("person_a", res_obj["hits"][1]["document"]["movie_directors"]["person_id"]);

    assert_eq!("Barbie", res_obj["hits"][2]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["movie_directors"].size());
    assert_eq!("person_b", res_obj["hits"][2]["document"]["movie_directors"]["person_id"]);

    req_params = params(&[
        (&*("collection"), &*("people")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$movie_directors(id: *)")),
        (&*("include_fields"), &*("person_id, $movies(title, strategy: nest_array)")),
        (&*("exclude_fields"), &*("$movie_directors(*)")),
        (&*("sort_by"), &*("$movies(title:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("person_a", res_obj["hits"][0]["document"]["person_id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["movies"].size());
    assert_eq!("Tenet", res_obj["hits"][0]["document"]["movies"][0]["title"]);
    assert_eq!("Oppenheimer", res_obj["hits"][0]["document"]["movies"][1]["title"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("person_b", res_obj["hits"][1]["document"]["person_id"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["movies"].size());
    assert_eq!("Barbie", res_obj["hits"][1]["document"]["movies"][0]["title"]);
}

#[test]
fn FilterByReferenceAlias() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string", "sort": true},
                    {"name": "product_description", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4"
            }"#,
        ),
    ];

    env.set_model_dir(test_models_dir());

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut symlink_op = env.upsert_symlink("Products_alias", "Products");
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    symlink_op = env.upsert_symlink("Customers_alias", "Customers");
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    let mut req_params = params(&[
        (&*("collection"), &*("Products_alias")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a && product_price:<100)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("product_price"));

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers_alias(customer_id:=customer_a && product_price:<100)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["Customers_alias"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_price"));

    req_params = params(&[
        (&*("collection"), &*("Products_alias")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers_alias(customer_id:=customer_a && product_price:<100)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["Customers_alias"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_price"));

    req_params = params(&[
        (&*("collection"), &*("Products_alias")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers_alias(customer_id:=customer_a && product_price:<100)")),
        (&*("include_fields"), &*("product_name, $Customers_alias(product_id, product_price)")),
        (&*("exclude_fields"), &*("$Customers_alias(product_id)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["Customers_alias"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_price"));

    req_params = params(&[
        (&*("collection"), &*("Products_alias")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers_alias(customer_id:=customer_a)")),
        (&*("include_fields"), &*("product_name, $Customers_alias(product_id, product_price)")),
        (&*("exclude_fields"), &*("$Customers_alias(product_id)")),
        (&*("sort_by"), &*("$Customers_alias(product_price: desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!("shampoo", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("Customers_alias"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_price"));
    assert_eq!(143, res_obj["hits"][0]["document"]["Customers_alias"]["product_price"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!(1, res_obj["hits"][1]["document"].count("product_name"));
    assert_eq!("soap", res_obj["hits"][1]["document"]["product_name"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("Customers_alias"));
    assert_eq!(1, res_obj["hits"][1]["document"]["Customers_alias"].count("product_price"));
    assert_eq!(73.5, res_obj["hits"][1]["document"]["Customers_alias"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("customer_name:= [Joe, Dan] && product_price:<100")),
        (&*("include_fields"), &*("$Products_alias(product_name, strategy:merge), product_price")),
        (&*("sort_by"), &*("$Products_alias(product_name:desc)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(2 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["product_price"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);
    assert_eq!(75, res_obj["hits"][1]["document"]["product_price"]);

    env.drop_collection("Customers");

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products_alias.product_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers_alias(customer_id:=customer_a && product_price:<100)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["Customers_alias"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_price"));

    drop(collection_create_op);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}
    assert!(load_op.ok(), "{}", load_op.error());

    assert!(env.get_collection("Products").unwrap().is_referenced_in("Customers"));

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers_alias(customer_id:=customer_a && product_price:<100)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(7 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("embedding"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["Customers_alias"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("customer_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers_alias"].count("product_price"));
}

#[test]
fn AsyncRefFieldAliasReference() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "production.bookings",
                "fields": [
                    {"name": "x", "type": "string", "facet": true}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut bookings = collection_create_op.get();

    let mut symlink_op = env.upsert_symlink("bookings", "production.bookings");
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    schema_json = parse(
        r#"{
                "name": "production.booking-payments",
                "fields": [
                    {"name": "bookingId", "type": "string", "facet": true, "sort": true,
                     "reference": "bookings.id", "async_reference": true},
                    {"name": "amount", "type": "int32", "facet": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut booking_payments = collection_create_op.get();

    let mut add_op = bookings.add(r#"{"id":"booking-11","x":"11"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    add_op = booking_payments.add(r#"{"id":"payment-1","bookingId":"booking-11","amount":100}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let run_join_query = |env: &Env, stage: &str| {
        let mut async_refs = env.get_collection("production.bookings").unwrap().get_async_referenced_ins();
        assert_eq!(1 as usize, async_refs.size());
        assert_eq!("id", async_refs.begin().first);
        assert_eq!(1 as usize, async_refs.begin().second.size());
        assert_eq!("production.booking-payments", async_refs.begin().second.begin().collection);
        assert_eq!("bookingId", async_refs.begin().second.begin().field);

        let mut ref_fields = env.get_collection("production.booking-payments").unwrap().get_reference_fields();
        assert_eq!(1 as usize, ref_fields.size());
        assert_eq!("bookingId", ref_fields.begin().first);
        assert_eq!("production.bookings", ref_fields.begin().second.collection);
        assert_eq!("id", ref_fields.begin().second.field);

        let mut req_params = params(&[
            (&*("collection"), &*("production.booking-payments")),
            (&*("q"), &*("*")),
            (&*("query_by"), &*("bookingId")),
            (&*("filter_by"), &*("$bookings(x:=`11`)")),
        ]);
        let mut embedded_params = json!({});
        let mut json_res = String::new();
        let mut now_ts = now_micros_i64();

        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());

        let mut res_obj = parse(&json_res);
        assert_eq!(1, res_obj["found"].i());
        assert_eq!(1 as usize, res_obj["hits"].size());
        assert_eq!("payment-1", res_obj["hits"][0]["document"]["id"].s());
        assert_eq!("booking-11", res_obj["hits"][0]["document"]["bookingId"].s());
        assert_eq!(100, res_obj["hits"][0]["document"]["amount"].i());
    };

    run_join_query(&env, "before restart");

    drop(collection_create_op);
    drop(bookings);
    drop(booking_payments);
    env.restart();

    let mut reloaded_bookings = env.get_collection("production.bookings");
    assert!(reloaded_bookings.is_some());
    let mut reloaded_bookings = reloaded_bookings.unwrap();
    assert!(reloaded_bookings.is_referenced_in("production.booking-payments"));

    run_join_query(&env, "after restart");
}

#[test]
fn AsyncRefFieldReverseJoinSurvivesAliasTargetSwap() {
    let env = Env::new();
    let parent_alias_name = "postgresql";
    let parent_v1_collection_name = "postgresql_v1";
    let parent_v2_collection_name = "postgresql_v2";
    let child_collection_name = "include";
    let create_parent_collection = |collection_name: &str, matching_doc_id: &str, add_dummy_first: bool| {
        let mut schema_json = json!({});
        schema_json["name"] = json!(collection_name);
        schema_json["fields"] = json!([
            {"name": "variant_pack_uuid", "type": "string", "facet": true},
            {"name": "display_name", "type": "string"}
        ]);
        let collection_create_op = env.create_collection_json(schema_json);
        assert!(collection_create_op.ok(), "{}", collection_create_op.error());
        let parent = collection_create_op.get();
        if add_dummy_first {
            let add_op =
                parent.add(r#"{"id": "dummy-v2", "variant_pack_uuid": "dummy", "display_name": "placeholder"}"#);
            assert!(add_op.ok(), "{}", add_op.error());
        }
        let matching_doc =
            json!({"id": matching_doc_id, "variant_pack_uuid": "vp-11", "display_name": "coconut water"});
        let add_op = parent.add(&matching_doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
        let add_op = parent.add(r#"{"id": "vp-12", "variant_pack_uuid": "vp-12", "display_name": "coconut milk"}"#);
        assert!(add_op.ok(), "{}", add_op.error());
        parent
    };
    let parent_v1 = create_parent_collection(parent_v1_collection_name, "vp-11-v1", false);
    let upsert_op = env.upsert_symlink(parent_alias_name, parent_v1_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut child_schema = json!({});
    child_schema["name"] = json!(child_collection_name);
    child_schema["fields"] = json!([
        {"name": "variant_pack_uuid", "type": "string", "facet": true,
         "reference": format!("{parent_alias_name}.variant_pack_uuid"), "async_reference": true},
        {"name": "restaurant_uuid", "type": "string", "facet": true}
    ]);
    let collection_create_op = env.create_collection_json(child_schema);
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let child = collection_create_op.get();
    assert!(child.add(r#"{"id": "inc-1", "variant_pack_uuid": "vp-11", "restaurant_uuid": "r1"}"#).ok());
    assert!(child.add(r#"{"id": "inc-2", "variant_pack_uuid": "vp-12", "restaurant_uuid": "r2"}"#).ok());

    let run_reverse_join_query = |stage: &str, expected_doc_id: &str| {
        let mut req_params = params(&[
            ("collection", parent_alias_name),
            ("q", "water"),
            ("query_by", "display_name"),
            ("filter_by", "$include(restaurant_uuid:=`r1`)"),
        ]);
        let mut json_res = String::new();
        let search_op = env.do_search_into(&mut req_params, &json!({}), &mut json_res);
        assert!(search_op.ok(), "{stage}: {}", search_op.error());
        let res_obj = parse(&json_res);
        assert!(res_obj["found"].i() == 1 && res_obj["hits"].size() == 1, "{stage}: {json_res}");
        assert_eq!(expected_doc_id, res_obj["hits"][0]["document"]["id"].s(), "{stage}: {json_res}");
    };

    run_reverse_join_query("before alias swap", "vp-11-v1");
    let parent_v1_seq_id_op = parent_v1.doc_id_to_seq_id("vp-11-v1");
    assert!(parent_v1_seq_id_op.ok(), "{}", parent_v1_seq_id_op.error());
    let child_doc = child.get("inc-1").get();
    assert_eq!(parent_v1_seq_id_op.get() as i64, child_doc["variant_pack_uuid_sequence_id"].i());

    let parent_v2 = create_parent_collection(parent_v2_collection_name, "vp-11-v2", true);
    let parent_v2_seq_id_op = parent_v2.doc_id_to_seq_id("vp-11-v2");
    assert!(parent_v2_seq_id_op.ok(), "{}", parent_v2_seq_id_op.error());
    assert_ne!(parent_v1_seq_id_op.get(), parent_v2_seq_id_op.get());

    let upsert_op = env.upsert_symlink(parent_alias_name, parent_v2_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    run_reverse_join_query("after alias swap", "vp-11-v2");

    let referenced_in_op = env.is_referenced_in_with_lock(parent_v2_collection_name, child_collection_name);
    assert!(referenced_in_op.ok(), "{}", referenced_in_op.error());
    assert_eq!("variant_pack_uuid", referenced_in_op.get().field);
    assert_eq!("variant_pack_uuid", referenced_in_op.get().referenced_field_name);

    let async_refs = parent_v2.get_async_referenced_ins();
    assert_eq!(1, async_refs.len());
    assert_eq!(1, async_refs.count("variant_pack_uuid"));
    assert_eq!(1, async_refs["variant_pack_uuid"].count(reference_pair_t(child_collection_name, "variant_pack_uuid")));

    let old_async_refs = parent_v1.get_async_referenced_ins();
    assert!(old_async_refs.is_empty());
    let old_referenced_in_op = env.is_referenced_in_with_lock(parent_v1_collection_name, child_collection_name);
    assert!(!old_referenced_in_op.ok());

    let ref_fields = child.get_reference_fields();
    assert_eq!(1, ref_fields.len());
    assert_eq!(parent_v2_collection_name, ref_fields.begin().second.collection);
    assert_eq!("variant_pack_uuid", ref_fields.begin().second.field);
    assert_eq!("variant_pack_uuid", ref_fields.begin().second.referenced_field.name);

    let child_doc = child.get("inc-1").get();
    assert_eq!(parent_v2_seq_id_op.get() as i64, child_doc["variant_pack_uuid_sequence_id"].i());
}

#[test]
fn FailedAliasTargetSwapAsyncBackfillRestoresReferenceOwnership() {
    let env = Env::new();
    let (alias, v1_name, v2_name, child_name) = (
        "authors_rollback_alias",
        "authors_rollback_v1",
        "authors_rollback_v2",
        "books_referencing_authors_rollback_alias",
    );
    let parent_v1 = parent_with(&env, v1_name, &[json!({"id": "author-1", "name": "Enid Blyton"})]);
    let parent_v1_seq_id_op = parent_v1.doc_id_to_seq_id("author-1");
    assert!(parent_v1_seq_id_op.ok());
    assert!(env.upsert_symlink(alias, v1_name).ok());
    let child = child_of(&env, child_name, alias);
    assert!(child.add(r#"{"id":"book-1","author_ids":["author-1"],"title":"Alias Book"}"#).ok());
    let child_doc = child.get("book-1").get();
    assert_eq!(1, child_doc["author_ids_sequence_id"].size());
    assert_eq!(parent_v1_seq_id_op.get() as i64, child_doc["author_ids_sequence_id"][0].i());
    let mut docs = dummies(5000);
    docs.push(json!({"id": "author-1", "name": "Enid Blyton v2"}));
    let parent_v2 = parent_with(&env, v2_name, &docs);

    let (upsert_op, corruption_done) =
        upsert_symlink_with_corruptor(&env, &child, "author_ids", alias, v2_name, "book-1");
    assert!(corruption_done, "Test did not reach the post-mutation async backfill window.");
    assert!(!upsert_op.ok());
    assert!(upsert_op.error().contains("author_ids_sequence_id"), "{}", upsert_op.error());
    let alias_op = env.resolve_symlink(alias);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(v1_name, alias_op.get());
    let referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(v1_name));
    assert_eq!(1, referenced_ins[v1_name].count(child_name));
    assert_eq!(0, referenced_ins.count(v2_name));
    let parent_v1_async_refs = parent_v1.get_async_referenced_ins();
    assert_eq!(1, parent_v1_async_refs.len());
    assert_eq!(1, parent_v1_async_refs.count("id"));
    assert_eq!(1, parent_v1_async_refs["id"].count(reference_pair_t(child_name, "author_ids")));
    assert!(parent_v2.get_async_referenced_ins().is_empty());
    let ref_fields = child.get_reference_fields();
    assert_eq!(1, ref_fields.len());
    assert_eq!(v1_name, ref_fields.begin().second.collection);
    assert_eq!("id", ref_fields.begin().second.field);
    assert_eq!("id", ref_fields.begin().second.referenced_field.name);
}

#[test]
fn FailedAliasTargetSwapAsyncBackfillDoesNotLeaveNewTargetHelperIds() {
    let env = Env::new();
    let (alias, v1_name, v2_name, child_name) = (
        "authors_partial_backfill_alias",
        "authors_partial_backfill_v1",
        "authors_partial_backfill_v2",
        "books_referencing_authors_partial_backfill_alias",
    );
    let parent_v1 = parent_with(
        &env,
        v1_name,
        &[json!({"id": "author-1", "name": "Author One v1"}), json!({"id": "author-2", "name": "Author Two v1"})],
    );
    let (v1_author_1, v1_author_2) =
        (parent_v1.doc_id_to_seq_id("author-1").get(), parent_v1.doc_id_to_seq_id("author-2").get());
    assert!(env.upsert_symlink(alias, v1_name).ok());
    let child = child_of(&env, child_name, alias);
    assert!(child.add(r#"{"id":"book-1","author_ids":["author-1"],"title":"First Alias Book"}"#).ok());
    assert!(child.add(r#"{"id":"book-2","author_ids":["author-2"],"title":"Second Alias Book"}"#).ok());
    assert_eq!(v1_author_1 as i64, child.get("book-1").get()["author_ids_sequence_id"][0].i());
    assert_eq!(v1_author_2 as i64, child.get("book-2").get()["author_ids_sequence_id"][0].i());
    let mut docs = vec![
        json!({"id": "dummy-before-author-1", "name": "Dummy Before Author One"}),
        json!({"id": "author-1", "name": "Author One v2"}),
    ];
    docs.extend(dummies(5000));
    docs.push(json!({"id": "author-2", "name": "Author Two v2"}));
    let parent_v2 = parent_with(&env, v2_name, &docs);
    let v2_author_1 = parent_v2.doc_id_to_seq_id("author-1").get();
    assert_ne!(v1_author_1, v2_author_1);

    let (upsert_op, corruption_done) =
        upsert_symlink_with_corruptor(&env, &child, "author_ids", alias, v2_name, "book-2");
    assert!(corruption_done, "Test did not reach the async backfill failure window.");
    assert!(!upsert_op.ok());
    assert!(upsert_op.error().contains("author_ids_sequence_id"), "{}", upsert_op.error());
    let alias_op = env.resolve_symlink(alias);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(v1_name, alias_op.get());
    let book_1_doc = child.get("book-1").get();
    assert_eq!(1, book_1_doc["author_ids_sequence_id"].size());
    assert_eq!(v1_author_1 as i64, book_1_doc["author_ids_sequence_id"][0].i());
    assert_ne!(v2_author_1 as i64, book_1_doc["author_ids_sequence_id"][0].i());
}

#[test]
fn FailedAliasTargetSwapAsyncBackfillRollbackRestoresPreviouslyBackfilledChildren() {
    let env = Env::new();
    let (alias, v1_name, v2_name) =
        ("authors_multi_backfill_alias", "authors_multi_backfill_v1", "authors_multi_backfill_v2");
    let (first_name, second_name) =
        ("a_books_referencing_authors_multi_backfill_alias", "b_books_referencing_authors_multi_backfill_alias");
    let parent_v1 = parent_with(
        &env,
        v1_name,
        &[json!({"id": "author-1", "name": "Author One v1"}), json!({"id": "author-2", "name": "Author Two v1"})],
    );
    let (v1_author_1, v1_author_2) =
        (parent_v1.doc_id_to_seq_id("author-1").get(), parent_v1.doc_id_to_seq_id("author-2").get());
    assert!(env.upsert_symlink(alias, v1_name).ok());
    let first_child = child_of(&env, first_name, alias);
    let second_child = child_of(&env, second_name, alias);
    assert!(first_child.add(r#"{"id":"book-a","author_ids":["author-1"],"title":"First Alias Book"}"#).ok());
    assert!(second_child.add(r#"{"id":"book-b","author_ids":["author-2"],"title":"Second Alias Book"}"#).ok());
    assert_eq!(v1_author_1 as i64, first_child.get("book-a").get()["author_ids_sequence_id"][0].i());
    assert_eq!(v1_author_2 as i64, second_child.get("book-b").get()["author_ids_sequence_id"][0].i());
    let mut docs = vec![
        json!({"id": "dummy-before-author-1", "name": "Dummy Before Author One"}),
        json!({"id": "author-1", "name": "Author One v2"}),
    ];
    docs.extend(dummies(5000));
    docs.push(json!({"id": "author-2", "name": "Author Two v2"}));
    let parent_v2 = parent_with(&env, v2_name, &docs);
    let v2_author_1 = parent_v2.doc_id_to_seq_id("author-1").get();
    assert_ne!(v1_author_1, v2_author_1);

    let (upsert_op, corruption_done) =
        upsert_symlink_with_corruptor(&env, &second_child, "author_ids", alias, v2_name, "book-b");
    assert!(corruption_done, "Test did not reach the second child async backfill failure window.");
    assert!(!upsert_op.ok());
    assert!(upsert_op.error().contains("author_ids_sequence_id"), "{}", upsert_op.error());
    let alias_op = env.resolve_symlink(alias);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(v1_name, alias_op.get());
    assert_eq!(v1_name, first_child.get_reference_fields().begin().second.collection);
    assert_eq!(v1_name, second_child.get_reference_fields().begin().second.collection);
    let first_child_doc = first_child.get("book-a").get();
    assert_eq!(1, first_child_doc["author_ids_sequence_id"].size());
    assert_eq!(v1_author_1 as i64, first_child_doc["author_ids_sequence_id"][0].i());
    assert_ne!(v2_author_1 as i64, first_child_doc["author_ids_sequence_id"][0].i());
}

#[test]
fn AsyncRefFieldAliasTargetSwapToFutureCollectionRebindsAliasReferencesOnly() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "authors_alias";
    let parent_v1_collection_name: &str = "authors_v1";
    let parent_v2_collection_name: &str = "authors_v2";
    let child_collection_referencing_alias_name: &str = "books_referencing_authors_alias";
    let child_collection_referencing_parent_v1_name: &str = "books_referencing_authors_v1";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "name", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_v1_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent_v1 = collection_create_op.get();

    let mut add_op = parent_v1.add(r#"{"id":"author-1","name":"Enid Blyton"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut parent_v1_seq_id_op = parent_v1.doc_id_to_seq_id("author-1");
    assert!(parent_v1_seq_id_op.ok(), "{}", parent_v1_seq_id_op.error());

    let mut upsert_op = env.upsert_symlink(&parent_alias_name, &parent_v1_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "author_id", "type": "string", "reference": "authors_alias.id", "async_reference": true},
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_referencing_alias_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut alias_child = collection_create_op.get();

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "author_id", "type": "string", "reference": "authors_v1.id", "async_reference": true},
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_referencing_parent_v1_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut direct_child = collection_create_op.get();

    add_op = alias_child.add(r#"{"id":"alias-book-1","author_id":"author-1","title":"Alias Book"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = direct_child.add(r#"{"id":"direct-book-1","author_id":"author-1","title":"Direct Book"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut alias_child_doc = alias_child.get("alias-book-1").get();
    assert_eq!(parent_v1_seq_id_op.get() as i64, alias_child_doc["author_id_sequence_id"]);
    let mut direct_child_doc = direct_child.get("direct-book-1").get();
    assert_eq!(parent_v1_seq_id_op.get() as i64, direct_child_doc["author_id_sequence_id"]);

    let mut referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_v1_collection_name));
    assert_eq!(1, referenced_ins[&*parent_v1_collection_name].count(child_collection_referencing_alias_name));
    assert_eq!(1, referenced_ins[&*parent_v1_collection_name].count(child_collection_referencing_parent_v1_name));

    upsert_op = env.upsert_symlink(&parent_alias_name, &parent_v2_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_v1_collection_name));
    assert_eq!(0, referenced_ins[&*parent_v1_collection_name].count(child_collection_referencing_alias_name));
    assert_eq!(1, referenced_ins[&*parent_v1_collection_name].count(child_collection_referencing_parent_v1_name));
    // DEV: under the alias until its new target exists (v31 moves it to the target's name at once).
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_collection_referencing_alias_name));
    assert_eq!(0, referenced_ins[&*parent_alias_name].count(child_collection_referencing_parent_v1_name));

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "name", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_v2_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent_v2 = collection_create_op.get();

    add_op = parent_v2.add(r#"{"id":"dummy","name":"Placeholder"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = parent_v2.add(r#"{"id":"author-1","name":"Enid Blyton v2"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut parent_v2_seq_id_op = parent_v2.doc_id_to_seq_id("author-1");
    assert!(parent_v2_seq_id_op.ok(), "{}", parent_v2_seq_id_op.error());
    assert_ne!(parent_v1_seq_id_op.get(), parent_v2_seq_id_op.get());

    referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_v1_collection_name));
    assert_eq!(1, referenced_ins[&*parent_v1_collection_name].count(child_collection_referencing_parent_v1_name));
    assert_eq!(0, referenced_ins[&*parent_v1_collection_name].count(child_collection_referencing_alias_name));
    assert_eq!(1, referenced_ins.count(parent_v2_collection_name));
    assert_eq!(1, referenced_ins[&*parent_v2_collection_name].count(child_collection_referencing_alias_name));
    assert_eq!(0, referenced_ins[&*parent_v2_collection_name].count(child_collection_referencing_parent_v1_name));
    assert_eq!(0, referenced_ins.count(parent_alias_name));

    let mut parent_v1_async_refs = parent_v1.get_async_referenced_ins();
    assert_eq!(1 as usize, parent_v1_async_refs.size());
    assert_eq!(1, parent_v1_async_refs.count("id"));
    assert_eq!(
        0,
        parent_v1_async_refs["id"].count(reference_pair_t(child_collection_referencing_alias_name, "author_id"))
    );
    assert_eq!(
        1,
        parent_v1_async_refs["id"].count(reference_pair_t(child_collection_referencing_parent_v1_name, "author_id"))
    );

    let mut parent_v2_async_refs = parent_v2.get_async_referenced_ins();
    assert_eq!(1 as usize, parent_v2_async_refs.size());
    assert_eq!(1, parent_v2_async_refs.count("id"));
    assert_eq!(
        1,
        parent_v2_async_refs["id"].count(reference_pair_t(child_collection_referencing_alias_name, "author_id"))
    );
    assert_eq!(
        0,
        parent_v2_async_refs["id"].count(reference_pair_t(child_collection_referencing_parent_v1_name, "author_id"))
    );

    let mut alias_ref_fields = alias_child.get_reference_fields();
    assert_eq!(1 as usize, alias_ref_fields.size());
    assert_eq!(parent_v2_collection_name, alias_ref_fields.begin().second.collection);
    assert_eq!("id", alias_ref_fields.begin().second.field);
    assert_eq!("id", alias_ref_fields.begin().second.referenced_field.name);

    let mut direct_ref_fields = direct_child.get_reference_fields();
    assert_eq!(1 as usize, direct_ref_fields.size());
    assert_eq!(parent_v1_collection_name, direct_ref_fields.begin().second.collection);
    assert_eq!("id", direct_ref_fields.begin().second.field);
    assert_eq!("id", direct_ref_fields.begin().second.referenced_field.name);

    alias_child_doc = alias_child.get("alias-book-1").get();
    assert_eq!(parent_v2_seq_id_op.get() as i64, alias_child_doc["author_id_sequence_id"]);
    direct_child_doc = direct_child.get("direct-book-1").get();
    assert_eq!(parent_v1_seq_id_op.get() as i64, direct_child_doc["author_id_sequence_id"]);
}

#[test]
fn AsyncRefFieldDeferredAliasReference() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "s1_child",
                "fields": [
                    {"name": "product_code", "type": "string", "reference": "s1_parent_alias.product_code", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    schema_json = parse(
        r#"{
                "name": "s1_parent",
                "fields": [
                    {"name": "product_code", "type": "string", "facet": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent = collection_create_op.get();

    let mut symlink_op = env.upsert_symlink("s1_parent_alias", "s1_parent");
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    let mut add_op = parent.add(r#"{"id":"p-11","product_code":"p-11"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    add_op = child.add(r#"{"id":"c-1","product_code":"p-11","note":"x"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let run_join_query = |env: &Env, stage: &str| {
        let mut parent_coll = env.get_collection("s1_parent");
        assert!(parent_coll.is_some());
        let mut parent_coll = parent_coll.unwrap();
        let mut async_refs = parent_coll.get_async_referenced_ins();
        assert_eq!(1 as usize, async_refs.size());
        assert_eq!(1, async_refs.count("product_code"));
        assert_eq!(1, async_refs["product_code"].count(reference_pair_t("s1_child", "product_code")));

        let mut child_coll = env.get_collection("s1_child");
        assert!(child_coll.is_some());
        let mut child_coll = child_coll.unwrap();
        let mut ref_fields = child_coll.get_reference_fields();
        assert_eq!(1 as usize, ref_fields.size());
        assert_eq!("product_code", ref_fields.begin().first);
        assert_eq!("s1_parent", ref_fields.begin().second.collection);
        assert_eq!("product_code", ref_fields.begin().second.field);
        assert_eq!("product_code", ref_fields.begin().second.referenced_field.name);

        let mut req_params = params(&[
            (&*("collection"), &*("s1_child")),
            (&*("q"), &*("*")),
            (&*("query_by"), &*("product_code")),
            (&*("filter_by"), &*("$s1_parent_alias(product_code:=`p-11`)")),
        ]);
        let mut embedded_params = json!({});
        let mut json_res = String::new();
        let mut now_ts = now_micros_i64();

        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());

        let mut res_obj = parse(&json_res);
        assert_eq!(1, res_obj["found"].i());
        assert_eq!(1 as usize, res_obj["hits"].size());
        assert_eq!("c-1", res_obj["hits"][0]["document"]["id"].s());
        assert_eq!("p-11", res_obj["hits"][0]["document"]["product_code"].s());
        assert_eq!("x", res_obj["hits"][0]["document"]["note"].s());
    };

    run_join_query(&env, "before restart");

    drop(collection_create_op);
    drop(child);
    drop(parent);
    env.restart();

    run_join_query(&env, "after restart");
}

#[test]
fn AsyncRefFieldDeferredAliasReferenceBackfillsPreAliasChildDocs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "child_referencing_parent_alias_v1",
                "fields": [
                    {"name": "product_code", "type": "string", "reference": "parent_alias_v1.product_code", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    schema_json = parse(
        r#"{
                "name": "parent_v1",
                "fields": [
                    {"name": "product_code", "type": "string", "facet": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent = collection_create_op.get();

    let mut add_op = parent.add(r#"{"id":"p-11","product_code":"p-11"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    add_op = child.add(r#"{"id":"c-1","product_code":"p-11","note":"x"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut child_doc = child.get("c-1").get();
    assert_eq!("product_code_sequence_id", child_doc[".ref"][0]);
    assert_eq!(Join::reference_helper_sentinel_value, child_doc["product_code_sequence_id"]);

    let mut symlink_op = env.upsert_symlink("parent_alias_v1", "parent_v1");
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    let mut parent_coll = env.get_collection("parent_v1");
    assert!(parent_coll.is_some());
    let mut parent_coll = parent_coll.unwrap();
    let mut async_refs = parent_coll.get_async_referenced_ins();
    assert_eq!(1 as usize, async_refs.size());
    assert_eq!(1, async_refs.count("product_code"));
    assert_eq!(
        1,
        async_refs["product_code"].count(reference_pair_t("child_referencing_parent_alias_v1", "product_code"))
    );

    let mut child_coll = env.get_collection("child_referencing_parent_alias_v1");
    assert!(child_coll.is_some());
    let mut child_coll = child_coll.unwrap();
    let mut ref_fields = child_coll.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!("product_code", ref_fields.begin().first);
    assert_eq!("parent_v1", ref_fields.begin().second.collection);
    assert_eq!("product_code", ref_fields.begin().second.field);
    assert_eq!("product_code", ref_fields.begin().second.referenced_field.name);

    child_doc = child_coll.get("c-1").get();
    assert_eq!(0, child_doc["product_code_sequence_id"]);

    let mut req_params = params(&[
        (&*("collection"), &*("child_referencing_parent_alias_v1")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_code")),
        (&*("filter_by"), &*("$parent_alias_v1(product_code:=`p-11`)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("c-1", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("p-11", res_obj["hits"][0]["document"]["product_code"].s());
    assert_eq!("x", res_obj["hits"][0]["document"]["note"].s());
}

#[test]
fn AsyncRefFieldDeferredAliasReferenceBackfillsFilterSyntaxValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_v1_name: &str = "parent_alias_v1_filter_syntax";
    let parent_v1_collection_name: &str = "parent_v1_filter_syntax_values";
    let child_collection_name: &str = "child_referencing_parent_alias_v1_filter_syntax";
    let mut reference_value = ("p-11 && (").to_string();

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "reference": "parent_alias_v1_filter_syntax.product_code", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_v1_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent_v1 = collection_create_op.get();

    let mut parent_doc = json!({});
    parent_doc["id"] = json!("p-v1");
    parent_doc["product_code"] = json!(reference_value);
    let mut add_op = parent_v1.add(parent_doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());
    let mut parent_v1_seq_id_op = parent_v1.doc_id_to_seq_id("p-v1");
    assert!(parent_v1_seq_id_op.ok(), "{}", parent_v1_seq_id_op.error());

    let mut child_doc = json!({});
    child_doc["id"] = json!("c-1");
    child_doc["product_code"] = json!(reference_value);
    child_doc["note"] = json!("x");
    add_op = child.add(child_doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    child_doc = child.get("c-1").get();
    assert_eq!("product_code_sequence_id", child_doc[".ref"][0]);
    assert_eq!(Join::reference_helper_sentinel_value, child_doc["product_code_sequence_id"]);

    let mut upsert_op = env.upsert_symlink(&parent_alias_v1_name, &parent_v1_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    child_doc = child.get("c-1").get();
    assert_eq!(parent_v1_seq_id_op.get() as i64, child_doc["product_code_sequence_id"]);

    let mut ref_fields = child.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_v1_collection_name, ref_fields.begin().second.collection);
}

#[test]
fn AsyncRefFieldDeferredAliasReferenceBackfillsIdReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "bookings";
    let parent_collection_name: &str = "production.bookings";
    let child_collection_name: &str = "production.booking-payments";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "bookingId", "type": "string", "facet": true, "sort": true,
                     "reference": "bookings.id", "async_reference": true},
                    {"name": "amount", "type": "int32", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut booking_payments = collection_create_op.get();

    let mut add_op = booking_payments.add(r#"{"id":"payment-1","bookingId":"booking-11","amount":100}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut child_doc = booking_payments.get("payment-1").get();
    assert_eq!("bookingId_sequence_id", child_doc[".ref"][0]);
    assert_eq!(Join::reference_helper_sentinel_value, child_doc["bookingId_sequence_id"]);

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "tenant", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut bookings = collection_create_op.get();

    add_op = bookings.add(r#"{"id":"booking-11","tenant":"prod"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut booking_seq_id_op = bookings.doc_id_to_seq_id("booking-11");
    assert!(booking_seq_id_op.ok(), "{}", booking_seq_id_op.error());

    let mut upsert_op = env.upsert_symlink(&parent_alias_name, &parent_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    child_doc = booking_payments.get("payment-1").get();
    assert_eq!(booking_seq_id_op.get() as i64, child_doc["bookingId_sequence_id"]);

    let mut async_refs = bookings.get_async_referenced_ins();
    assert_eq!(1 as usize, async_refs.size());
    assert_eq!(1, async_refs.count("id"));
    assert_eq!(1, async_refs["id"].count(reference_pair_t(child_collection_name, "bookingId")));

    let mut ref_fields = booking_payments.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_collection_name, ref_fields.begin().second.collection);
    assert_eq!("id", ref_fields.begin().second.field);
    assert_eq!("id", ref_fields.begin().second.referenced_field.name);

    let mut req_params = params(&[
        (&*("collection"), &*(child_collection_name)),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("bookingId")),
        (&*("filter_by"), &*("$bookings(tenant:=`prod`)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("payment-1", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("booking-11", res_obj["hits"][0]["document"]["bookingId"].s());
}

#[test]
fn StagedAsyncReferenceBackfillDoesNotOverwriteChildUpdateBetweenStageAndApply() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_collection_name: &str = "staged_backfill_parent";
    let child_collection_name: &str = "staged_backfill_child";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent = collection_create_op.get();

    let mut add_op = parent.add(r#"{"id":"parent-1","name":"Parent One"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "parent_id", "type": "string", "reference": "staged_backfill_parent.id", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    add_op = child.add(r#"{"id":"child-1","parent_id":"parent-1","note":"before stage"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut staged_updates = StagedUpdates::default();
    let mut stage_op = parent.stage_async_reference_helper_backfill("id", &child, "parent_id", &mut staged_updates);
    assert!(stage_op.ok(), "{}", stage_op.error());
    assert_eq!(1 as usize, staged_updates.size());

    let mut dirty_values = ("REJECT").to_string();
    let mut update_op =
        child.update_matching_filter("id:=child-1", r#"{"note":"updated after stage"}"#, &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(1, update_op.get()["num_updated"].i());

    let mut child_doc = child.get("child-1").get();
    assert_eq!("updated after stage", child_doc["note"].s());

    let mut apply_op = parent.apply_staged_async_reference_updates(&child, &child_collection_name, &mut staged_updates);
    assert!(apply_op.ok(), "{}", apply_op.error());

    child_doc = child.get("child-1").get();
    assert_eq!("updated after stage", child_doc["note"].s());
    assert_eq!(0, child_doc["parent_id_sequence_id"].i());
}

#[test]
fn StagedAsyncReferenceBackfillDoesNotOverwriteReferenceFieldUpdateBetweenStageAndApply() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_collection_name: &str = "staged_backfill_reference_update_parent";
    let child_collection_name: &str = "staged_backfill_reference_update_child";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent = collection_create_op.get();

    let mut add_op = parent.add(r#"{"id":"parent-1","name":"Parent One"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = parent.add(r#"{"id":"parent-2","name":"Parent Two"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut parent_1_seq_id_op = parent.doc_id_to_seq_id("parent-1");
    assert!(parent_1_seq_id_op.ok(), "{}", parent_1_seq_id_op.error());
    let mut parent_2_seq_id_op = parent.doc_id_to_seq_id("parent-2");
    assert!(parent_2_seq_id_op.ok(), "{}", parent_2_seq_id_op.error());

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "parent_id", "type": "string", "reference": "staged_backfill_reference_update_parent.id", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    add_op = child.add(r#"{"id":"child-1","parent_id":"parent-1","note":"before stage"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut child_doc = child.get("child-1").get();
    assert_eq!(parent_1_seq_id_op.get() as i64, child_doc["parent_id_sequence_id"].i());

    let mut staged_updates = StagedUpdates::default();
    let mut stage_op = parent.stage_async_reference_helper_backfill("id", &child, "parent_id", &mut staged_updates);
    assert!(stage_op.ok(), "{}", stage_op.error());
    assert_eq!(1 as usize, staged_updates.size());

    let mut dirty_values = ("REJECT").to_string();
    let mut update_op =
        child.update_matching_filter("id:=child-1", r#"{"parent_id":"parent-2"}"#, &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(1, update_op.get()["num_updated"].i());

    child_doc = child.get("child-1").get();
    assert_eq!("parent-2", child_doc["parent_id"].s());
    assert_eq!(parent_2_seq_id_op.get() as i64, child_doc["parent_id_sequence_id"].i());

    let mut apply_op = parent.apply_staged_async_reference_updates(&child, &child_collection_name, &mut staged_updates);
    assert!(apply_op.ok(), "{}", apply_op.error());

    child_doc = child.get("child-1").get();
    assert_eq!("parent-2", child_doc["parent_id"].s());
    assert_eq!(parent_2_seq_id_op.get() as i64, child_doc["parent_id_sequence_id"].i());
}

#[test]
fn StagedAsyncReferenceBackfillDoesNotOverwriteReferenceArrayUpdateBetweenStageAndApply() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_collection_name: &str = "staged_backfill_reference_array_update_parent";
    let child_collection_name: &str = "staged_backfill_reference_array_update_child";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent = collection_create_op.get();

    let mut add_op = parent.add(r#"{"id":"author-1","name":"Author One"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = parent.add(r#"{"id":"author-2","name":"Author Two"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut author_1_seq_id_op = parent.doc_id_to_seq_id("author-1");
    assert!(author_1_seq_id_op.ok(), "{}", author_1_seq_id_op.error());
    let mut author_2_seq_id_op = parent.doc_id_to_seq_id("author-2");
    assert!(author_2_seq_id_op.ok(), "{}", author_2_seq_id_op.error());

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "author_ids", "type": "string[]", "reference": "staged_backfill_reference_array_update_parent.id", "async_reference": true},
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    add_op = child.add(r#"{"id":"book-1","author_ids":["author-1"],"title":"Before stage"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut child_doc = child.get("book-1").get();
    assert_eq!(1 as usize, child_doc["author_ids_sequence_id"].size());
    assert_eq!(author_1_seq_id_op.get() as i64, child_doc["author_ids_sequence_id"][0].i());

    let mut staged_updates = StagedUpdates::default();
    let mut stage_op = parent.stage_async_reference_helper_backfill("id", &child, "author_ids", &mut staged_updates);
    assert!(stage_op.ok(), "{}", stage_op.error());
    assert_eq!(1 as usize, staged_updates.size());

    let mut dirty_values = ("REJECT").to_string();
    let mut update_op =
        child.update_matching_filter("id:=book-1", r#"{"author_ids":["author-2"]}"#, &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(1, update_op.get()["num_updated"].i());

    child_doc = child.get("book-1").get();
    assert_eq!(1 as usize, child_doc["author_ids"].size());
    assert_eq!("author-2", child_doc["author_ids"][0].s());
    assert_eq!(1 as usize, child_doc["author_ids_sequence_id"].size());
    assert_eq!(author_2_seq_id_op.get() as i64, child_doc["author_ids_sequence_id"][0].i());

    let mut apply_op = parent.apply_staged_async_reference_updates(&child, &child_collection_name, &mut staged_updates);
    assert!(apply_op.ok(), "{}", apply_op.error());

    child_doc = child.get("book-1").get();
    assert_eq!(1 as usize, child_doc["author_ids"].size());
    assert_eq!("author-2", child_doc["author_ids"][0].s());
    assert_eq!(1 as usize, child_doc["author_ids_sequence_id"].size());
    assert_eq!(author_2_seq_id_op.get() as i64, child_doc["author_ids_sequence_id"][0].i());
}

#[test]
fn CreateTimeAsyncBackfillRetainsReferencingCollectionUntilApply() {
    let env = Env::new();
    let parent_collection_name = "create_time_backfill_parent";
    let child_collection_name = "create_time_backfill_child";
    let schema_json = parse(
        r#"{"name": "create_time_backfill_child", "fields": [
        {"name": "parent_id", "type": "string", "reference": "create_time_backfill_parent.id", "async_reference": true}]}"#,
    );
    let collection_create_op = env.create_collection_json(schema_json);
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let child = collection_create_op.get();
    let add_op = child.add(r#"{"id":"child-1","parent_id":"parent-1"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let child_doc = child.get("child-1").get();
    assert_eq!(Join::reference_helper_sentinel_value, child_doc["parent_id_sequence_id"]);

    let child_weak = std::sync::Arc::downgrade(&child.c);
    drop(child);

    let future_collection_id = env.get_next_collection_id();
    let future_parent_seq_id_key =
        format!("{}_{}_{}", future_collection_id, Collection::SEQ_ID_PREFIX, serialize_uint32_t(0));
    assert!(env.store_insert(&future_parent_seq_id_key, r#"{"id":"parent-1","name":"Parent One"}"#));

    let hook_ran = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (ran, mgr) = (hook_ran.clone(), env.mgr.clone());
    *ts_engine::async_backfill::BEFORE_APPLY.lock().unwrap() = Some(std::sync::Arc::new(move |names: &[String]| {
        if !names.iter().any(|n| n == "create_time_backfill_child")
            || ran.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            return Ok(());
        }
        mgr.drop_collection("create_time_backfill_child")?;
        if child_weak.strong_count() == 0 {
            return Err(ts_schema::ApiError::new(
                500,
                "Staged async reference backfill did not retain the referencing collection.",
            ));
        }
        Ok(())
    }));
    struct ResetHook;
    impl Drop for ResetHook {
        fn drop(&mut self) {
            *ts_engine::async_backfill::BEFORE_APPLY.lock().unwrap() = None;
        }
    }
    let _reset = ResetHook;

    let collection_create_op = env.create_collection_json(
        json!({"name": parent_collection_name, "fields": [{"name": "name", "type": "string"}]}),
    );
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    assert!(hook_ran.load(std::sync::atomic::Ordering::SeqCst));
    assert!(env.get_collection(child_collection_name).is_none());
}

#[test]
fn AsyncRefFieldExistingAliasReferenceResolvesWhenTargetCollectionIsCreated() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "bookings_existing_alias";
    let parent_collection_name: &str = "production.bookings_existing_alias";
    let child_collection_name: &str = "production.booking_payments_existing_alias";

    let mut symlink_op = env.upsert_symlink(&parent_alias_name, &parent_collection_name);
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "bookingId", "type": "string", "facet": true, "sort": true,
                     "reference": "bookings_existing_alias.id", "async_reference": true},
                    {"name": "amount", "type": "int32", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut booking_payments = collection_create_op.get();

    let mut add_op = booking_payments.add(r#"{"id":"payment-1","bookingId":"booking-11","amount":100}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut child_doc = booking_payments.get("payment-1").get();
    assert_eq!("bookingId_sequence_id", child_doc[".ref"][0]);
    assert_eq!(Join::reference_helper_sentinel_value, child_doc["bookingId_sequence_id"]);

    let mut referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_collection_name));
    assert_eq!("bookingId", referenced_ins[&*parent_alias_name][&*child_collection_name].field);

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "tenant", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut bookings = collection_create_op.get();

    let mut async_refs = bookings.get_async_referenced_ins();
    assert_eq!(1 as usize, async_refs.size());
    assert_eq!(1, async_refs.count("id"));
    assert_eq!(1, async_refs["id"].count(reference_pair_t(child_collection_name, "bookingId")));

    let mut ref_fields = booking_payments.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_collection_name, ref_fields.begin().second.collection);
    assert_eq!("id", ref_fields.begin().second.field);
    assert_eq!("id", ref_fields.begin().second.referenced_field.name);

    add_op = bookings.add(r#"{"id":"booking-11","tenant":"prod"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut booking_seq_id_op = bookings.doc_id_to_seq_id("booking-11");
    assert!(booking_seq_id_op.ok(), "{}", booking_seq_id_op.error());

    child_doc = booking_payments.get("payment-1").get();
    assert_eq!(booking_seq_id_op.get() as i64, child_doc["bookingId_sequence_id"]);

    let mut req_params = params(&[
        (&*("collection"), &*(child_collection_name)),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("bookingId")),
        (&*("filter_by"), &*("$bookings_existing_alias(tenant:=`prod`)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("payment-1", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("booking-11", res_obj["hits"][0]["document"]["bookingId"].s());
}

#[test]
fn AsyncRefFieldAliasCreatedBeforeTargetHydratesReferencedFieldOnRestart() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "parent_alias_before_target";
    let parent_collection_name: &str = "parent_created_after_alias";
    let child_collection_name: &str = "child_referencing_alias_before_target";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "reference": "parent_alias_before_target.product_code", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    let mut symlink_op = env.upsert_symlink(&parent_alias_name, &parent_collection_name);
    assert!(symlink_op.ok(), "{}", symlink_op.error());

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent = collection_create_op.get();

    let mut add_op = parent.add(r#"{"id":"p-11","product_code":"p-11"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut parent_seq_id_op = parent.doc_id_to_seq_id("p-11");
    assert!(parent_seq_id_op.ok(), "{}", parent_seq_id_op.error());

    add_op = child.add(r#"{"id":"c-1","product_code":"p-11","note":"before restart"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut child_doc = child.get("c-1").get();
    assert_eq!(parent_seq_id_op.get() as i64, child_doc["product_code_sequence_id"]);

    drop(collection_create_op);
    drop(child);
    drop(parent);
    env.restart();

    let mut parent_coll = env.get_collection(parent_collection_name);
    assert!(parent_coll.is_some());
    let mut parent_coll = parent_coll.unwrap();
    let mut async_refs = parent_coll.get_async_referenced_ins();
    assert_eq!(1 as usize, async_refs.size());
    assert_eq!(1, async_refs.count("product_code"));
    assert_eq!(1, async_refs["product_code"].count(reference_pair_t(child_collection_name, "product_code")));

    let mut child_coll = env.get_collection(child_collection_name);
    assert!(child_coll.is_some());
    let mut child_coll = child_coll.unwrap();
    let mut ref_fields = child_coll.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_collection_name, ref_fields.begin().second.collection);
    assert_eq!("product_code", ref_fields.begin().second.field);
    assert_eq!("product_code", ref_fields.begin().second.referenced_field.name);

    add_op = child_coll.add(r#"{"id":"c-2","product_code":"p-11","note":"after restart"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    child_doc = child_coll.get("c-2").get();
    assert_eq!(parent_seq_id_op.get() as i64, child_doc["product_code_sequence_id"]);

    let mut req_params = params(&[
        (&*("collection"), &*(child_collection_name)),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_code")),
        (&*("filter_by"), &*("$parent_alias_before_target(product_code:=`p-11`)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
}

#[test]
fn FailedAliasSwapKeepsAsyncReferenceTargetAfterRestart() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "parent_alias_failed_swap_restart";
    let parent_v1_collection_name: &str = "parent_v1_failed_swap_restart";
    let parent_bad_collection_name: &str = "parent_bad_failed_swap_restart";
    let child_collection_name: &str = "child_failed_swap_restart";

    let mut schema_json = parse(
        r#"{
        "fields": [
            {"name": "code", "type": "string", "facet": true}
        ]
    }"#,
    );
    schema_json["name"] = json!(parent_v1_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent_v1 = collection_create_op.get();

    let mut upsert_op = env.upsert_symlink(&parent_alias_name, &parent_v1_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    schema_json = parse(
        r#"{
        "fields": [
            {"name": "parent_code", "type": "string", "reference": "parent_alias_failed_swap_restart.code",
             "async_reference": true}
        ]
    }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    let mut add_op = parent_v1.add(r#"{"id":"p-1","code":"ok"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut parent_seq_id_op = parent_v1.doc_id_to_seq_id("p-1");
    assert!(parent_seq_id_op.ok(), "{}", parent_seq_id_op.error());

    add_op = child.add(r#"{"id":"c-1","parent_code":"ok"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut child_doc = child.get("c-1").get();
    assert_eq!(parent_seq_id_op.get() as i64, child_doc["parent_code_sequence_id"]);

    schema_json = parse(
        r#"{
        "fields": [
            {"name": "other", "type": "string"}
        ]
    }"#,
    );
    schema_json["name"] = json!(parent_bad_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    upsert_op = env.upsert_symlink(&parent_alias_name, &parent_bad_collection_name);
    assert!(!upsert_op.ok());
    assert_eq!(
        format!("{}{}{}", "Referenced field `code` not found in the collection `", parent_bad_collection_name, "`."),
        upsert_op.error()
    );

    drop(collection_create_op);
    drop(parent_v1);
    drop(child);
    env.restart();

    let mut alias_op = env.resolve_symlink(parent_alias_name);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(parent_v1_collection_name, alias_op.get());

    let mut child_coll = env.get_collection(child_collection_name);
    assert!(child_coll.is_some());
    let mut child_coll = child_coll.unwrap();
    child_doc = child_coll.get("c-1").get();
    assert_eq!(parent_seq_id_op.get() as i64, child_doc["parent_code_sequence_id"]);

    let mut req_params = params(&[
        (&*("collection"), &*(child_collection_name)),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("parent_code")),
        (&*("filter_by"), &*(format!("{}{}{}", "$", parent_alias_name, "(code:=`ok`)"))),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, parse(&json_res)["found"].i());
}

#[test]
fn FailedSymlinkUpsertBackfillPropagatesFilterValueErrors() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_v1_name: &str = "parent_alias_v1_invalid_filter_value";
    let parent_v1_collection_name: &str = "parent_v1_invalid_filter_values";
    let child_collection_name: &str = "child_referencing_parent_alias_v1_invalid_filter_value";
    let mut reference_value = ("`p-11` && (").to_string();

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "reference": "parent_alias_v1_invalid_filter_value.product_code", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_v1_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent_v1 = collection_create_op.get();

    let mut parent_doc = json!({});
    parent_doc["id"] = json!("p-v1");
    parent_doc["product_code"] = json!(reference_value);
    let mut add_op = parent_v1.add(parent_doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut child_doc = json!({});
    child_doc["id"] = json!("c-1");
    child_doc["product_code"] = json!(reference_value);
    child_doc["note"] = json!("x");
    add_op = child.add(child_doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut upsert_op = env.upsert_symlink(&parent_alias_v1_name, &parent_v1_collection_name);
    assert!(!upsert_op.ok());
    assert_eq!(
        format!(
            "{}{}{}{}{}",
            "Error while updating async reference field `product_code` of collection `",
            child_collection_name,
            "`: Filter value `",
            reference_value,
            "` cannot be parsed."
        ),
        upsert_op.error()
    );
    assert!(!env.resolve_symlink(parent_alias_v1_name).ok());
    assert!(!env.store_contains(CollectionManager::get_symlink_key(parent_alias_v1_name)));

    let mut ref_fields = child.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_alias_v1_name, ref_fields.begin().second.collection);

    child_doc = child.get("c-1").get();
    assert_eq!(Join::reference_helper_sentinel_value, child_doc["product_code_sequence_id"]);
}

#[test]
fn FailedSymlinkUpsertMissingReferencedFieldPreservesDeferredReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "parent_alias_missing_code";
    let invalid_parent_collection_name: &str = "parent_without_code";
    let valid_parent_collection_name: &str = "parent_with_code";
    let child_collection_name: &str = "child_referencing_parent_alias_missing_code";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "code", "type": "string", "reference": "parent_alias_missing_code.code"},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    let mut referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_collection_name));
    assert_eq!("code", referenced_ins[&*parent_alias_name][&*child_collection_name].field);
    assert_eq!("code", referenced_ins[&*parent_alias_name][&*child_collection_name].referenced_field_name);

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "name", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(invalid_parent_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut upsert_op = env.upsert_symlink(&parent_alias_name, &invalid_parent_collection_name);
    assert!(!upsert_op.ok());
    assert_eq!("Referenced field `code` not found in the collection `parent_without_code`.", upsert_op.error());
    assert!(!env.resolve_symlink(parent_alias_name).ok());
    assert!(!env.store_contains(CollectionManager::get_symlink_key(parent_alias_name)));

    referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(0, referenced_ins.count(invalid_parent_collection_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_collection_name));
    assert_eq!("code", referenced_ins[&*parent_alias_name][&*child_collection_name].field);

    let mut ref_fields = child.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_alias_name, ref_fields.begin().second.collection);
    assert!(ref_fields.begin().second.referenced_field.name.empty());

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "code", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(valid_parent_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut valid_parent = collection_create_op.get();

    upsert_op = env.upsert_symlink(&parent_alias_name, &valid_parent_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    referenced_ins = env._get_referenced_ins();
    assert_eq!(0, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins.count(valid_parent_collection_name));
    assert_eq!(1, referenced_ins[&*valid_parent_collection_name].count(child_collection_name));

    ref_fields = child.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(valid_parent_collection_name, ref_fields.begin().second.collection);
    assert_eq!("code", ref_fields.begin().second.referenced_field.name);

    let mut add_op = valid_parent.add(r#"{"id":"p-11","code":"p-11"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = child.add(r#"{"id":"c-1","code":"p-11","note":"ok"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
}

#[test]
fn FailedSymlinkUpsertBackfillPreservesDeferredReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "parent_alias";
    let parent_v1_collection_name: &str = "parent_v1_duplicate_codes";
    let parent_v2_collection_name: &str = "parent_v2_unique_codes";
    let child_collection_name: &str = "child_referencing_parent_alias";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "reference": "parent_alias.product_code", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(child_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut child = collection_create_op.get();

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_v1_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent_v1 = collection_create_op.get();

    let mut add_op = parent_v1.add(r#"{"id":"p-v1-1","product_code":"p-11"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = parent_v1.add(r#"{"id":"p-v1-2","product_code":"p-11"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    add_op = child.add(r#"{"id":"c-1","product_code":"p-11","note":"x"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut child_doc = child.get("c-1").get();
    assert_eq!("product_code_sequence_id", child_doc[".ref"][0]);
    assert_eq!(Join::reference_helper_sentinel_value, child_doc["product_code_sequence_id"]);

    let mut upsert_op = env.upsert_symlink(&parent_alias_name, &parent_v1_collection_name);
    assert!(!upsert_op.ok());
    assert_eq!(
        format!(
            "{}{}{}{}{}",
            "Error while updating async reference field `product_code` of collection `",
            child_collection_name,
            "`: The value `p-11` of the field `product_code` is not unique in `",
            parent_v1_collection_name,
            "` collection."
        ),
        upsert_op.error()
    );
    assert!(!env.resolve_symlink(parent_alias_name).ok());
    assert!(!env.store_contains(CollectionManager::get_symlink_key(parent_alias_name)));

    let mut referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_collection_name));
    assert_eq!("product_code", referenced_ins[&*parent_alias_name][&*child_collection_name].field);

    let mut ref_fields = child.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_alias_name, ref_fields.begin().second.collection);
    assert_eq!(0 as usize, parent_v1.get_async_referenced_ins().size());

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "product_code", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_v2_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut parent_v2 = collection_create_op.get();

    add_op = parent_v2.add(r#"{"id":"p-v2","product_code":"p-11"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut parent_v2_seq_id_op = parent_v2.doc_id_to_seq_id("p-v2");
    assert!(parent_v2_seq_id_op.ok(), "{}", parent_v2_seq_id_op.error());

    upsert_op = env.upsert_symlink(&parent_alias_name, &parent_v2_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    ref_fields = child.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_v2_collection_name, ref_fields.begin().second.collection);

    child_doc = child.get("c-1").get();
    assert_eq!(parent_v2_seq_id_op.get() as i64, child_doc["product_code_sequence_id"]);
    assert_eq!(0, env._get_referenced_ins().count(parent_alias_name));
}

#[test]
fn FailedSymlinkUpsertPreservesDeferredReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_v1_name: &str = "parent_alias_v1";
    let parent_v1_collection_name: &str = "parent_v1";
    let child_collection_name: &str = "child_referencing_parent_v1_alias";

    let mut child_schema = json!({});
    child_schema["name"] = json!(child_collection_name);
    child_schema["fields"] = json!(
        json!([{"name": "parent_id", "type": "string", "reference": format!("{}{}", parent_alias_v1_name, ".id"), "async_reference": true}])
    );

    let mut create_op = env.create_collection_json(child_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_v1_name));
    assert_eq!(1, referenced_ins[&*parent_alias_v1_name].count(child_collection_name));
    assert_eq!("parent_id", referenced_ins[&*parent_alias_v1_name][&*child_collection_name].field);

    let mut parent_v1_schema = json!({});
    parent_v1_schema["name"] = json!(parent_v1_collection_name);
    parent_v1_schema["fields"] = json!(
        json!([{"name": "child_id", "type": "string", "reference": format!("{}{}", child_collection_name, ".id")}])
    );

    create_op = env.create_collection_json(parent_v1_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut upsert_op = env.upsert_symlink(&parent_alias_v1_name, &parent_v1_collection_name);
    assert!(!upsert_op.ok());
    assert_eq!(
        format!(
            "{}{}{}{}{}",
            "Collections having reference to each other are not allowed. `",
            child_collection_name,
            "` collection is referenced by `",
            parent_v1_collection_name,
            "` collection's `child_id` field."
        ),
        upsert_op.error()
    );
    assert!(!env.resolve_symlink(parent_alias_v1_name).ok());
    assert!(!env.store_contains(CollectionManager::get_symlink_key(parent_alias_v1_name)));

    referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_v1_name));
    assert_eq!(1, referenced_ins[&*parent_alias_v1_name].count(child_collection_name));
    assert_eq!("parent_id", referenced_ins[&*parent_alias_v1_name][&*child_collection_name].field);

    let parent_alias_name: &str = "parent_alias";
    let parent_alias_v1_collection_name: &str = "parent_alias_v1_collection";
    let parent_alias_v2_collection_name: &str = "parent_alias_v2_collection";
    let child_for_parent_alias_name: &str = "child_referencing_parent_alias";

    upsert_op = env.upsert_symlink(&parent_alias_name, &parent_alias_v1_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut alias_op = env.resolve_symlink(parent_alias_name);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(parent_alias_v1_collection_name, alias_op.get());

    let mut persisted_parent_alias_collection_name = String::new();
    assert_eq!(
        StoreStatus::FOUND,
        env.store_get(
            CollectionManager::get_symlink_key(parent_alias_name),
            &mut persisted_parent_alias_collection_name
        )
    );
    assert_eq!(parent_alias_v1_collection_name, persisted_parent_alias_collection_name);

    let mut child_for_parent_alias_schema = json!({});
    child_for_parent_alias_schema["name"] = json!(child_for_parent_alias_name);
    child_for_parent_alias_schema["fields"] = json!(
        json!([{"name": "parent_id", "type": "string", "reference": format!("{}{}", parent_alias_name, ".id"), "async_reference": true}])
    );

    create_op = env.create_collection_json(child_for_parent_alias_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_for_parent_alias_name));
    assert_eq!("parent_id", referenced_ins[&*parent_alias_name][&*child_for_parent_alias_name].field);

    let mut parent_alias_v2_schema = json!({});
    parent_alias_v2_schema["name"] = json!(parent_alias_v2_collection_name);
    parent_alias_v2_schema["fields"] = json!(
        json!([{"name": "child_id", "type": "string", "reference": format!("{}{}", child_for_parent_alias_name, ".id")}])
    );

    create_op = env.create_collection_json(parent_alias_v2_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    upsert_op = env.upsert_symlink(&parent_alias_name, &parent_alias_v2_collection_name);
    assert!(!upsert_op.ok());
    assert_eq!(
        format!(
            "{}{}{}{}{}",
            "Collections having reference to each other are not allowed. `",
            child_for_parent_alias_name,
            "` collection is referenced by `",
            parent_alias_v2_collection_name,
            "` collection's `child_id` field."
        ),
        upsert_op.error()
    );

    alias_op = env.resolve_symlink(parent_alias_name);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(parent_alias_v1_collection_name, alias_op.get());
    assert_eq!(
        StoreStatus::FOUND,
        env.store_get(
            CollectionManager::get_symlink_key(parent_alias_name),
            &mut persisted_parent_alias_collection_name
        )
    );
    assert_eq!(parent_alias_v1_collection_name, persisted_parent_alias_collection_name);

    referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_for_parent_alias_name));
    assert_eq!("parent_id", referenced_ins[&*parent_alias_name][&*child_for_parent_alias_name].field);
}

#[test]
fn FailedTargetCollectionCreateForExistingAliasRollsBack() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "parent_alias_existing_target";
    let parent_collection_name: &str = "parent_collection_existing_target";
    let child_collection_name: &str = "child_referencing_existing_alias";

    let mut upsert_op = env.upsert_symlink(&parent_alias_name, &parent_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut child_schema = json!({});
    child_schema["name"] = json!(child_collection_name);
    child_schema["fields"] = json!(
        json!([{"name": "parent_id", "type": "string", "reference": format!("{}{}", parent_alias_name, ".id"), "async_reference": true}])
    );

    let mut create_op = env.create_collection_json(child_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_collection_name));
    assert_eq!("parent_id", referenced_ins[&*parent_alias_name][&*child_collection_name].field);

    let mut invalid_parent_schema = json!({});
    invalid_parent_schema["name"] = json!(parent_collection_name);
    invalid_parent_schema["fields"] = json!(
        json!([{"name": "child_id", "type": "string", "reference": format!("{}{}", child_collection_name, ".id")}])
    );

    create_op = env.create_collection_json(invalid_parent_schema.clone());
    assert!(!create_op.ok());
    assert_eq!(
        format!(
            "{}{}{}{}{}",
            "Collections having reference to each other are not allowed. `",
            child_collection_name,
            "` collection is referenced by `",
            parent_collection_name,
            "` collection's `child_id` field."
        ),
        create_op.error()
    );

    assert!(env.get_collection(parent_collection_name).is_none());
    assert!(env.get_collection(parent_alias_name).is_none());
    assert!(!env.store_contains(Collection::get_meta_key(parent_collection_name)));
    assert!(!env.store_contains(Collection::get_next_seq_id_key(parent_collection_name)));

    referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_collection_name));
    assert_eq!("parent_id", referenced_ins[&*parent_alias_name][&*child_collection_name].field);

    let mut valid_parent_schema = json!({});
    valid_parent_schema["name"] = json!(parent_collection_name);
    valid_parent_schema["fields"] = json!(json!([{"name": "tenant", "type": "string", "facet": true}]));

    create_op = env.create_collection_json(valid_parent_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut parent = create_op.get();

    let mut async_refs = parent.get_async_referenced_ins();
    assert_eq!(1 as usize, async_refs.size());
    assert_eq!(1, async_refs.count("id"));
    assert_eq!(1, async_refs["id"].count(reference_pair_t(child_collection_name, "parent_id")));

    let mut child = env.get_collection(child_collection_name);
    assert!(child.is_some());
    let mut child = child.unwrap();
    let mut ref_fields = child.get_reference_fields();
    assert_eq!(1 as usize, ref_fields.size());
    assert_eq!(parent_collection_name, ref_fields.begin().second.collection);
}

#[test]
fn FailedTargetCollectionCreateRollsBackDirectAsyncBackfillAndMetadata() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let parent_alias_name: &str = "parent_alias_create_rollback_missing_field";
    let parent_collection_name: &str = "parent_collection_create_rollback";
    let direct_child_collection_name: &str = "child_direct_referencing_create_rollback_parent";
    let alias_child_collection_name: &str = "child_alias_referencing_create_rollback_parent";

    let mut schema_json = parse(
        r#"{
                "fields": [
                    {"name": "parent_id", "type": "string", "reference": "parent_collection_create_rollback.id", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(direct_child_collection_name);
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut direct_child = collection_create_op.get();

    let mut add_op = direct_child.add(r#"{"id":"direct-child-1","parent_id":"parent-1","note":"direct"}"#);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut direct_child_doc = direct_child.get("direct-child-1").get();
    assert_eq!("parent_id_sequence_id", direct_child_doc[".ref"][0]);
    assert_eq!(Join::reference_helper_sentinel_value, direct_child_doc["parent_id_sequence_id"]);

    let mut direct_ref_fields = direct_child.get_reference_fields();
    assert_eq!(1 as usize, direct_ref_fields.size());
    assert_eq!(parent_collection_name, direct_ref_fields.begin().second.collection);
    assert!(direct_ref_fields.begin().second.referenced_field.name.empty());

    let mut upsert_op = env.upsert_symlink(&parent_alias_name, &parent_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "missing_code", "type": "string", "reference": "parent_alias_create_rollback_missing_field.missing_code", "async_reference": true},
                    {"name": "note", "type": "string"}
                ]
            }"#,
    );
    schema_json["name"] = json!(alias_child_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut alias_child = collection_create_op.get();

    let mut referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_collection_name));
    assert_eq!(1, referenced_ins[&*parent_collection_name].count(direct_child_collection_name));
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(alias_child_collection_name));

    let mut future_collection_id = env.get_next_collection_id();
    let mut future_parent_seq_id = 0;
    let future_parent_seq_id_key = format!(
        "{}{}{}{}{}",
        (future_collection_id).to_string(),
        "_",
        Collection::SEQ_ID_PREFIX,
        "_",
        serialize_uint32_t(future_parent_seq_id)
    );
    assert!(env.store_insert(&future_parent_seq_id_key, r#"{"id":"parent-1","name":"Parent One"}"#));

    schema_json = parse(
        r#"{
                "fields": [
                    {"name": "name", "type": "string", "facet": true}
                ]
            }"#,
    );
    schema_json["name"] = json!(parent_collection_name);
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!(
        format!(
            "{}{}{}",
            "Referenced field `missing_code` not found in the collection `", parent_collection_name, "`."
        ),
        collection_create_op.error()
    );

    assert!(env.get_collection(parent_collection_name).is_none());
    assert!(env.get_collection(parent_alias_name).is_none());
    assert!(!env.store_contains(Collection::get_meta_key(parent_collection_name)));
    assert!(!env.store_contains(Collection::get_next_seq_id_key(parent_collection_name)));
    assert!(!env.store_contains(&future_parent_seq_id_key));

    referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(parent_collection_name));
    assert_eq!(1, referenced_ins[&*parent_collection_name].count(direct_child_collection_name));
    assert_eq!(1, referenced_ins.count(parent_alias_name));
    assert_eq!(1, referenced_ins[&*parent_alias_name].count(alias_child_collection_name));

    direct_ref_fields = direct_child.get_reference_fields();
    assert_eq!(1 as usize, direct_ref_fields.size());
    assert_eq!(parent_collection_name, direct_ref_fields.begin().second.collection);
    assert!(direct_ref_fields.begin().second.referenced_field.name.empty());

    direct_child_doc = direct_child.get("direct-child-1").get();
    assert_eq!(Join::reference_helper_sentinel_value, direct_child_doc["parent_id_sequence_id"]);

    let mut alias_ref_fields = alias_child.get_reference_fields();
    assert_eq!(1 as usize, alias_ref_fields.size());
    assert_eq!(parent_alias_name, alias_ref_fields.begin().second.collection);
    assert!(alias_ref_fields.begin().second.referenced_field.name.empty());
}

#[test]
fn AsyncRefFieldAliasReferenceWithoutPersistedReferencedIns() {
    let mut env = Env::new();
    {
        let collection_create_op = env.create_collection_json(parse(
            r#"{"name": "production.bookings",
            "fields": [{"name": "x", "type": "string", "facet": true}]}"#,
        ));
        assert!(collection_create_op.ok());
        let bookings = collection_create_op.get();
        assert!(env.upsert_symlink("bookings", "production.bookings").ok());
        let collection_create_op = env.create_collection_json(parse(r#"{"name": "production.booking-payments",
            "fields": [
                {"name": "bookingId", "type": "string", "facet": true, "sort": true, "reference": "bookings.id", "async_reference": true},
                {"name": "amount", "type": "int32", "facet": true}
            ]}"#));
        assert!(collection_create_op.ok());
        let booking_payments = collection_create_op.get();
        let add_op = bookings.add(r#"{"id":"booking-11","x":"11"}"#);
        assert!(add_op.ok(), "{}", add_op.error());
        let add_op = booking_payments.add(r#"{"id":"payment-1","bookingId":"booking-11","amount":100}"#);
        assert!(add_op.ok(), "{}", add_op.error());
    }
    let run_join_query = |env: &Env, stage: &str| {
        let mut req_params = params(&[
            ("collection", "production.booking-payments"),
            ("q", "*"),
            ("query_by", "bookingId"),
            ("filter_by", "$bookings(x:=`11`)"),
        ]);
        let mut json_res = String::new();
        let search_op = env.do_search_into(&mut req_params, &json!({}), &mut json_res);
        assert!(search_op.ok(), "{stage}: {}", search_op.error());
        let res_obj = parse(&json_res);
        assert_eq!(1, res_obj["found"].i(), "{stage}: {json_res}");
        assert_eq!(1, res_obj["hits"].size(), "{stage}: {json_res}");
        assert_eq!("payment-1", res_obj["hits"][0]["document"]["id"].s());
    };
    run_join_query(&env, "before restart");

    // Removing "$REFERENCED_INS" key from the store to emulate previous versions.
    assert!(env.store_contains(CollectionManager::REFERENCED_INS));
    assert!(env.store_remove(CollectionManager::REFERENCED_INS));
    assert!(!env.store_contains(CollectionManager::REFERENCED_INS));

    env.restart();

    // "$REFERENCED_INS" should be populated and persisted again.
    assert!(env.store_contains(CollectionManager::REFERENCED_INS));

    let referenced_in_op = env.is_referenced_in_with_lock("production.bookings", "production.booking-payments");
    assert!(referenced_in_op.ok(), "{}", referenced_in_op.error());
    let referenced_in = referenced_in_op.get();
    assert_eq!("bookingId", referenced_in.field);
    assert_eq!("id", referenced_in.referenced_field_name);
    assert!(referenced_in.is_async);

    let reloaded_bookings = env.get_collection("production.bookings");
    assert!(reloaded_bookings.is_some());
    let async_refs = reloaded_bookings.unwrap().get_async_referenced_ins();
    assert_eq!(1, async_refs.len());
    assert_eq!(1, async_refs.count("id"));
    assert_eq!(0, async_refs.count(""));
    assert_eq!(1, async_refs["id"].count(reference_pair_t("production.booking-payments", "bookingId")));

    run_join_query(&env, "after restart without $REFERENCED_INS key in store");
}

#[test]
fn APIKeyJoinFieldPolicy() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut cities_schema = parse(
        r#"{
        "name": "policy_cities",
        "fields": [
            {"name": "label", "type": "string", "sort": true},
            {"name": "secret_code", "type": "string", "sort": true}
        ]
    }"#,
    );
    let mut create_op = env.create_collection_json(cities_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(create_op.get().add(r#"{"id":"city-1","label":"New York","secret_code":"hidden"}"#).ok());

    let mut authors_schema = parse(
        r#"{
        "name": "policy_authors",
        "fields": [
            {"name": "name", "type": "string", "facet": true, "sort": true},
            {"name": "country", "type": "string", "facet": true},
            {"name": "private_notes", "type": "string", "facet": true, "sort": true},
            {"name": "salary", "type": "int32", "facet": true, "sort": true},
            {"name": "_salary", "type": "int32", "sort": true},
            {"name": "secret_embedding", "type": "float[]", "num_dim": 2},
            {"name": "foo_internal", "type": "string"},
            {"name": "foobar_visible", "type": "string"},
            {"name": "public_name", "type": "string"},
            {"name": "secret_tag", "type": "string"},
            {"name": "secret_payload", "type": "string", "index": false},
            {"name": "city_id", "type": "string", "reference": "policy_cities.id"}
        ]
    }"#,
    );
    create_op = env.create_collection_json(authors_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(create_op.get().add(r#"{"id":"author-1","name":"Alice","country":"US","private_notes":"secret","salary":100000,"_salary":100000,"secret_embedding":[0.1,0.2],"foo_internal":"not requested","foobar_visible":"requested","public_name":"public","public_secret":"undeclared stored only","secret_tag":"classified","secret_payload":"stored only","city_id":"city-1"}"#).ok());
    assert!(env.upsert_symlink("policy_authors_alias_a", "policy_authors").ok());
    assert!(env.upsert_symlink("policy_authors_alias_b", "policy_authors").ok());

    let mut books_schema = parse(
        r#"{
        "name": "policy_books",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "author_id", "type": "string", "reference": "policy_authors.id"}
        ]
    }"#,
    );
    create_op = env.create_collection_json(books_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(create_op.get().add(r#"{"id":"book-1","title":"One","author_id":"author-1"}"#).ok());

    let mut now_ts = now_micros_i64();
    let mut policy = parse(
        r#"{
        "policy_authors": {
            "allowed_fields": ["name", "country"],
            "denied_fields": ["country", "private_notes"]
        },
        "policy_cities": {
            "allowed_fields": ["label"],
            "denied_fields": ["secret_code"]
        }
    }"#,
    );
    let mut embedded_params = json!({"__typesense_join_policy": policy});
    let mut json_res = String::new();

    let mut req_params = params(&[
        (&*("collection"), &*("policy_books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$policy_authors(name:=Alice)")),
    ]);

    let mut unrestricted_embedded_params = json!({});
    let mut search_op = env.do_search_into(&mut req_params, &unrestricted_embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&json_res);
    assert_eq!("stored only", result["hits"][0]["document"]["policy_authors"]["secret_payload"]);
    assert_eq!("undeclared stored only", result["hits"][0]["document"]["policy_authors"]["public_secret"]);

    req_params.insert(("exclude_fields").to_string(), ("$policy_authors(public*)").into());
    search_op = env.do_search_into(&mut req_params, &unrestricted_embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(0, result["hits"][0]["document"]["policy_authors"].count("public_name"));
    assert_eq!("undeclared stored only", result["hits"][0]["document"]["policy_authors"]["public_secret"]);
    req_params.erase("exclude_fields");

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1, result["found"]);
    assert_eq!(1 as usize, result["hits"][0]["document"]["policy_authors"].size());
    assert_eq!("Alice", result["hits"][0]["document"]["policy_authors"]["name"]);

    req_params.insert(("filter_by").to_string(), ("id:[book-1, missing] && $policy_authors(name:=Alice)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1, result["found"]);
    assert_eq!("book-1", result["hits"][0]["document"]["id"]);

    req_params.insert(("filter_by").to_string(), ("$policy_authors(id:[author-1, missing])").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!("Field `id` of joined collection `policy_authors` is not allowed by this API key.", search_op.error());
    req_params.insert(("filter_by").to_string(), ("$policy_authors(name:=Alice)").into());

    embedded_params["__typesense_join_policy"] = json!(
        json!({"policy_authors_alias_a": {"allowed_fields": ["name"]}, "policy_authors_alias_b": {"allowed_fields": ["private_notes"]}})
    );
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!("Conflicting join policies are configured for collection `policy_authors`.", search_op.error());

    embedded_params["__typesense_join_policy"] = json!(
        json!({"policy_authors_alias_a": {"allowed_fields": ["country", "name", "name"]}, "policy_authors_alias_b": {"allowed_fields": ["name", "country"], "denied_fields": json!([])}})
    );
    req_params.insert(("filter_by").to_string(), ("$policy_authors_alias_a(name:=Alice)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    req_params.insert(("filter_by").to_string(), ("$policy_authors_alias_b(name:=Alice)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    embedded_params["__typesense_join_policy"] =
        json!(json!({"policy_authors_alias_a": json!({}), "policy_authors_alias_b": {"allowed_fields": ["*"]}}));
    req_params.insert(("filter_by").to_string(), ("$policy_authors_alias_a(name:=Alice)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    embedded_params["__typesense_join_policy"] = json!(policy.clone());
    req_params.insert(("filter_by").to_string(), ("$policy_authors(name:=Alice)").into());

    let mut broader_wildcard_policy = policy.clone();
    broader_wildcard_policy["policy_authors"]["allowed_fields"] = json!(json!(["name", "foo*"]));
    embedded_params["__typesense_join_policy"] = json!(broader_wildcard_policy);
    req_params.insert(("include_fields").to_string(), ("$policy_authors(foobar*)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"][0]["document"]["policy_authors"].size());
    assert_eq!("requested", result["hits"][0]["document"]["policy_authors"]["foobar_visible"]);
    assert_eq!(0, result["hits"][0]["document"]["policy_authors"].count("foo_internal"));

    let mut narrower_wildcard_policy = policy.clone();
    narrower_wildcard_policy["policy_authors"]["allowed_fields"] = json!(json!(["name", "foobar*"]));
    embedded_params["__typesense_join_policy"] = json!(narrower_wildcard_policy);
    req_params.insert(("include_fields").to_string(), ("$policy_authors(foo*)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"][0]["document"]["policy_authors"].size());
    assert_eq!("requested", result["hits"][0]["document"]["policy_authors"]["foobar_visible"]);
    assert_eq!(0, result["hits"][0]["document"]["policy_authors"].count("foo_internal"));

    embedded_params["__typesense_join_policy"] = json!(policy.clone());
    req_params.erase("include_fields");

    req_params.insert(("filter_by").to_string(), ("$policy_authors(private_notes:=secret)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `private_notes` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    req_params.insert(("filter_by").to_string(), ("$policy_authors(unauthorized_unknown_field:x)").into());
    req_params.insert(("validate_field_names").to_string(), ("false").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `unauthorized_unknown_field` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );
    req_params.erase("validate_field_names");

    req_params.insert(("filter_by").to_string(), ("$policy_authors(name:=Alice)").into());
    req_params.insert(("include_fields").to_string(), ("$policy_authors(private_notes)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `private_notes` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    req_params.erase("include_fields");
    req_params.insert(("exclude_fields").to_string(), ("$policy_authors(private_notes)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"][0]["document"]["policy_authors"].size());
    assert_eq!("Alice", result["hits"][0]["document"]["policy_authors"]["name"]);

    req_params.erase("exclude_fields");
    req_params.insert(("sort_by").to_string(), ("$policy_authors(private_notes:asc)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `private_notes` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    req_params.insert(("sort_by").to_string(), ("$policy_authors(_salary:asc)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `_salary` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    req_params
        .insert(("sort_by").to_string(), ("$policy_authors(_vector_query(secret_embedding:([0.1,0.2])):asc)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `secret_embedding` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    let mut underscore_sort_allowed_policy = policy.clone();
    underscore_sort_allowed_policy["policy_authors"]["allowed_fields"].push_back("_salary");
    underscore_sort_allowed_policy["policy_authors"]["allowed_fields"].push_back("secret_embedding");
    embedded_params["__typesense_join_policy"] = json!(underscore_sort_allowed_policy);
    req_params.insert(("sort_by").to_string(), ("$policy_authors(_salary:asc)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    req_params
        .insert(("sort_by").to_string(), ("$policy_authors(_vector_query(secret_embedding:([0.1,0.2])):asc)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    embedded_params["__typesense_join_policy"] = json!(policy.clone());
    req_params.insert(("sort_by").to_string(), ("$policy_authors(_rand(1):asc)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    req_params.insert(("sort_by").to_string(), ("$policy_authors($policy_cities(secret_code:asc))").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `secret_code` of joined collection `policy_cities` is not allowed by this API key.",
        search_op.error()
    );

    req_params.insert(("filter_by").to_string(), ("title:=One").into());
    embedded_params["__typesense_join_policy"] = json!(json!({"policy_cities": {"allowed_fields": ["label"]}}));
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!("Joining collection `policy_authors` is not allowed by this API key.", search_op.error());

    req_params.erase("sort_by");
    req_params.insert(("filter_by").to_string(), ("$policy_missing_authors(name:=Alice)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!("Joining collection `policy_missing_authors` is not allowed by this API key.", search_op.error());

    embedded_params["__typesense_join_policy"] = json!(json!({"policy_missing_authors": json!({})}));
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(400, search_op.code());
    assert_eq!("Referenced collection `policy_missing_authors` not found.", search_op.error());

    req_params.insert(("filter_by").to_string(), ("$policy_authors(name:=Alice)").into());
    embedded_params["__typesense_join_policy"] = json!(policy.clone());
    req_params.erase("sort_by");
    req_params.insert(("facet_by").to_string(), ("$policy_authors(private_notes)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `private_notes` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    req_params.insert(("facet_by").to_string(), ("$policy_authors(name(sort_by:salary:desc))").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `salary` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    let mut facet_sort_allowed_policy = policy.clone();
    facet_sort_allowed_policy["policy_authors"]["allowed_fields"].push_back("salary");
    embedded_params["__typesense_join_policy"] = json!(facet_sort_allowed_policy);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    embedded_params["__typesense_join_policy"] = json!(policy.clone());
    req_params.insert(("facet_by").to_string(), ("$policy_authors(name)").into());
    req_params.insert(("facet_return_parent").to_string(), ("*").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    let mut restricted_parent = result["facet_counts"][0]["counts"][0]["parent"].clone();
    assert_eq!(1 as usize, restricted_parent.size());
    assert_eq!("Alice", restricted_parent["name"]);

    let mut embedded_facet_params = embedded_params.clone();
    embedded_facet_params["facet_by"] = json!("$policy_authors(name)");
    let mut caller_parent_params = params(&[
        (&*("collection"), &*("policy_books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$policy_authors(name:=Alice)")),
        (&*("facet_return_parent"), &*("*")),
    ]);
    search_op = env.do_search_into(&mut caller_parent_params, &embedded_facet_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    let mut embedded_facet_caller_parent = result["facet_counts"][0]["counts"][0]["parent"].clone();
    assert_eq!(1 as usize, embedded_facet_caller_parent.size());
    assert_eq!("Alice", embedded_facet_caller_parent["name"]);
    assert_eq!(0, embedded_facet_caller_parent.count("private_notes"));

    let mut embedded_parent_params = embedded_params.clone();
    embedded_parent_params["facet_return_parent"] = json!("*");
    let mut caller_facet_params = req_params.clone();
    caller_facet_params.erase("facet_return_parent");
    search_op = env.do_search_into(&mut caller_facet_params, &embedded_parent_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    let mut caller_facet_embedded_parent = result["facet_counts"][0]["counts"][0]["parent"].clone();
    assert_eq!(json!({"name": "Alice"}), caller_facet_embedded_parent);

    embedded_parent_params["facet_by"] = json!("$policy_authors(name)");
    search_op = env.do_search_into(&mut caller_facet_params, &embedded_parent_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!("secret", result["facet_counts"][0]["counts"][0]["parent"]["private_notes"]);

    let mut wildcard_parent_policy = policy.clone();
    wildcard_parent_policy["policy_authors"]["allowed_fields"] = json!(json!(["name", "public*"]));
    embedded_params["__typesense_join_policy"] = json!(wildcard_parent_policy);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    let mut wildcard_restricted_parent = result["facet_counts"][0]["counts"][0]["parent"].clone();
    assert_eq!("Alice", wildcard_restricted_parent["name"]);
    assert_eq!("public", wildcard_restricted_parent["public_name"]);
    assert_eq!(0, wildcard_restricted_parent.count("public_secret"));

    let mut unmatched_wildcard_parent_policy = policy.clone();
    unmatched_wildcard_parent_policy["policy_authors"]["allowed_fields"] = json!(json!(["name", "public_secret*"]));
    embedded_params["__typesense_join_policy"] = json!(unmatched_wildcard_parent_policy);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    let mut unmatched_wildcard_parent = result["facet_counts"][0]["counts"][0]["parent"].clone();
    assert_eq!(1 as usize, unmatched_wildcard_parent.size());
    assert_eq!("Alice", unmatched_wildcard_parent["name"]);
    assert_eq!(0, unmatched_wildcard_parent.count("public_secret"));

    let mut exact_stored_parent_policy = policy.clone();
    exact_stored_parent_policy["policy_authors"]["allowed_fields"] = json!(json!(["name", "public_secret"]));
    embedded_params["__typesense_join_policy"] = json!(exact_stored_parent_policy);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    let mut exact_stored_parent = result["facet_counts"][0]["counts"][0]["parent"].clone();
    assert_eq!("Alice", exact_stored_parent["name"]);
    assert_eq!("undeclared stored only", exact_stored_parent["public_secret"]);

    embedded_params["__typesense_join_policy"] = json!(policy.clone());

    let mut parent_searches = parse(
        r#"[{
        "collection": "policy_books",
        "q": "*",
        "filter_by": "$policy_authors(name:=Alice)",
        "facet_by": "$policy_authors(name)",
        "facet_return_parent": "*"
    }]"#,
    );
    let mut parent_union_embedded_params: Vec<Value> = vec![embedded_params.clone()];
    let mut parent_union_req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut parent_union_response = json!({});
    let mut union_op = union_search!(
        env,
        parent_union_req_params,
        parent_union_embedded_params,
        parent_searches,
        parent_union_response,
        now_ts
    );
    assert!(union_op.ok(), "{}", union_op.error());
    let mut restricted_union_parent = parent_union_response["facet_counts"][0]["counts"][0]["parent"].clone();
    assert_eq!(1 as usize, restricted_union_parent.size());
    assert_eq!("Alice", restricted_union_parent["name"]);

    parent_union_embedded_params[0]["facet_return_parent"] = json!("*");
    parent_searches[0].erase("facet_return_parent");
    union_op = union_search!(
        env,
        parent_union_req_params,
        parent_union_embedded_params,
        parent_searches,
        parent_union_response,
        now_ts
    );
    assert!(union_op.ok(), "{}", union_op.error());
    let mut caller_union_facet_parent = parent_union_response["facet_counts"][0]["counts"][0]["parent"].clone();
    assert_eq!(json!({"name": "Alice"}), caller_union_facet_parent);

    let mut unrestricted_parent_policy = policy.clone();
    unrestricted_parent_policy["policy_authors"] = json!(json!({}));
    embedded_params["__typesense_join_policy"] = json!(unrestricted_parent_policy);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!("secret", result["facet_counts"][0]["counts"][0]["parent"]["private_notes"]);

    embedded_params["__typesense_join_policy"] = json!(policy.clone());
    req_params.erase("facet_return_parent");
    req_params.insert(("facet_by").to_string(), ("$policy_authors(*)").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1 as usize, result["facet_counts"].size());
    assert_eq!("$policy_authors(name)", result["facet_counts"][0]["field_name"]);

    req_params.erase("facet_by");
    req_params.insert(("include_fields").to_string(), ("$policy_authors(private_notes)").into());
    embedded_params["__typesense_join_policy"] =
        json!(json!({"policy_authors": {"denied_fields": ["private_notes", "secret*"]}}));
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `private_notes` of joined collection `policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    req_params.erase("include_fields");
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(0, result["hits"][0]["document"]["policy_authors"].count("private_notes"));
    assert_eq!(0, result["hits"][0]["document"]["policy_authors"].count("secret_tag"));
    assert_eq!(0, result["hits"][0]["document"]["policy_authors"].count("secret_payload"));
    assert_eq!("Alice", result["hits"][0]["document"]["policy_authors"]["name"]);

    req_params.insert(("filter_by").to_string(), ("title:=One").into());
    req_params.insert(("include_fields").to_string(), ("$policy_authors(*)").into());
    embedded_params["__typesense_join_policy"] = json!(json!({"policy_authors": {"allowed_fields": json!([])}}));
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!("No fields of joined collection `policy_authors` are allowed by this API key.", search_op.error());

    embedded_params["__typesense_join_policy"] = json!(json!({"policy_authors": json!({})}));
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!("undeclared stored only", result["hits"][0]["document"]["policy_authors"]["public_secret"]);

    embedded_params["__typesense_join_policy"] = json!(json!({"policy_authors": {"denied_fields": ["*"]}}));
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(0, result["hits"][0]["document"]["policy_authors"].count("public_secret"));
    assert!(result["hits"][0]["document"]["policy_authors"].empty());

    embedded_params["__typesense_join_policy"] = json!(json!({}));
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!("Joining collection `policy_authors` is not allowed by this API key.", search_op.error());
}

#[test]
fn APIKeyJoinPolicyRejectsNestedFacets() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut cities_schema = parse(
        r#"{
        "name": "nested_facet_cities",
        "fields": [{"name":"secret","type":"string","facet":true}]
    }"#,
    );
    let mut cities = env.create_collection_json(cities_schema.clone());
    assert!(cities.ok(), "{}", cities.error());
    assert!(cities.get().add(r#"{"id":"city","secret":"public city value"}"#).ok());
    let mut authors_schema = parse(
        r#"{
        "name": "nested_facet_authors",
        "fields": [
            {"name":"name","type":"string","facet":true},
            {"name":"secret","type":"string","facet":true},
            {"name":"city_id","type":"string","reference":"nested_facet_cities.id"}
        ]
    }"#,
    );
    let mut authors = env.create_collection_json(authors_schema.clone());
    assert!(authors.ok(), "{}", authors.error());
    assert!(
        authors.get().add(r#"{"id":"author","name":"Alice","secret":"restricted author value","city_id":"city"}"#).ok()
    );
    let mut books_schema = parse(
        r#"{
        "name": "nested_facet_books",
        "fields": [{"name":"author_id","type":"string","reference":"nested_facet_authors.id"}]
    }"#,
    );
    let mut books = env.create_collection_json(books_schema.clone());
    assert!(books.ok(), "{}", books.error());
    assert!(books.get().add(r#"{"id":"book","author_id":"author"}"#).ok());

    let mut embedded_params = json!({"__typesense_join_policy": {"nested_facet_authors": {"allowed_fields": ["name"]}, "nested_facet_cities": {"allowed_fields": ["secret"]}}});
    let mut params = params(&[
        (&*("collection"), &*("nested_facet_books")),
        (&*("q"), &*("*")),
        (&*("facet_by"), &*("$nested_facet_authors(secret)")),
    ]);
    let mut now_ts = now_micros_i64();
    let mut response = String::new();
    let mut search_op = env.do_search_into(&mut params, &embedded_params, &mut response);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());

    for expression in [
        "$nested_facet_authors($nested_facet_cities(secret))",
        "$nested_facet_authors(name, $nested_facet_cities(secret))",
        "$nested_facet_authors($nested_facet_cities(*))",
    ]
    .iter()
    {
        params.insert("facet_by".to_string(), expression.to_string());
        search_op = env.do_search_into(&mut params, &embedded_params, &mut response);
        assert!(!search_op.ok());
        assert_eq!(400, search_op.code());
        assert_eq!("Nested reference facets are not supported.", search_op.error());

        let mut union_embedded_params: Vec<Value> = vec![embedded_params.clone()];
        let mut union_params: std::collections::BTreeMap<String, String> = Default::default();
        let mut union_response = json!({});
        let mut union_op =
            union_search!(env, union_params, union_embedded_params, json!([params.clone()]), union_response, now_ts);
        assert!(union_op.ok(), "{}", union_op.error());
        assert_eq!(400, union_response["code"]);
        assert_eq!("Nested reference facets are not supported.", union_response["error"]);

        let mut unrestricted_params = json!({});
        search_op = env.do_search_into(&mut params, &unrestricted_params, &mut response);
        assert!(!search_op.ok());
        assert_eq!(400, search_op.code());
    }
}

#[test]
fn APIKeyJoinPolicyPreservesWildcardFacetMetadata() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut authors_schema = parse(
        r#"{
        "name": "dynamic_policy_authors",
        "fields": [
            {"name": "name", "type": "string", "facet": true},
            {"name": "secret", "type": "string", "facet": true}
        ]
    }"#,
    );
    let mut authors = env.create_collection_json(authors_schema.clone());
    assert!(authors.ok(), "{}", authors.error());
    assert!(authors.get().add(r#"{"id":"a","name":"Alice","secret":"hidden"}"#).ok());
    assert!(authors.get().add(r#"{"id":"b","name":"Bob","secret":"hidden"}"#).ok());
    let mut books_schema = parse(
        r#"{
        "name": "dynamic_policy_books",
        "fields": [{"name":"author_id","type":"string","reference":"dynamic_policy_authors.id"}]
    }"#,
    );
    let mut books = env.create_collection_json(books_schema.clone());
    assert!(books.ok(), "{}", books.error());
    assert!(books.get().add(r#"{"id":"1","author_id":"a"}"#).ok());
    assert!(books.get().add(r#"{"id":"2","author_id":"b"}"#).ok());

    let mut embedded_params =
        json!({"__typesense_join_policy": {"dynamic_policy_authors": {"allowed_fields": ["name"]}}});
    let mut params = params(&[
        (&*("collection"), &*("dynamic_policy_books")),
        (&*("q"), &*("*")),
        (&*("facet_by"), &*("$dynamic_policy_authors(*)")),
        (&*("facet_min_occurrence_ratio"), &*("0.9")),
    ]);
    let mut now_ts = now_micros_i64();
    let mut response = String::new();
    let mut search_op = env.do_search_into(&mut params, &embedded_params, &mut response);
    assert!(search_op.ok(), "{}", search_op.error());
    assert!(parse(&response)["facet_counts"].empty());

    params.insert(("facet_min_occurrence_ratio").to_string(), ("0.5").into());
    search_op = env.do_search_into(&mut params, &embedded_params, &mut response);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&response);
    assert_eq!(1 as usize, result["facet_counts"].size());
    assert_eq!("$dynamic_policy_authors(name)", result["facet_counts"][0]["field_name"]);
    assert_eq!(2 as usize, result["facet_counts"][0]["counts"].size());

    params.insert(("facet_min_occurrence_ratio").to_string(), ("0.9").into());
    for expression in ["$dynamic_policy_authors(name)", "$dynamic_policy_authors(na*)"].iter() {
        params.insert("facet_by".to_string(), expression.to_string());
        search_op = env.do_search_into(&mut params, &embedded_params, &mut response);
        assert!(search_op.ok(), "{}", search_op.error());
        result = parse(&response);
        assert_eq!(1 as usize, result["facet_counts"].size());
        assert_eq!(2 as usize, result["facet_counts"][0]["counts"].size());
    }

    params.insert(("facet_by").to_string(), ("$dynamic_policy_authors(*)").into());
    let mut searches = json!([params.clone()]);
    let mut union_embedded_params: Vec<Value> = vec![embedded_params.clone()];
    let mut union_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut union_response = json!({});
    let mut union_op = union_search!(env, union_params, union_embedded_params, searches, union_response, now_ts);
    assert!(union_op.ok(), "{}", union_op.error());
    assert!(union_response["facet_counts"].empty());
}

#[test]
fn APIKeyJoinPolicyRepeatedFiltersAndFacetParents() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut authors_schema = parse(
        r#"{
        "name": "cached_policy_authors",
        "fields": [
            {"name": "name", "type": "string", "facet": true},
            {"name": "secret", "type": "string"}
        ]
    }"#,
    );
    let mut authors_op = env.create_collection_json(authors_schema.clone());
    assert!(authors_op.ok(), "{}", authors_op.error());
    let mut books_schema = parse(
        r#"{
        "name": "cached_policy_books",
        "fields": [{"name": "author_id", "type": "string", "reference": "cached_policy_authors.id"}]
    }"#,
    );
    let mut books_op = env.create_collection_json(books_schema.clone());
    assert!(books_op.ok(), "{}", books_op.error());
    for name in ["Alice", "Bob", "Carol"].iter() {
        assert!(authors_op.get().add(json!({"id": name, "name": name, "secret": "hidden"}).dump()).ok());
        assert!(books_op.get().add(json!({"id": name, "author_id": name}).dump()).ok());
    }
    assert!(env.upsert_symlink("cached_policy_alias", "cached_policy_authors").ok());

    let mut params = params(&[
        (&*("collection"), &*("cached_policy_books")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("$cached_policy_authors(name:=Alice || name:=Bob || name:=Carol) && $cached_policy_alias(name:!=Nobody)"),
        ),
        (&*("facet_by"), &*("$cached_policy_alias(name)")),
        (&*("facet_return_parent"), &*("*")),
    ]);
    let mut embedded = json!({"__typesense_join_policy": {"cached_policy_alias": {"allowed_fields": ["name"]}}});
    let mut now_ts = now_micros_i64();
    let mut response = String::new();
    let mut request = params.clone();
    let mut op = env.do_search_into(&mut request, &embedded, &mut response);
    assert!(op.ok(), "{}", op.error());
    let mut result = parse(&response);
    assert_eq!(3, result["found"]);
    assert_eq!(3 as usize, result["facet_counts"][0]["counts"].size());
    for count in result["facet_counts"][0]["counts"].iter() {
        assert_eq!(json!({"name": count["value"]}), count["parent"]);
    }

    embedded["__typesense_join_policy"]["cached_policy_alias"]["allowed_fields"] = json!(json!(["name", "secret"]));
    request = params.clone();
    op = env.do_search_into(&mut request, &embedded, &mut response);
    assert!(op.ok(), "{}", op.error());
    result = parse(&response);
    assert_eq!(3 as usize, result["facet_counts"][0]["counts"].size());
    for count in result["facet_counts"][0]["counts"].iter() {
        assert_eq!("hidden", count["parent"]["secret"]);
    }

    embedded["__typesense_join_policy"]["cached_policy_alias"]["denied_fields"] = json!(json!(["name"]));
    request = params.clone();
    op = env.do_search_into(&mut request, &embedded, &mut response);
    assert!(!op.ok());
    assert_eq!(403, op.code());

    let mut allowed_embedded = embedded.clone();
    allowed_embedded["__typesense_join_policy"]["cached_policy_alias"].erase("denied_fields");
    let mut union_policies: Vec<Value> = vec![allowed_embedded.clone(), embedded.clone()];
    let mut union_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut union_result = json!({});
    op =
        union_search!(env, union_params, union_policies, json!([params.clone(), params.clone()]), union_result, now_ts);
    assert!(op.ok(), "{}", op.error());
    assert_eq!(403, union_result["code"]);
}

#[test]
fn APIKeyJoinPolicyPreservesRawDenyPaths() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut authors_schema = parse(
        r#"{
        "name": "raw_deny_authors",
        "enable_nested_fields": true,
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "profile.name", "type": "string"}
        ]
    }"#,
    );
    let mut create_op = env.create_collection_json(authors_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(
        create_op
            .get()
            .add(
                r#"{
        "id": "author-1",
        "name": "Alice",
        "profile": {"name": "public", "secret": "stored only"},
        "conversation_history": {"secret": "stored only"}
    }"#
            )
            .ok()
    );

    let mut books_schema = parse(
        r#"{
        "name": "raw_deny_books",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "author_id", "type": "string", "reference": "raw_deny_authors.id"}
        ]
    }"#,
    );
    create_op = env.create_collection_json(books_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(create_op.get().add(r#"{"id":"book-1","title":"One","author_id":"author-1"}"#).ok());

    let mut embedded_params = json!({"__typesense_join_policy": {"raw_deny_authors": {"denied_fields": ["profile", "conversation_history"]}}});
    let mut req_params = params(&[
        (&*("collection"), &*("raw_deny_books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$raw_deny_authors(name:=Alice)")),
        (&*("include_fields"), &*("$raw_deny_authors(*)")),
    ]);
    let mut now_ts = now_micros_i64();
    let mut json_res = String::new();
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&json_res);
    let mut author = result["hits"][0]["document"]["raw_deny_authors"].clone();
    assert_eq!("Alice", author["name"]);
    assert_eq!(0, author.count("profile"));
    assert_eq!(0, author.count("conversation_history"));

    req_params = params(&[
        (&*("collection"), &*("raw_deny_books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$raw_deny_authors(name:=Alice)")),
        (&*("include_fields"), &*("$raw_deny_authors(profile.secret)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `profile.secret` of joined collection `raw_deny_authors` is not allowed by this API key.",
        search_op.error()
    );
}

#[test]
fn ScopedAPIKeyJoinPolicyIntegrationTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut authors_schema = parse(
        r#"{
        "name": "scoped_policy_authors",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "salary", "type": "int32"},
            {"name": "private_notes", "type": "string"}
        ]
    }"#,
    );
    let mut create_op = env.create_collection_json(authors_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(create_op.get().add(r#"{"id":"author-1","name":"Alice","salary":100,"private_notes":"secret-a"}"#).ok());
    assert!(create_op.get().add(r#"{"id":"author-2","name":"Bob","salary":50,"private_notes":"secret-b"}"#).ok());

    let mut books_schema = parse(
        r#"{
        "name": "scoped_policy_books",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "internal_score", "type": "int32"},
            {"name": "author_id", "type": "string", "reference": "scoped_policy_authors.id"}
        ]
    }"#,
    );
    create_op = env.create_collection_json(books_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(create_op.get().add(r#"{"id":"book-1","title":"One","internal_score":10,"author_id":"author-1"}"#).ok());
    assert!(create_op.get().add(r#"{"id":"book-2","title":"Two","internal_score":90,"author_id":"author-2"}"#).ok());

    let mut policy = parse(
        r#"{
        "scoped_policy_authors": {
            "allowed_fields": ["name"],
            "denied_fields": ["salary", "private_notes"]
        },
        "scoped_policy_books": {
            "allowed_fields": ["title"],
            "denied_fields": ["internal_score"]
        }
    }"#,
    );
    let mut parent_key = api_key_t_joins(
        "ScopedJoinPolicyEndToEndKey",
        "scoped join policy",
        ["documents:search"],
        ["scoped_policy_authors", "scoped_policy_books"],
        ts_auth::FAR_FUTURE_TIMESTAMP,
        false,
        &policy,
    );
    let mut auth_manager = env.getAuthManager();
    assert!(auth_manager.create_key(parent_key.clone()).ok());

    let make_scoped_key = |scoped_params: Value| {
        let mut payload = scoped_params.dump();
        return ts_auth::generate_scoped_search_key(&parent_key.value, &payload);
    };
    let mut forged_policy = parse(
        r#"{
        "scoped_policy_authors": {},
        "scoped_policy_books": {}
    }"#,
    );

    let mut direct_scoped_params =
        json!({"include_fields": "title,$scoped_policy_authors(name)", "__typesense_join_policy": forged_policy});
    let mut direct_scoped_key = make_scoped_key(direct_scoped_params.clone());
    let mut auth_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut direct_embedded_params: Vec<Value> = vec![json!({})];
    assert!(auth_manager.authenticate(
        "documents:search",
        &[collection_key_t("scoped_policy_books", direct_scoped_key)],
        &mut auth_params,
        &mut direct_embedded_params
    ));
    assert_eq!(direct_scoped_params["include_fields"], direct_embedded_params[0]["include_fields"]);
    assert_eq!(policy, direct_embedded_params[0]["__typesense_join_policy"]);

    let mut now_ts = now_micros_i64();

    let mut trusted_join_embedded_params = json!({"filter_by": "$scoped_policy_authors(private_notes:=secret-a)", "exclude_fields": "$scoped_policy_authors(*)", "__typesense_join_policy": json!({})});
    let mut trusted_join_req_params = params(&[(&*("collection"), &*("scoped_policy_books")), (&*("q"), &*("*"))]);
    let mut trusted_join_json_res = String::new();
    let mut trusted_join_op =
        env.do_search_into(&mut trusted_join_req_params, &trusted_join_embedded_params, &mut trusted_join_json_res);
    assert!(trusted_join_op.ok(), "{}", trusted_join_op.error());
    assert_eq!(1, parse(&trusted_join_json_res)["found"]);

    let mut trusted_union_searches = parse(
        r#"[{
        "collection": "scoped_policy_books",
        "q": "*"
    }]"#,
    );
    let mut trusted_union_embedded_params: Vec<Value> = vec![trusted_join_embedded_params.clone()];
    let mut trusted_union_req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut trusted_union_response = json!({});
    let mut trusted_union_op = union_search!(
        env,
        trusted_union_req_params,
        trusted_union_embedded_params,
        trusted_union_searches,
        trusted_union_response,
        now_ts
    );
    assert!(trusted_union_op.ok(), "{}", trusted_union_op.error());
    assert_eq!(1, trusted_union_response["found"]);

    trusted_join_req_params.insert(("filter_by").to_string(), ("$scoped_policy_authors(name:=Alice)").into());
    trusted_join_op =
        env.do_search_into(&mut trusted_join_req_params, &trusted_join_embedded_params, &mut trusted_join_json_res);
    assert!(!trusted_join_op.ok());
    assert_eq!(403, trusted_join_op.code());
    assert_eq!("Joining collection `scoped_policy_authors` is not allowed by this API key.", trusted_join_op.error());

    assert!(
        env.upsert_preset("scoped-policy-forbidden-join", json!({"filter_by": "$scoped_policy_authors(name:=Alice)"}))
            .ok()
    );
    let mut preset_join_req_params = params(&[
        (&*("collection"), &*("scoped_policy_books")),
        (&*("q"), &*("*")),
        (&*("preset"), &*("scoped-policy-forbidden-join")),
    ]);
    trusted_join_op =
        env.do_search_into(&mut preset_join_req_params, &trusted_join_embedded_params, &mut trusted_join_json_res);
    assert!(!trusted_join_op.ok());
    assert_eq!(403, trusted_join_op.code());
    assert_eq!("Joining collection `scoped_policy_authors` is not allowed by this API key.", trusted_join_op.error());

    trusted_join_req_params.erase("filter_by");
    trusted_join_req_params.erase("exclude_fields");
    trusted_join_req_params.insert(("include_fields").to_string(), ("$scoped_policy_authors(*)").into());
    trusted_join_embedded_params.erase("exclude_fields");
    trusted_join_embedded_params["__typesense_join_policy"] =
        json!(json!({"scoped_policy_authors": {"allowed_fields": ["name"]}}));
    trusted_join_op =
        env.do_search_into(&mut trusted_join_req_params, &trusted_join_embedded_params, &mut trusted_join_json_res);
    assert!(trusted_join_op.ok(), "{}", trusted_join_op.error());
    let mut trusted_join_result = parse(&trusted_join_json_res);
    let mut caller_included_authors = trusted_join_result["hits"][0]["document"]["scoped_policy_authors"].clone();
    let mut caller_included_author = (if caller_included_authors.is_array() {
        caller_included_authors[0].clone()
    } else {
        caller_included_authors.clone()
    });
    assert!(caller_included_author.is_object());
    assert_eq!("Alice", caller_included_author["name"]);
    assert_eq!(0, caller_included_author.count("private_notes"));

    let mut req_params = params(&[
        (&*("collection"), &*("scoped_policy_books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$scoped_policy_authors(name:=Alice)")),
    ]);
    let mut json_res = String::new();
    let mut search_op = env.do_search_into(&mut req_params, &direct_embedded_params[0], &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&json_res);
    assert_eq!(1, result["found"]);
    assert_eq!("Alice", result["hits"][0]["document"]["scoped_policy_authors"]["name"]);
    assert_eq!(0, result["hits"][0]["document"]["scoped_policy_authors"].count("salary"));

    for threshold in [0, 75, 150].iter() {
        req_params = params(&[
            (&*("collection"), &*("scoped_policy_books")),
            (&*("q"), &*("*")),
            (&*("filter_by"), &*(format!("{}{}{}", "$scoped_policy_authors(salary:>", (threshold).to_string(), ")"))),
        ]);
        search_op = env.do_search_into(&mut req_params, &direct_embedded_params[0], &mut json_res);
        assert!(!search_op.ok());
        assert_eq!(403, search_op.code());
        assert_eq!(
            "Field `salary` of joined collection `scoped_policy_authors` is not allowed by this API key.",
            search_op.error()
        );
    }

    let mut reverse_scoped_params =
        json!({"include_fields": "name,$scoped_policy_books(title)", "__typesense_join_policy": forged_policy});
    let mut reverse_scoped_key = make_scoped_key(reverse_scoped_params.clone());
    let mut reverse_embedded_params: Vec<Value> = vec![json!({})];
    assert!(auth_manager.authenticate(
        "documents:search",
        &[collection_key_t("scoped_policy_authors", reverse_scoped_key)],
        &mut auth_params,
        &mut reverse_embedded_params
    ));
    assert_eq!(policy, reverse_embedded_params[0]["__typesense_join_policy"]);

    req_params = params(&[
        (&*("collection"), &*("scoped_policy_authors")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$scoped_policy_books(title:=One)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &reverse_embedded_params[0], &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1, result["found"]);
    assert_eq!("One", result["hits"][0]["document"]["scoped_policy_books"]["title"]);
    assert_eq!(0, result["hits"][0]["document"]["scoped_policy_books"].count("internal_score"));

    for threshold in [0, 50, 100].iter() {
        req_params = params(&[
            (&*("collection"), &*("scoped_policy_authors")),
            (&*("q"), &*("*")),
            (
                &*("filter_by"),
                &*(format!("{}{}{}", "$scoped_policy_books(internal_score:>", (threshold).to_string(), ")")),
            ),
        ]);
        search_op = env.do_search_into(&mut req_params, &reverse_embedded_params[0], &mut json_res);
        assert!(!search_op.ok());
        assert_eq!(403, search_op.code());
        assert_eq!(
            "Field `internal_score` of joined collection `scoped_policy_books` is not allowed by this API key.",
            search_op.error()
        );
    }
}

#[test]
fn APIKeyJoinFieldPolicyAppliesAfterCurations() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut authors_schema = parse(
        r#"{
        "name": "curation_policy_authors",
        "fields": [
            {"name": "name", "type": "string", "sort": true},
            {"name": "private_notes", "type": "string", "sort": true}
        ]
    }"#,
    );
    let mut create_op = env.create_collection_json(authors_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(create_op.get().add(r#"{"id":"author-1","name":"Alice","private_notes":"secret"}"#).ok());

    let mut books_schema = parse(
        r#"{
        "name": "curation_policy_books",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "author_id", "type": "string", "reference": "curation_policy_authors.id"}
        ]
    }"#,
    );
    create_op = env.create_collection_json(books_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let books = create_op.get();
    assert!(books.add(r#"{"id":"book-1","title":"filter me","author_id":"author-1"}"#).ok());
    assert!(books.add(r#"{"id":"book-2","title":"sort me","author_id":"author-1"}"#).ok());
    assert!(books.add(r#"{"id":"book-3","title":"plain","author_id":"author-1"}"#).ok());

    let mut curation_manager = env.curation_manager();
    let mut curation_index_op =
        curation_manager.add_curation_index("join_policy_curations", env.curation_index("join_policy_curations"));
    assert!(curation_index_op.ok(), "{}", curation_index_op.error());
    assert!(books.set_curation_sets(["join_policy_curations"]).ok());

    let mut filter_curation = parse(
        r#"{
        "id": "forbidden-filter",
        "rule": {"query": "filter me", "match": "exact"},
        "filter_by": "$curation_policy_authors(private_notes:=secret)"
    }"#,
    );
    assert!(curation_manager.upsert_curation_item("join_policy_curations", &filter_curation).ok());

    let mut sort_curation = parse(
        r#"{
        "id": "forbidden-sort",
        "rule": {"query": "sort me", "match": "exact"},
        "sort_by": "$curation_policy_authors(private_notes:asc)"
    }"#,
    );
    assert!(curation_manager.upsert_curation_item("join_policy_curations", &sort_curation).ok());

    let mut now_ts = now_micros_i64();
    let mut policy = parse(
        r#"{
        "curation_policy_authors": {
            "allowed_fields": ["name"],
            "denied_fields": ["private_notes"]
        }
    }"#,
    );
    let mut embedded_params = json!({"__typesense_join_policy": policy});
    let mut unrestricted_params = json!({});
    let mut json_res = String::new();
    let mut req_params = params(&[
        (&*("collection"), &*("curation_policy_books")),
        (&*("q"), &*("filter me")),
        (&*("query_by"), &*("title")),
    ]);

    let mut search_op = env.do_search_into(&mut req_params, &unrestricted_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `private_notes` of joined collection `curation_policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    embedded_params["__typesense_join_policy"] = json!(json!({}));
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!("Joining collection `curation_policy_authors` is not allowed by this API key.", search_op.error());

    embedded_params["__typesense_join_policy"] = json!(policy.clone());
    req_params.insert(("q").to_string(), ("sort me").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(403, search_op.code());
    assert_eq!(
        "Field `private_notes` of joined collection `curation_policy_authors` is not allowed by this API key.",
        search_op.error()
    );

    req_params.insert(("q").to_string(), ("plain").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1, parse(&json_res)["found"]);

    let mut searches = parse(
        r#"[{
        "collection": "curation_policy_books",
        "q": "filter me",
        "query_by": "title"
    }]"#,
    );
    let mut union_embedded_params: Vec<Value> = vec![embedded_params.clone()];
    let mut union_req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut union_response = json!({});
    let mut union_op = union_search!(env, union_req_params, union_embedded_params, searches, union_response, now_ts);
    assert!(union_op.ok(), "{}", union_op.error());
    assert_eq!(403, union_response["code"]);
    assert_eq!(
        "Field `private_notes` of joined collection `curation_policy_authors` is not allowed by this API key.",
        union_response["error"]
    );
}

#[test]
fn EmbeddedParamsJoin() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(product_price:<100)")),
    ]);
    let mut embedded_params = parse(
        r#"{
                                        "filter_by": "$Customers(customer_id:customer_a) "
                                     }"#,
    );
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!(6 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!(1, res_obj["hits"][0]["document"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_id"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_name"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("product_description"));
    assert_eq!(1, res_obj["hits"][0]["document"].count("rating"));
    assert_eq!(5 as usize, res_obj["hits"][0]["document"]["Customers"].size());
    assert_eq!("customer_a", res_obj["hits"][0]["document"]["Customers"]["customer_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("customer_name"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("id"));
    assert_eq!(1, res_obj["hits"][0]["document"]["Customers"].count("product_id"));
    assert_eq!(73.5, res_obj["hits"][0]["document"]["Customers"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(product_price:<100)")),
    ]);
    embedded_params = parse(
        r#"{
                        "filter_by": "$Customers(customer_id:customer_a) || $Customers(customer_id:customer_b) "
                     }"#,
    );

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(6 as usize, res_obj["hits"][0]["document"].size());
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!("customer_a", res_obj["hits"][0]["document"]["Customers"]["customer_id"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["Customers"]["product_price"]);

    assert_eq!(6 as usize, res_obj["hits"][1]["document"].size());
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);
    assert_eq!("customer_b", res_obj["hits"][1]["document"]["Customers"]["customer_id"]);
    assert_eq!(75, res_obj["hits"][1]["document"]["Customers"]["product_price"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id:customer_b || product_price:>0)")),
    ]);
    embedded_params = json!({"filter_by": "$Customers(customer_id:customer_a && product_price:<100)"});

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!("customer_a", res_obj["hits"][0]["document"]["Customers"]["customer_id"]);
    assert_eq!(73.5, res_obj["hits"][0]["document"]["Customers"]["product_price"]);
}

#[test]
fn QueryByReference() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair."
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients."
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string", "sort": true},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "sort": true}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "customer_name": "Joe",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "customer_name": "Dan",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("$Customers(customer_name)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Query by reference is not yet supported.", search_op.error());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("$Customers(customer_name")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Could not find `$Customers(customer_name` field in the schema.", search_op.error());
}

#[test]
fn GetReferenceCollectionNames() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut filter_query = ("").to_string();
    let mut ref_includes = RefIncludes::null();
    Join::get_reference_collection_names(&filter_query, &mut ref_includes);
    assert!(ref_includes.collection_names.empty());
    assert!(ref_includes.nested_include.is_none());
    ref_includes = RefIncludes::null();

    filter_query = "foo".to_string();
    Join::get_reference_collection_names(&filter_query, &mut ref_includes);
    assert!(ref_includes.collection_names.empty());
    assert!(ref_includes.nested_include.is_none());
    ref_includes = RefIncludes::null();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );
    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut req_params = params(&[(&*("collection"), &*("coll1")), (&*("q"), &*("*")), (&*("filter_by"), &*("title"))]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op_bool = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op_bool.ok());
    assert_eq!(search_op_bool.error(), "Could not parse the filter query.");

    filter_query = "foo:bar".to_string();
    Join::get_reference_collection_names(&filter_query, &mut ref_includes);
    assert!(ref_includes.collection_names.empty());
    assert!(ref_includes.nested_include.is_none());
    ref_includes = RefIncludes::null();

    filter_query = "$foo(bar:baz) & age: <5".to_string();
    Join::get_reference_collection_names(&filter_query, &mut ref_includes);
    assert!(ref_includes.collection_names.empty());
    assert!(ref_includes.nested_include.is_none());
    ref_includes = RefIncludes::null();

    filter_query = "$foo(bar:baz)".to_string();
    Join::get_reference_collection_names(&filter_query, &mut ref_includes);
    assert_eq!(1 as usize, ref_includes.collection_names.size());
    assert_eq!(1, ref_includes.collection_names.count("foo"));
    assert!(ref_includes.nested_include.is_none());
    ref_includes = RefIncludes::null();

    filter_query = "((age: <5 || age: >10) && category:= [shoes]) && $Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))".to_string();
    Join::get_reference_collection_names(&filter_query, &mut ref_includes);
    assert_eq!(1 as usize, ref_includes.collection_names.size());
    assert_eq!(1, ref_includes.collection_names.count("Customers"));
    assert!(ref_includes.nested_include.is_none());
    ref_includes = RefIncludes::null();

    filter_query = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))".to_string();
    Join::get_reference_collection_names(&filter_query, &mut ref_includes);
    assert_eq!(1 as usize, ref_includes.collection_names.size());
    assert_eq!(1, ref_includes.collection_names.count("product_variants"));
    assert_eq!(1 as usize, ref_includes.nested_include.collection_names.size());
    assert_eq!(1, ref_includes.nested_include.collection_names.count("inventory"));
    assert_eq!(1 as usize, ref_includes.nested_include.nested_include.collection_names.size());
    assert_eq!(1, ref_includes.nested_include.nested_include.collection_names.count("retailers"));
    assert!(ref_includes.nested_include.nested_include.nested_include.is_none());
    ref_includes = RefIncludes::null();

    filter_query = "$product_variants( $inventory(id:*) && $retailers(location:(33.865,-118.375,100 km)))".to_string();
    Join::get_reference_collection_names(&filter_query, &mut ref_includes);
    assert_eq!(1 as usize, ref_includes.collection_names.size());
    assert_eq!(1, ref_includes.collection_names.count("product_variants"));
    assert_eq!(2 as usize, ref_includes.nested_include.collection_names.size());
    assert_eq!(1, ref_includes.nested_include.collection_names.count("inventory"));
    assert_eq!(1, ref_includes.nested_include.collection_names.count("retailers"));
    assert!(ref_includes.nested_include.nested_include.is_none());
    ref_includes = RefIncludes::null();
}

#[test]
fn InitializeRefIncludeExcludeFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut filter_query = ("").to_string();
    let mut include_fields_vec: Vec<String> = vec![];
    let mut exclude_fields_vec: Vec<String> = vec![];
    let mut ref_include_exclude_fields_vec: Vec<ref_include_exclude_fields> = Vec::new();
    let mut initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert!(ref_include_exclude_fields_vec.empty());

    filter_query = "$foo(bar:baz)".to_string();
    exclude_fields_vec = strs(&["$foo(bar)"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("foo", ref_include_exclude_fields_vec[0].collection_name);
    assert!(ref_include_exclude_fields_vec[0].include_fields.empty());
    assert_eq!("bar", ref_include_exclude_fields_vec[0].exclude_fields);
    assert!(ref_include_exclude_fields_vec[0].alias.empty());
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);
    assert!(ref_include_exclude_fields_vec[0].nested_join_includes.empty());
    ref_include_exclude_fields_vec.clear();
    exclude_fields_vec.clear();

    filter_query = "".to_string();
    include_fields_vec = strs(&["$Customers(product_price, strategy: foo) as customers"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(!initialize_op.ok());
    assert_eq!(
        "Error parsing `$Customers(product_price, strategy: foo) as customers`: Unknown include strategy `foo`. Valid options are `merge`, `nest`, `nest_array`.",
        initialize_op.error()
    );

    include_fields_vec = strs(&["$Customers(product_price, foo: bar) as customers"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(!initialize_op.ok());
    assert_eq!("Unknown reference `include_fields` parameter: `foo`.", initialize_op.error());

    filter_query = "$Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))".to_string();
    include_fields_vec = strs(&["$Customers(product_price, strategy: merge) as customers"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("Customers", ref_include_exclude_fields_vec[0].collection_name);
    assert_eq!("product_price", ref_include_exclude_fields_vec[0].include_fields);
    assert_eq!("customers.", ref_include_exclude_fields_vec[0].alias);
    assert_eq!(ref_include::merge, ref_include_exclude_fields_vec[0].strategy);
    assert!(ref_include_exclude_fields_vec[0].nested_join_includes.empty());
    ref_include_exclude_fields_vec.clear();

    filter_query = "$Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))".to_string();
    include_fields_vec = strs(&["$Customers(product_price, strategy: nest_array) as customers"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("Customers", ref_include_exclude_fields_vec[0].collection_name);
    assert_eq!("product_price", ref_include_exclude_fields_vec[0].include_fields);
    assert_eq!("customers", ref_include_exclude_fields_vec[0].alias);
    assert_eq!(ref_include::nest_array, ref_include_exclude_fields_vec[0].strategy);
    assert!(ref_include_exclude_fields_vec[0].nested_join_includes.empty());
    ref_include_exclude_fields_vec.clear();

    filter_query = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))".to_string();
    include_fields_vec = strs(&["$product_variants(id,$inventory(qty,sku,$retailers(id,title)))"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("product_variants", ref_include_exclude_fields_vec[0].collection_name);
    assert_eq!("id,", ref_include_exclude_fields_vec[0].include_fields);
    assert!(ref_include_exclude_fields_vec[0].alias.empty());
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);

    let mut nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes.clone();
    assert_eq!("inventory", nested_include_excludes[0].collection_name);
    assert_eq!("qty,sku,", nested_include_excludes[0].include_fields);
    assert!(nested_include_excludes[0].alias.empty());
    assert_eq!(ref_include::nest, nested_include_excludes[0].strategy);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes[0].nested_join_includes.clone();
    assert_eq!("retailers", nested_include_excludes[0].collection_name);
    assert_eq!("id,title", nested_include_excludes[0].include_fields);
    assert!(nested_include_excludes[0].alias.empty());
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);
    ref_include_exclude_fields_vec.clear();

    filter_query = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))".to_string();
    include_fields_vec =
        strs(&["$product_variants(title, $inventory(qty, strategy:merge) as inventory, strategy: nest) as variants"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("product_variants", ref_include_exclude_fields_vec[0].collection_name);
    assert_eq!("title", ref_include_exclude_fields_vec[0].include_fields);
    assert_eq!("variants", ref_include_exclude_fields_vec[0].alias);
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes.clone();
    assert_eq!("inventory", nested_include_excludes[0].collection_name);
    assert_eq!("qty", nested_include_excludes[0].include_fields);
    assert_eq!("inventory.", nested_include_excludes[0].alias);
    assert_eq!(ref_include::merge, nested_include_excludes[0].strategy);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes[0].nested_join_includes.clone();
    assert_eq!("retailers", nested_include_excludes[0].collection_name);
    assert!(nested_include_excludes[0].include_fields.empty());
    assert!(nested_include_excludes[0].alias.empty());
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);
    ref_include_exclude_fields_vec.clear();

    filter_query = "$product_variants( $inventory(id:*) && $retailers(location:(33.865,-118.375,100 km)))".to_string();
    include_fields_vec = strs(&[
        "$product_variants(title, $inventory(qty, strategy:merge) as inventory, $retailers(title), strategy: merge) as variants",
    ]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("product_variants", ref_include_exclude_fields_vec[0].collection_name);
    assert_eq!("title", ref_include_exclude_fields_vec[0].include_fields);
    assert_eq!("variants.", ref_include_exclude_fields_vec[0].alias);
    assert_eq!(ref_include::merge, ref_include_exclude_fields_vec[0].strategy);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes.clone();
    assert_eq!("inventory", nested_include_excludes[0].collection_name);
    assert_eq!("qty", nested_include_excludes[0].include_fields);
    assert_eq!("inventory.", nested_include_excludes[0].alias);
    assert_eq!(ref_include::merge, nested_include_excludes[0].strategy);

    assert_eq!("retailers", nested_include_excludes[1].collection_name);
    assert_eq!("title", nested_include_excludes[1].include_fields);
    assert!(nested_include_excludes[1].alias.empty());
    assert_eq!(ref_include::nest, nested_include_excludes[1].strategy);
    ref_include_exclude_fields_vec.clear();

    filter_query = "$product_variants( $inventory(id:*) && $retailers(location:(33.865,-118.375,100 km)))".to_string();
    include_fields_vec = strs(&[
        "$product_variants(title, $inventory(qty, strategy:merge) as inventory, description, $retailers(title), foo, strategy: merge) as variants",
    ]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("product_variants", ref_include_exclude_fields_vec[0].collection_name);
    assert_eq!("title, description, foo", ref_include_exclude_fields_vec[0].include_fields);
    assert_eq!("variants.", ref_include_exclude_fields_vec[0].alias);
    assert_eq!(ref_include::merge, ref_include_exclude_fields_vec[0].strategy);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes.clone();
    assert_eq!("inventory", nested_include_excludes[0].collection_name);
    assert_eq!("qty", nested_include_excludes[0].include_fields);
    assert_eq!("inventory.", nested_include_excludes[0].alias);
    assert_eq!(ref_include::merge, nested_include_excludes[0].strategy);

    assert_eq!("retailers", nested_include_excludes[1].collection_name);
    assert_eq!("title", nested_include_excludes[1].include_fields);
    assert!(nested_include_excludes[1].alias.empty());
    assert_eq!(ref_include::nest, nested_include_excludes[1].strategy);
    ref_include_exclude_fields_vec.clear();

    filter_query = "$Customers(customer_id:=customer_a && (product_price:>100 && product_price:<200))".to_string();
    include_fields_vec.clear();
    exclude_fields_vec = strs(&["$Customers(product_price)"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("Customers", ref_include_exclude_fields_vec[0].collection_name);
    assert!(ref_include_exclude_fields_vec[0].include_fields.empty());
    assert_eq!("product_price", ref_include_exclude_fields_vec[0].exclude_fields);
    assert!(ref_include_exclude_fields_vec[0].alias.empty());
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);
    assert!(ref_include_exclude_fields_vec[0].nested_join_includes.empty());
    ref_include_exclude_fields_vec.clear();

    filter_query = "$product_variants( $inventory(id:*) && $retailers(location:(33.865,-118.375,100 km)))".to_string();
    include_fields_vec.clear();
    exclude_fields_vec = strs(&["$product_variants(title, $inventory(qty), description, $retailers(title), foo)"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("product_variants", ref_include_exclude_fields_vec[0].collection_name);
    assert!(ref_include_exclude_fields_vec[0].include_fields.empty());
    assert_eq!("title, description, foo", ref_include_exclude_fields_vec[0].exclude_fields);
    assert!(ref_include_exclude_fields_vec[0].alias.empty());
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes.clone();
    assert_eq!("inventory", nested_include_excludes[0].collection_name);
    assert!(nested_include_excludes[0].include_fields.empty());
    assert_eq!("qty", nested_include_excludes[0].exclude_fields);
    assert!(nested_include_excludes[0].alias.empty());
    assert_eq!(ref_include::nest, nested_include_excludes[0].strategy);

    assert_eq!("retailers", nested_include_excludes[1].collection_name);
    assert!(nested_include_excludes[1].include_fields.empty());
    assert_eq!("title", nested_include_excludes[1].exclude_fields);
    assert!(nested_include_excludes[1].alias.empty());
    assert_eq!(ref_include::nest, nested_include_excludes[1].strategy);
    ref_include_exclude_fields_vec.clear();

    filter_query = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))".to_string();
    include_fields_vec =
        strs(&["$product_variants(title, $inventory(qty, strategy:merge) as inventory, strategy: nest) as variants"]);
    exclude_fields_vec = strs(&["$product_variants(title, $inventory(qty, $retailers(title)))"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("product_variants", ref_include_exclude_fields_vec[0].collection_name);
    assert_eq!("title", ref_include_exclude_fields_vec[0].include_fields);
    assert_eq!("title,", ref_include_exclude_fields_vec[0].exclude_fields);
    assert_eq!("variants", ref_include_exclude_fields_vec[0].alias);
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes.clone();
    assert_eq!("inventory", nested_include_excludes[0].collection_name);
    assert_eq!("qty", nested_include_excludes[0].include_fields);
    assert_eq!("qty,", nested_include_excludes[0].exclude_fields);
    assert_eq!("inventory.", nested_include_excludes[0].alias);
    assert_eq!(ref_include::merge, nested_include_excludes[0].strategy);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes[0].nested_join_includes.clone();
    assert_eq!("retailers", nested_include_excludes[0].collection_name);
    assert!(nested_include_excludes[0].include_fields.empty());
    assert_eq!("title", nested_include_excludes[0].exclude_fields);
    assert!(nested_include_excludes[0].alias.empty());
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);
    ref_include_exclude_fields_vec.clear();

    filter_query = "!$retailers(location:(33.865,-118.375,100 km))".to_string();
    include_fields_vec = vec![];
    exclude_fields_vec = vec![];
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());

    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("retailers", ref_include_exclude_fields_vec[0].collection_name);
    assert!(ref_include_exclude_fields_vec[0].include_fields.empty());
    assert!(ref_include_exclude_fields_vec[0].exclude_fields.empty());
    assert!(ref_include_exclude_fields_vec[0].alias.empty());
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);
    assert!(ref_include_exclude_fields_vec[0].nested_join_includes.empty());
    ref_include_exclude_fields_vec.clear();

    filter_query = "!$retailers(location:(33.865,-118.375,100 km))".to_string();
    include_fields_vec = strs(&["$retailers(*, strategy:merge) as re"]);
    exclude_fields_vec = strs(&["$retailers(title)"]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());

    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("retailers", ref_include_exclude_fields_vec[0].collection_name);
    assert!(ref_include_exclude_fields_vec[0].include_fields.empty());
    assert_eq!("title", ref_include_exclude_fields_vec[0].exclude_fields);
    assert_eq!("re.", ref_include_exclude_fields_vec[0].alias);
    assert_eq!(ref_include::merge, ref_include_exclude_fields_vec[0].strategy);
    assert!(ref_include_exclude_fields_vec[0].nested_join_includes.empty());

    ref_include_exclude_fields_vec.clear();

    filter_query = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))".to_string();
    include_fields_vec = strs(&[
        "$product_variants(title, $inventory(qty, strategy:merge, sort_by:_eval(qty:>0):asc, limit:2) as inventory, strategy: nest, sort_by:title:desc, limit:1) as variants",
    ]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(initialize_op.ok(), "{}", initialize_op.error());
    assert_eq!(1 as usize, ref_include_exclude_fields_vec.size());
    assert_eq!("product_variants", ref_include_exclude_fields_vec[0].collection_name);
    assert_eq!("title", ref_include_exclude_fields_vec[0].include_fields);
    assert_eq!("variants", ref_include_exclude_fields_vec[0].alias);
    assert_eq!(ref_include::nest, ref_include_exclude_fields_vec[0].strategy);
    assert_eq!("title:desc", ref_include_exclude_fields_vec[0].sort_by_str);
    assert_eq!(1, ref_include_exclude_fields_vec[0].limit);

    nested_include_excludes = ref_include_exclude_fields_vec[0].nested_join_includes.clone();
    assert_eq!("inventory", nested_include_excludes[0].collection_name);
    assert_eq!("qty", nested_include_excludes[0].include_fields);
    assert_eq!("inventory.", nested_include_excludes[0].alias);
    assert_eq!(ref_include::merge, nested_include_excludes[0].strategy);
    assert_eq!("_eval(qty:>0):asc", nested_include_excludes[0].sort_by_str);
    assert_eq!(2, nested_include_excludes[0].limit);

    ref_include_exclude_fields_vec.clear();

    filter_query = "$product_variants( $inventory($retailers(location:(33.865,-118.375,100 km))))".to_string();
    include_fields_vec = strs(&[
        "$product_variants(title, $inventory(qty, strategy:merge, sort_by:qty:desc, limit:2) as inventory, strategy: nest, sort_by:title, limit:1) as variants",
    ]);
    initialize_op = Join::initialize_ref_include_exclude_fields_vec(
        &filter_query,
        &mut include_fields_vec,
        &mut exclude_fields_vec,
        &mut ref_include_exclude_fields_vec,
    );
    assert!(!initialize_op.ok());
    assert_eq!(
        initialize_op.error(),
        "Error parsing `$product_variants(title, $inventory(qty, strategy:merge, sort_by:qty:desc, limit:2) as inventory, strategy: nest, sort_by:title, limit:1) as variants`: sort_by:title"
    );
}

#[test]
fn NegateLeftJoinOneToOne() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name":  "books",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "title": "Famous Five",
                "author_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "title": "Space War Blues",
                "author_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "title": "12:01 PM",
                "author_id": "1"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "first_name": "William",
                "last_name": "Shakespeare"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("authors")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("!$books(author_id: 1)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("books"));

    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("Famous Five", res_obj["hits"][1]["document"]["books"]["title"]);

    req_params =
        params(&[(&*("collection"), &*("authors")), (&*("q"), &*("*")), (&*("filter_by"), &*("!$books(id: *)"))]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("books"));
}

#[test]
fn NegateLeftJoinOneToMany() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_c",
                "product_name": "comb",
                "product_description": "Experience the natural elegance and gentle care of our handcrafted wooden combs – because your hair deserves the best.",
                "rating": "3"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "User_Views",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "product_ids", "type": "string[]", "reference": "Products.product_id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "user_id": "user_a",
                "product_ids": ["product_b"]
            }"#,
        ),
        parse(
            r#"{
                "user_id": "user_b",
                "product_ids": ["product_a", "product_b"]
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("!$User_Views(user_id: user_a)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("comb", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("User_Views"));

    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["User_Views"].size());
    assert_eq!("user_b", res_obj["hits"][1]["document"]["User_Views"][0]["user_id"]);

    req_params =
        params(&[(&*("collection"), &*("Products")), (&*("q"), &*("*")), (&*("filter_by"), &*("!$User_Views(id: *)"))]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("comb", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!(0, res_obj["hits"][0]["document"].count("User_Views"));
}

#[test]
fn NegateLeftJoinScrambledReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut parent_schema = parse(r#"{"name": "Parents", "fields": [{"name": "key", "type": "string"}]}"#);
    let mut parent_op = env.create_collection_json(parent_schema.clone());
    assert!(parent_op.ok(), "{}", parent_op.error());
    for key in ["A", "B", "C", "D"].iter() {
        assert!(parent_op.get().add(json!({"id": key, "key": key}).dump()).ok());
    }

    for is_array in [false, true] {
        let mut children = (if is_array { "ChildrenArray" } else { "ChildrenScalar" }).to_string();
        let mut child_schema = json!({"name": children, "fields": [{"name": "parent", "type": (if is_array { "string[]" } else { "string" }), "reference": "Parents.key"}]});
        let mut child_op = env.create_collection_json(child_schema.clone());
        assert!(child_op.ok(), "{}", child_op.error());
        let mut i = 0;
        for key in ["B", "C", "A", "B"].iter() {
            let mut reference = if is_array { json!([key.clone()]) } else { json!(key) };
            assert!(child_op.get().add(json!({"id": format!("{}{}", "child", { let v = i; i += 1; v }.to_string()), "parent": reference}).dump()).ok());
        }

        let mut params = params(&[
            (&*("collection"), &*("Parents")),
            (&*("q"), &*("*")),
            (&*("filter_by"), &*(format!("{}{}{}", "!$", children, "(id:=child2)"))),
            (
                &*("include_fields"),
                &*(format!(
                    "{}{}{}",
                    "id,$", children, "(id,strategy:nest_array,related_docs_count:child_count) as children"
                )),
            ),
        ]);
        let mut embedded_params = json!({});
        let mut response = String::new();
        let mut now = now_micros_i64();
        let mut op = env.do_search_into(&mut params, &embedded_params, &mut response);
        assert!(op.ok(), "{}", op.error());
        let mut result = parse(&response);
        assert_eq!(3, result["found"]);
        assert_eq!(3 as usize, result["hits"].size());
        assert_eq!(parse(r#"{"id": "D"}"#), result["hits"][0]["document"]);
        assert_eq!(
            parse(r#"{"id": "C", "child_count": 1, "children": [{"id": "child1"}]}"#),
            result["hits"][1]["document"]
        );
        assert_eq!(
            parse(r#"{"id": "B", "child_count": 2, "children": [{"id": "child0"}, {"id": "child3"}]}"#),
            result["hits"][2]["document"]
        );
    }
}

#[test]
fn NegatedJoinsAndPreservesProductsWithoutReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut product_schema = parse(r#"{"name": "products", "fields": [{"name": "key", "type": "string"}]}"#);
    let mut product_op = env.create_collection_json(product_schema.clone());
    assert!(product_op.ok(), "{}", product_op.error());
    for key in ["A", "B", "C", "D"].iter() {
        assert!(product_op.get().add(json!({"id": key, "key": key}).dump()).ok());
    }

    let mut view_schema = parse(
        r#"{"name": "products_viewed", "fields": [
        {"name": "product_id", "type": "string", "reference": "products.key"}
    ]}"#,
    );
    let mut view_op = env.create_collection_json(view_schema.clone());
    assert!(view_op.ok(), "{}", view_op.error());
    let mut i = 0;
    for key in ["B", "C", "A", "B"].iter() {
        assert!(
            view_op
                .get()
                .add(
                    json!({"id": format!("{}{}", "view", { let v = i; i += 1; v }.to_string()), "product_id": key})
                        .dump()
                )
                .ok()
        );
    }

    let cases: Vec<(String, Vec<String>)> = vec![
        (
            "!$products_viewed(id:=view2) && !$products_viewed(id:=view1)".to_string(),
            ["B", "D"].iter().map(|s| s.to_string()).collect(),
        ),
        (
            "!$products_viewed(id:*) && !$products_viewed(id:=view1)".to_string(),
            ["D"].iter().map(|s| s.to_string()).collect(),
        ),
    ];
    for test_case in cases.iter() {
        let mut params = params(&[
            (&*("collection"), &*("products")),
            (&*("q"), &*("*")),
            (&*("filter_by"), &*(test_case.0)),
            (&*("include_fields"), &*("id")),
        ]);
        let mut embedded_params = json!({});
        let mut response = String::new();
        let mut now = now_micros_i64();
        let mut op = env.do_search_into(&mut params, &embedded_params, &mut response);
        assert!(op.ok(), "{}", op.error());
        let mut result = parse(&response);
        assert_eq!(test_case.1.size(), result["found"]);
        let mut ids: Vec<String> = vec![];
        for hit in result["hits"].iter() {
            ids.push_back(hit["document"]["id"].s());
        }
        ids.sort();
        assert_eq!(test_case.1, ids);
    }
}

#[test]
fn FacetByReference() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
            "name": "Products",
            "fields": [
                {"name": "product_id", "type": "string"},
                {"name": "product_name", "type": "string"},
                {"name": "product_description", "type": "string"},
                {"name": "rating", "type": "int32", "facet": true}
            ]
        }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
            "product_id":  "product_a",
            "product_name": "shampoo",
            "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
            "rating": "2"
        }"#,
        ),
        parse(
            r#"{
            "product_id": "product_b",
            "product_name": "soap",
            "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
            "rating": "4"
        }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
            "name": "Customers",
            "fields": [
                {"name": "customer_id", "type": "string"},
                {"name": "customer_name", "type": "string", "facet":true},
                {"name": "product_price", "type": "float", "facet": true},
                {"name": "product_id", "type": "string", "reference": "Products.product_id"}
            ]
        }"#,
    );
    documents = vec![
        parse(
            r#"{
            "customer_id": "customer_a",
            "customer_name": "Joe",
            "product_price": 143,
            "product_id": "product_a"
        }"#,
        ),
        parse(
            r#"{
            "customer_id": "customer_a",
            "customer_name": "Joe",
            "product_price": 73.5,
            "product_id": "product_b"
        }"#,
        ),
        parse(
            r#"{
            "customer_id": "customer_b",
            "customer_name": "Dan",
            "product_price": 75,
            "product_id": "product_a"
        }"#,
        ),
        parse(
            r#"{
            "customer_id": "customer_b",
            "customer_name": "Dan",
            "product_price": 140,
            "product_id": "product_b"
        }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id: customer_a)")),
        (&*("facet_by"), &*("$Customers(product_price)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);

    assert_eq!(2 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Customers(product_price)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("143", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("$Customers(product_price: 143)", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("73.5", res_obj["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("$Customers(product_price: 73.5)", res_obj["facet_counts"][0]["counts"][1]["facet_filter"].s());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id: customer_a)")),
        (&*("facet_by"), &*("$Customers(product_price)")),
        (&*("facet_return_parent"), &*("*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("143", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("customer_a", res_obj["facet_counts"][0]["counts"][0]["parent"]["customer_id"]);
    assert_eq!("Joe", res_obj["facet_counts"][0]["counts"][0]["parent"]["customer_name"]);
    assert_eq!(143, res_obj["facet_counts"][0]["counts"][0]["parent"]["product_price"]);
    assert_eq!("product_a", res_obj["facet_counts"][0]["counts"][0]["parent"]["product_id"]);
    assert_eq!("73.5", res_obj["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("customer_a", res_obj["facet_counts"][0]["counts"][1]["parent"]["customer_id"]);
    assert_eq!("Joe", res_obj["facet_counts"][0]["counts"][1]["parent"]["customer_name"]);
    assert_eq!(73.5, res_obj["facet_counts"][0]["counts"][1]["parent"]["product_price"]);
    assert_eq!("product_b", res_obj["facet_counts"][0]["counts"][1]["parent"]["product_id"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id: customer_a)")),
        (&*("facet_by"), &*("$Customers(product_price)")),
        (&*("facet_return_parent"), &*("product_price")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!(143, res_obj["facet_counts"][0]["counts"][0]["parent"]["product_price"]);
    assert_eq!("product_a", res_obj["facet_counts"][0]["counts"][0]["parent"]["product_id"]);
    assert_eq!(73.5, res_obj["facet_counts"][0]["counts"][1]["parent"]["product_price"]);
    assert_eq!("product_b", res_obj["facet_counts"][0]["counts"][1]["parent"]["product_id"]);

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id: customer_a)")),
        (&*("facet_by"), &*("$Customers(product_price)")),
        (&*("facet_return_parent"), &*("customer_name")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!(0, res_obj["facet_counts"][0]["counts"][0].count("parent"));
    assert_eq!(0, res_obj["facet_counts"][0]["counts"][1].count("parent"));

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id: customer_a)")),
        (&*("facet_by"), &*("rating, $Customers(product_price)")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("rating", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("4", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("2", res_obj["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(2 as usize, res_obj["facet_counts"][1]["counts"].size());
    assert_eq!("$Customers(product_price)", res_obj["facet_counts"][1]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][1]["counts"][0]["count"]);
    assert_eq!("143", res_obj["facet_counts"][1]["counts"][0]["value"].s());
    assert_eq!("$Customers(product_price: 143)", res_obj["facet_counts"][1]["counts"][0]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][1]["counts"][1]["count"]);
    assert_eq!("73.5", res_obj["facet_counts"][1]["counts"][1]["value"].s());
    assert_eq!("$Customers(product_price: 73.5)", res_obj["facet_counts"][1]["counts"][1]["facet_filter"].s());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id: customer_a)")),
        (&*("facet_by"), &*("$Customers(customer_name)")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);

    assert_eq!(1 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Customers(customer_name)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!("$Customers(customer_name: `Joe`)", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());
    assert_eq!(2, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Joe", res_obj["facet_counts"][0]["counts"][0]["value"].s());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("id:* || $Customers(customer_id: customer_c)")),
        (&*("facet_by"), &*("rating, $Customers(customer_name)")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("soap", res_obj["hits"][0]["document"]["product_name"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["product_name"]);

    assert_eq!(2 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("rating", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("4", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("2", res_obj["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(0 as usize, res_obj["facet_counts"][1]["counts"].size());
    assert_eq!("$Customers(customer_name)", res_obj["facet_counts"][1]["field_name"].s());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id: customer_a)")),
        (&*("facet_by"), &*("$Customers(customer_name, product_price)")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);

    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());

    assert_eq!(1 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Customers(customer_name)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!("$Customers(customer_name: `Joe`)", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());
    assert_eq!(2, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Joe", res_obj["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(2 as usize, res_obj["facet_counts"][1]["counts"].size());
    assert_eq!("$Customers(product_price)", res_obj["facet_counts"][1]["field_name"].s());
    assert_eq!("$Customers(product_price: 143)", res_obj["facet_counts"][1]["counts"][0]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][1]["counts"][0]["count"]);
    assert_eq!("143", res_obj["facet_counts"][1]["counts"][0]["value"].s());
    assert_eq!("$Customers(product_price: 73.5)", res_obj["facet_counts"][1]["counts"][1]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][1]["counts"][1]["count"]);
    assert_eq!("73.5", res_obj["facet_counts"][1]["counts"][1]["value"].s());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(id: *)")),
        (&*("facet_by"), &*("$Customers(product_price)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);

    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(1 as usize, res_obj["facet_counts"].size());
    assert_eq!(4 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Customers(product_price)", res_obj["facet_counts"][0]["field_name"].s());

    assert_eq!("$Customers(product_price: 75)", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("75", res_obj["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!("$Customers(product_price: 143)", res_obj["facet_counts"][0]["counts"][1]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("143", res_obj["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!("$Customers(product_price: 140)", res_obj["facet_counts"][0]["counts"][2]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("140", res_obj["facet_counts"][0]["counts"][2]["value"].s());

    assert_eq!("$Customers(product_price: 73.5)", res_obj["facet_counts"][0]["counts"][3]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][3]["count"]);
    assert_eq!("73.5", res_obj["facet_counts"][0]["counts"][3]["value"].s());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(id: *)")),
        (&*("facet_by"), &*("$Customers(product_price(sort_by: product_price:asc))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);

    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(1 as usize, res_obj["facet_counts"].size());
    assert_eq!(4 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Customers(product_price)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!("73.5", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("75", res_obj["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("140", res_obj["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!("143", res_obj["facet_counts"][0]["counts"][3]["value"].s());

    let mut symlink_op = env.upsert_symlink("Customers_alias", "Customers");
    assert!(symlink_op.ok(), "{}", symlink_op.error());
    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers_alias(id: *)")),
        (&*("facet_by"), &*("$Customers_alias(product_price(sort_by: product_price:desc))")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);

    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!(1 as usize, res_obj["facet_counts"].size());
    assert_eq!(4 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Customers_alias(product_price)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!("143", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("140", res_obj["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("75", res_obj["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!("73.5", res_obj["facet_counts"][0]["counts"][3]["value"].s());
}

#[test]
fn PinnedHitsPreserveReferenceFacetIdentity() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut listings_schema = parse(
        r#"{
        "name": "listings",
        "fields": [
            {"name": "listing_id", "type": "string"},
            {"name": "title", "type": "string"},
            {"name": "is_hidden", "type": "int32"}
        ]
    }"#,
    );
    let mut listings_create_op = env.create_collection_json(listings_schema.clone());
    assert!(listings_create_op.ok(), "{}", listings_create_op.error());

    let mut listings: Vec<Value> = vec![
        parse(r#"{"id":"l1", "listing_id":"l1", "title":"backpack red", "is_hidden":0}"#),
        parse(r#"{"id":"l2", "listing_id":"l2", "title":"backpack blue", "is_hidden":0}"#),
        parse(r#"{"id":"l3", "listing_id":"l3", "title":"backpack green", "is_hidden":0}"#),
    ];
    for listing in listings.iter() {
        let mut add_op = listings_create_op.get().add(listing.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut offers_schema = parse(
        r#"{
        "name": "offers",
        "fields": [
            {"name": "listing_ref", "type": "string", "reference": "listings.listing_id"},
            {"name": "in_stock", "type": "bool"},
            {"name": "price", "type": "int32", "facet": true}
        ]
    }"#,
    );
    let mut offers_create_op = env.create_collection_json(offers_schema.clone());
    assert!(offers_create_op.ok(), "{}", offers_create_op.error());

    let mut offers: Vec<Value> = vec![
        parse(r#"{"listing_ref":"l1", "in_stock":true, "price":10}"#),
        parse(r#"{"listing_ref":"l2", "in_stock":true, "price":20}"#),
        parse(r#"{"listing_ref":"l3", "in_stock":true, "price":30}"#),
    ];
    for offer in offers.iter() {
        let mut add_op = offers_create_op.get().add(offer.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("listings")),
        (&*("q"), &*("backpack")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*("$offers(in_stock:=true && price:>0) && is_hidden:=0")),
        (&*("facet_by"), &*("$offers(price)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"]);
    assert_eq!("$offers(price)", res_obj["facet_counts"][0]["field_name"]);
    assert_eq!(3 as usize, res_obj["facet_counts"][0]["counts"].size());
    let mut facet_counts: std::collections::BTreeMap<String, i64> = Default::default();
    for count in res_obj["facet_counts"][0]["counts"].iter() {
        facet_counts.insert((count["value"].s()).to_string(), (count["count"].i()).into());
    }
    assert_eq!(1, facet_counts["10"]);
    assert_eq!(1, facet_counts["20"]);
    assert_eq!(1, facet_counts["30"]);
    assert_float_eq(20.0, res_obj["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(10.0, res_obj["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(30.0, res_obj["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(60.0, res_obj["facet_counts"][0]["stats"]["sum"].f());
    assert_eq!(3, res_obj["facet_counts"][0]["stats"]["total_values"].i());

    req_params.insert(("pinned_hits").to_string(), ("l1:1,l2:2").into());
    req_params.insert(("filter_curated_hits").to_string(), ("true").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
}

#[test]
fn PinnedReferenceFacetMetadataEdgeCases() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut listings_schema = parse(
        r#"{
        "name": "listings",
        "fields": [
            {"name": "listing_id", "type": "string"},
            {"name": "title", "type": "string"},
            {"name": "is_hidden", "type": "int32"},
            {"name": "price", "type": "int32", "facet": true}
        ]
    }"#,
    );
    let mut listings_create_op = env.create_collection_json(listings_schema.clone());
    assert!(listings_create_op.ok(), "{}", listings_create_op.error());

    let mut listings: Vec<Value> = vec![
        parse(r#"{"id":"l1", "listing_id":"l1", "title":"backpack red", "is_hidden":0, "price":1010}"#),
        parse(r#"{"id":"l2", "listing_id":"l2", "title":"backpack blue", "is_hidden":0, "price":1020}"#),
        parse(r#"{"id":"l3", "listing_id":"l3", "title":"backpack green", "is_hidden":0, "price":1030}"#),
        parse(r#"{"id":"l4", "listing_id":"l4", "title":"backpack yellow", "is_hidden":0, "price":1040}"#),
        parse(r#"{"id":"l5", "listing_id":"l5", "title":"backpack black", "is_hidden":1, "price":1050}"#),
    ];
    for listing in listings.iter() {
        let mut add_op = listings_create_op.get().add(listing.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut offers_schema = parse(
        r#"{
        "name": "offers",
        "fields": [
            {"name": "listing_ref", "type": "string", "reference": "listings.listing_id"},
            {"name": "in_stock", "type": "bool"},
            {"name": "price", "type": "int32", "facet": true},
            {"name": "seller", "type": "string", "facet": true}
        ]
    }"#,
    );
    let mut offers_create_op = env.create_collection_json(offers_schema.clone());
    assert!(offers_create_op.ok(), "{}", offers_create_op.error());

    let mut offers: Vec<Value> = vec![
        parse(r#"{"listing_ref":"l1", "in_stock":true, "price":10, "seller":"s1"}"#),
        parse(r#"{"listing_ref":"l2", "in_stock":true, "price":20, "seller":"s2"}"#),
        parse(r#"{"listing_ref":"l3", "in_stock":true, "price":30, "seller":"s3"}"#),
        parse(r#"{"listing_ref":"l4", "in_stock":false, "price":40, "seller":"s4"}"#),
        parse(r#"{"listing_ref":"l5", "in_stock":true, "price":50, "seller":"s5"}"#),
    ];
    for offer in offers.iter() {
        let mut add_op = offers_create_op.get().add(offer.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    assert!(env.upsert_symlink("offers_alias", "offers").ok());

    let mut req_params = params(&[
        (&*("collection"), &*("listings")),
        (&*("q"), &*("backpack")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*("$offers(in_stock:=true && price:>0) && is_hidden:=0")),
        (&*("facet_by"), &*("price, $offers_alias(price, seller)")),
        (&*("pinned_hits"), &*("l1:1,l2:2")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let assert_mixed_result = |result: Value| {
        assert_eq!(3, result["found"]);
        assert_eq!(3 as usize, result["hits"].size());
        assert_eq!("l1", result["hits"][0]["document"]["id"]);
        assert_eq!("l2", result["hits"][1]["document"]["id"]);
        assert_eq!("l3", result["hits"][2]["document"]["id"]);
        assert_eq!(3 as usize, result["facet_counts"].size());
        assert_eq!("price", result["facet_counts"][0]["field_name"]);
        assert_eq!("$offers_alias(price)", result["facet_counts"][1]["field_name"]);
        assert_eq!("$offers_alias(seller)", result["facet_counts"][2]["field_name"]);

        let mut local_prices: std::collections::BTreeMap<String, i64> = Default::default();
        for count in result["facet_counts"][0]["counts"].iter() {
            local_prices.insert((count["value"].s()).to_string(), (count["count"].i()).into());
        }
        assert_eq!(3 as usize, local_prices.size());
        assert_eq!(1, local_prices["1010"]);
        assert_eq!(1, local_prices["1020"]);
        assert_eq!(1, local_prices["1030"]);

        let mut offer_prices: std::collections::BTreeMap<String, i64> = Default::default();
        for count in result["facet_counts"][1]["counts"].iter() {
            offer_prices.insert((count["value"].s()).to_string(), (count["count"].i()).into());
        }
        assert_eq!(3 as usize, offer_prices.size());
        assert_eq!(1, offer_prices["10"]);
        assert_eq!(1, offer_prices["20"]);
        assert_eq!(1, offer_prices["30"]);

        let mut sellers: std::collections::BTreeMap<String, i64> = Default::default();
        for count in result["facet_counts"][2]["counts"].iter() {
            sellers.insert((count["value"].s()).to_string(), (count["count"].i()).into());
        }
        assert_eq!(3 as usize, sellers.size());
        assert_eq!(1, sellers["s1"]);
        assert_eq!(1, sellers["s2"]);
        assert_eq!(1, sellers["s3"]);
    };

    for filter_curated_hits in ["true", "false"] {
        req_params.insert("filter_curated_hits".to_string(), filter_curated_hits.to_string());
        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());
        assert_mixed_result(parse(&json_res));
    }

    req_params.insert(("filter_curated_hits").to_string(), ("true").into());
    req_params.insert(
        ("filter_by").to_string(),
        ("$offers(in_stock:=true && price:>0) && is_hidden:=0 && listing_id:!=l3").into(),
    );
    let mut pinned_only_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(pinned_only_op.ok(), "{}", pinned_only_op.error());
    let mut pinned_only_result = parse(&json_res);
    assert_eq!(2, pinned_only_result["found"]);
    assert_eq!(2 as usize, pinned_only_result["hits"].size());
    assert_eq!("l1", pinned_only_result["hits"][0]["document"]["id"]);
    assert_eq!("l2", pinned_only_result["hits"][1]["document"]["id"]);
    assert_eq!("price", pinned_only_result["facet_counts"][0]["field_name"]);
    assert_eq!("$offers_alias(price)", pinned_only_result["facet_counts"][1]["field_name"]);
    assert_eq!("$offers_alias(seller)", pinned_only_result["facet_counts"][2]["field_name"]);
    assert_eq!(2 as usize, pinned_only_result["facet_counts"][1]["counts"].size());
    assert_float_eq(15.0, pinned_only_result["facet_counts"][1]["stats"]["avg"].f());
    assert_float_eq(10.0, pinned_only_result["facet_counts"][1]["stats"]["min"].f());
    assert_float_eq(20.0, pinned_only_result["facet_counts"][1]["stats"]["max"].f());
    assert_float_eq(30.0, pinned_only_result["facet_counts"][1]["stats"]["sum"].f());
    assert_eq!(2, pinned_only_result["facet_counts"][1]["stats"]["total_values"].i());
}

#[test]
fn GroupByWithVectorQueryDoesNotLeakReferenceFacets() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
            "name": "Products",
            "fields": [
                {"name": "product_id", "type": "string"},
                {"name": "product_group", "type": "string", "facet": true},
                {"name": "vec", "type": "float[]", "num_dim": 3}
            ]
        }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
            "product_id": "product_a",
            "product_group": "group_a",
            "vec": [0.1, 0.2, 0.3]
        }"#,
        ),
        parse(
            r#"{
            "product_id": "product_b",
            "product_group": "group_b",
            "vec": [0.6, 0.7, 0.8]
        }"#,
        ),
    ];

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
            "name": "Customers",
            "fields": [
                {"name": "customer_id", "type": "string"},
                {"name": "customer_name", "type": "string", "facet": true},
                {"name": "product_id", "type": "string", "reference": "Products.product_id"}
            ]
        }"#,
    );

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    documents = vec![
        parse(
            r#"{
            "customer_id": "customer_a",
            "customer_name": "Joe",
            "product_id": "product_a"
        }"#,
        ),
        parse(
            r#"{
            "customer_id": "customer_a",
            "customer_name": "Joe",
            "product_id": "product_b"
        }"#,
        ),
    ];

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (&*("facet_by"), &*("$Customers(customer_name)")),
        (&*("vector_query"), &*("vec:([0.3,0.4,0.5], distance_threshold:0.0)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"]);
    assert_eq!(0 as usize, res_obj["hits"].size());
    assert_eq!(1 as usize, res_obj["facet_counts"].size());
    assert_eq!("$Customers(customer_name)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(0 as usize, res_obj["facet_counts"][0]["counts"].size());

    req_params.insert(("group_by").to_string(), ("product_group").into());
    req_params.insert(("group_limit").to_string(), ("1").into());

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"]);
    assert_eq!(0, res_obj["found_docs"]);
    assert_eq!(0 as usize, res_obj["grouped_hits"].size());
    assert_eq!(1 as usize, res_obj["facet_counts"].size());
    assert_eq!("$Customers(customer_name)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(0 as usize, res_obj["facet_counts"][0]["counts"].size());
}

#[test]
fn FacetByReferenceExtended() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
            "name": "Students",
            "fields": [
                {"name": "student_id", "type": "string"},
                {"name": "student_name", "type": "string", "facet":true}
            ]
        }"#,
    );

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
            "student_id": "1",
            "student_name": "Joe"
        }"#,
        ),
        parse(
            r#"{
            "student_id": "2",
            "student_name": "Ben"
        }"#,
        ),
        parse(
            r#"{
            "student_id": "3",
            "student_name": "Dan"
        }"#,
        ),
        parse(
            r#"{
            "student_id": "4",
            "student_name": "Rob"
        }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
            "name": "Grades",
            "fields": [
                {"name": "student_id", "type": "string", "reference": "Students.student_id"},
                {"name": "grade", "type": "int32", "facet":true}
            ]
        }"#,
    );

    documents = vec![
        parse(
            r#"{
            "student_id": "1",
            "grade": 78
        }"#,
        ),
        parse(
            r#"{
            "student_id": "2",
            "grade": 82
        }"#,
        ),
        parse(
            r#"{
            "student_id": "3",
            "grade": 67
        }"#,
        ),
        parse(
            r#"{
            "student_id": "4",
            "grade": 91
        }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Students")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Grades(student_id: 3)")),
        (&*("facet_by"), &*("$Grades(grade(A:[80, 100], B:[60, 80], C:[40, 60]))")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][0]["document"]["student_id"]);

    assert_eq!(1 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Grades(grade)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("B", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("$Grades(grade: [60..80])", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());

    req_params = params(&[
        (&*("collection"), &*("Students")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Grades(student_id: 4)")),
        (&*("facet_by"), &*("$Grades(grade(A+:[80, ]))")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("3", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("4", res_obj["hits"][0]["document"]["student_id"]);

    assert_eq!(1 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Grades(grade)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("A+", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("$Grades(grade: >=80)", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());

    req_params = params(&[
        (&*("collection"), &*("Students")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Grades(student_id: 3)")),
        (&*("facet_by"), &*("$Grades(grade(C:[ ,70]))")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][0]["document"]["student_id"]);

    assert_eq!(1 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Grades(grade)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("C", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("$Grades(grade: <=70)", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());

    schema_json = parse(
        r#"{
            "name": "Subjects",
            "enable_nested_fields": true,
            "fields": [
                {"name": "student_id", "type": "string", "reference": "Students.student_id", "facet":true},
                {"name": "electives", "type": "object", "facet":true},
                {"name": "electives.*", "type": "auto", "facet":true}
            ]
        }"#,
    );

    documents = vec![
        parse(
            r#"{
            "student_id": "1",
            "electives" : {
                "Design_of_Machines" : true,
                "Motor_Mechanics" : true,
                "Engine_Creations" : false,
                "grade": 87,
                "merit_rank": 3
            }
        }"#,
        ),
        parse(
            r#"{
            "student_id": "2",
            "electives" : {
                "Design_of_Machines" : true,
                "Motor_Mechanics" : false,
                "Engine_Creations" : true,
                "grade": 97,
                "merit_rank": 1
            }
        }"#,
        ),
        parse(
            r#"{
            "student_id": "3",
            "electives" : {
                "Design_of_Machines" : false,
                "Motor_Mechanics" : true,
                "Engine_Creations" : true,
                "grade": 81,
                "merit_rank": 3
            }
        }"#,
        ),
        parse(
            r#"{
            "student_id": "4",
            "electives" : {
                "Design_of_Machines" : true,
                "Motor_Mechanics" : false,
                "Engine_Creations" : true,
                "grade": 79,
                "merit_rank":2
            }
        }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Students")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Subjects(electives.Design_of_Machines : true)")),
        (&*("facet_by"), &*("$Subjects(student_id(sort_by:_alpha:desc))")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"]);
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("3", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);

    assert_eq!(3 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Subjects(student_id)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("4", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("$Subjects(student_id: `4`)", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("2", res_obj["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("$Subjects(student_id: `2`)", res_obj["facet_counts"][0]["counts"][1]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("1", res_obj["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!("$Subjects(student_id: `1`)", res_obj["facet_counts"][0]["counts"][2]["facet_filter"].s());

    req_params = params(&[
        (&*("collection"), &*("Students")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$Subjects(electives.Design_of_Machines : true)")),
        (&*("facet_by"), &*("$Subjects(electives.grade(sort_by:electives.merit_rank:asc))")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"]);
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("3", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);

    assert_eq!(3 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!("$Subjects(electives.grade)", res_obj["facet_counts"][0]["field_name"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("97", res_obj["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("$Subjects(electives.grade: 97)", res_obj["facet_counts"][0]["counts"][0]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("79", res_obj["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("$Subjects(electives.grade: 79)", res_obj["facet_counts"][0]["counts"][1]["facet_filter"].s());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("87", res_obj["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!("$Subjects(electives.grade: 87)", res_obj["facet_counts"][0]["counts"][2]["facet_filter"].s());
}

#[test]
fn AlterReferenceField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name":  "books",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "title": "Famous Five",
                "author_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "title": "Space War Blues",
                "author_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "title": "12:01 PM",
                "author_id": "1"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();
    for json in documents.iter() {
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "first_name": "William",
                "last_name": "Shakespeare"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut collection_summary = coll.get_summary_json();
    assert_eq!("books", collection_summary["name"]);
    assert_eq!(3, collection_summary["num_documents"].i());
    assert_eq!(2 as usize, collection_summary["fields"].size());
    assert_eq!("title", collection_summary["fields"][0]["name"]);
    assert_eq!("author_id", collection_summary["fields"][1]["name"]);
    assert_eq!("authors.id", collection_summary["fields"][1]["reference"]);

    let mut schema = coll.get_schema();
    assert_eq!(1, schema.count("author_id"));

    let mut reference_fields = coll.get_reference_fields();
    assert_eq!(1, reference_fields.count("author_id"));

    let mut doc = coll.get("0").get();
    assert_eq!(1, doc.count("author_id_sequence_id"));

    let mut req_params = params(&[
        (&*("collection"), &*("books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$authors(id:1)")),
        (&*("include_fields"), &*("$authors(name) as author_name")),
    ]);
    let mut now_ts = now_micros_i64();
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);

    let mut alter_schema = parse(
        r#"{
        "fields":[
            {"name": "author_id", "drop": true }
        ]
    }"#,
    );

    let mut op = coll.alter(&mut alter_schema);
    if !op.ok() {
        FAIL();
    }

    collection_summary = coll.get_summary_json();

    assert_eq!("books", collection_summary["name"]);
    assert_eq!(3, collection_summary["num_documents"].i());
    assert_eq!(1 as usize, collection_summary["fields"].size());
    assert_eq!("title", collection_summary["fields"][0]["name"]);

    schema = coll.get_schema();
    assert_eq!(0, schema.count("author_id"));

    reference_fields = coll.get_reference_fields();
    assert_eq!(0, reference_fields.count("author_id"));

    req_params = params(&[
        (&*("collection"), &*("books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$authors(id:1)")),
        (&*("include_fields"), &*("$authors(name) as author_name")),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok()); //referenced field got removed so join won't work

    alter_schema = parse(
        r#"{
        "fields":[
            {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": true}
        ]
    }"#,
    );

    op = coll.alter(&mut alter_schema);
    if !op.ok() {
        FAIL();
    }

    collection_summary = coll.get_summary_json();

    assert_eq!("books", collection_summary["name"]);
    assert_eq!(3, collection_summary["num_documents"].i());
    assert_eq!(2 as usize, collection_summary["fields"].size());
    assert_eq!("title", collection_summary["fields"][0]["name"]);
    assert_eq!("author_id", collection_summary["fields"][1]["name"]);
    assert_eq!("authors.id", collection_summary["fields"][1]["reference"]);

    schema = coll.get_schema();
    assert_eq!(1, schema.count("author_id"));
    assert!(!schema["author_id"].reference.empty());
    assert_eq!("authors.id", schema["author_id"].reference);
    assert_eq!(schema.count("author_id_sequence_id"), 1);
    assert!(schema["author_id_sequence_id"].index);

    reference_fields = coll.get_reference_fields();
    assert_eq!(1, reference_fields.count("author_id"));
    assert_eq!(reference_fields["author_id"].collection, "authors");
    assert_eq!(reference_fields["author_id"].field, "id");

    doc = coll.get("0").get();
    assert_eq!(1, doc.count("author_id_sequence_id"));
    assert_eq!(0, doc["author_id_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("author_id_sequence_id", doc[".ref"][0]);

    req_params = params(&[
        (&*("collection"), &*("books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$authors(id:1)")),
        (&*("include_fields"), &*("$authors(name) as author_name")),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);

    alter_schema = parse(
        r#"{
        "fields":[
            {"name": "author_id", "drop": true },
            {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": true, "facet": true}
        ]
    }"#,
    );

    op = coll.alter(&mut alter_schema);
    if !op.ok() {
        FAIL();
    }

    collection_summary = coll.get_summary_json();

    assert_eq!("books", collection_summary["name"]);
    assert_eq!(3, collection_summary["num_documents"].i());
    assert_eq!(2 as usize, collection_summary["fields"].size());
    assert_eq!("title", collection_summary["fields"][0]["name"]);
    assert_eq!("author_id", collection_summary["fields"][1]["name"]);
    assert_eq!("authors.id", collection_summary["fields"][1]["reference"]);
    assert_eq!(true, collection_summary["fields"][1]["facet"].b());

    schema = coll.get_schema();
    assert_eq!(1, schema.count("author_id"));
    assert!(!schema["author_id"].reference.empty());
    assert_eq!("authors.id", schema["author_id"].reference);
    assert_eq!(schema.count("author_id_sequence_id"), 1);
    assert!(schema["author_id_sequence_id"].index);

    reference_fields = coll.get_reference_fields();
    assert_eq!(1, reference_fields.count("author_id"));
    assert_eq!(reference_fields["author_id"].collection, "authors");
    assert_eq!(reference_fields["author_id"].field, "id");

    doc = coll.get("0").get();
    assert_eq!(1, doc.count("author_id_sequence_id"));
    assert_eq!(0, doc["author_id_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("author_id_sequence_id", doc[".ref"][0]);

    req_params = params(&[
        (&*("collection"), &*("books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$authors(id:1)")),
        (&*("facet_by"), &*("author_id")),
        (&*("include_fields"), &*("$authors(name) as author_name")),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);

    assert_eq!(1 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!(2, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("1", res_obj["facet_counts"][0]["counts"][0]["value"].s());
}

#[test]
fn DropObjectFieldRemovesNestedReferenceMetadata() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut authors = collection_create_op.get();

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
    ];
    for json in documents.iter() {
        assert!(authors.add(json.dump()).ok());
    }

    schema_json = parse(
        r#"{
                "name": "books",
                "enable_nested_fields": true,
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author", "type": "object", "optional": true},
                    {"name": "author.id", "type": "string", "reference": "authors.id", "optional": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut books = collection_create_op.get();

    let mut add_op = books.add(
        r#"{
        "id": "0",
        "title": "Famous Five",
        "author": {
            "id": "0"
        }
    }"#,
    );
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc = books.get("0").get();
    assert_eq!(1, doc["author"].count("id"));
    assert_eq!(1, doc.count("author.id_sequence_id"));
    assert_eq!(0, doc["author.id_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("author.id_sequence_id", doc[".ref"][0]);

    let mut schema = books.get_schema();
    assert_eq!(1, schema.count("author"));
    assert_eq!(1, schema.count("author.id"));
    assert_eq!(1, schema.count("author.id_sequence_id"));

    let mut reference_fields = books.get_reference_fields();
    assert_eq!(1, reference_fields.count("author.id"));
    assert_eq!("authors", reference_fields["author.id"].collection);
    assert_eq!("id", reference_fields["author.id"].field);
    assert_eq!(1, books.get_object_reference_fields().count("author.id"));

    let mut alter_schema = parse(
        r#"{
        "fields": [
            {"name": "author", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = books.alter(&mut alter_schema);
    assert!(alter_op.ok(), "{}", alter_op.error());

    schema = books.get_schema();
    assert_eq!(1, schema.count("title"));
    assert_eq!(0, schema.count("author"));
    assert_eq!(0, schema.count("author.id"));
    assert_eq!(0, schema.count("author.id_sequence_id"));

    reference_fields = books.get_reference_fields();
    assert_eq!(0, reference_fields.count("author.id"));
    assert_eq!(0, books.get_object_reference_fields().count("author.id"));

    let mut collection_summary = books.get_summary_json();
    assert_eq!("books", collection_summary["name"]);
    assert_eq!(1 as usize, collection_summary["fields"].size());
    assert_eq!("title", collection_summary["fields"][0]["name"]);

    doc = books.get("0").get();
    assert_eq!(1, doc.count("author"));
    assert_eq!(1, doc["author"].count("id"));
    assert_eq!(0, doc.count("author.id_sequence_id"));
    assert_eq!(0, doc.count(".ref"));

    let mut referenced_in_op = env.is_referenced_in_with_lock("author", "books");
    assert!(!referenced_in_op.ok());
    assert_eq!("referenced_coll_name: `author` not found.", referenced_in_op.error());
}

#[test]
fn AlterReferenceFieldReindexesHelperIndexAcrossBatches() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut authors = collection_create_op.get();

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
    ];
    for json in documents.iter() {
        assert!(authors.add(json.dump()).ok());
    }

    schema_json = parse(
        r#"{
                "name": "authors_v2",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut authors_v2 = collection_create_op.get();

    documents = vec![
        parse(
            r#"{
                "id": "dummy_0",
                "first_name": "dummy",
                "last_name": "dummy"
            }"#,
        ),
        parse(
            r#"{
                "id": "dummy_1",
                "first_name": "dummy",
                "last_name": "dummy"
            }"#,
        ),
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
    ];
    for json in documents.iter() {
        assert!(authors_v2.add(json.dump()).ok());
    }

    assert_eq!(0, authors.doc_id_to_seq_id("0").get());
    assert_eq!(1, authors.doc_id_to_seq_id("1").get());
    assert_eq!(2, authors_v2.doc_id_to_seq_id("0").get());
    assert_eq!(3, authors_v2.doc_id_to_seq_id("1").get());

    schema_json = parse(
        r#"{
                "name": "books",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut books = collection_create_op.get();

    for i in 0..1005 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Book ", (i).to_string()));
        doc["author_id"] = json!((if i % 2 == 0 { "0" } else { "1" }));
        assert!(books.add(doc.dump()).ok());
    }

    let helper_filter_count = |filter_by: &str| {
        let mut filter_result = FilterResult::default();
        let mut filter_op = books.get_filter_ids_with_lock_opts(filter_by, &mut filter_result, false, true);
        if !filter_op.ok() {
            panic!("{}", filter_op.error());
            return 0;
        }
        return filter_result.count;
    };

    assert_eq!(503, helper_filter_count("author_id_sequence_id:0"));
    assert_eq!(502, helper_filter_count("author_id_sequence_id:1"));

    let mut alter_schema = parse(
        r#"{
        "fields":[
            {"name": "author_id", "drop": true},
            {"name": "author_id", "type": "string", "reference": "authors_v2.id", "async_reference": true, "facet": true}
        ]
    }"#,
    );

    let mut alter_op = books.alter(&mut alter_schema);
    assert!(alter_op.ok(), "{}", alter_op.error());

    let mut doc = books.get("0").get();
    assert_eq!(2, doc["author_id_sequence_id"]);
    doc = books.get("1").get();
    assert_eq!(3, doc["author_id_sequence_id"]);

    assert_eq!(0, helper_filter_count("author_id_sequence_id:0"));
    assert_eq!(0, helper_filter_count("author_id_sequence_id:1"));
    assert_eq!(503, helper_filter_count("author_id_sequence_id:2"));
    assert_eq!(502, helper_filter_count("author_id_sequence_id:3"));

    let mut req_params =
        params(&[(&*("collection"), &*("books")), (&*("q"), &*("*")), (&*("filter_by"), &*("$authors_v2(id:1)"))]);
    let mut now_ts = now_micros_i64();
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(502, res_obj["found"].i());
}

#[test]
fn AlterReferenceFieldReplacesReferenceMetadataAndBookkeeping() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "slug", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut authors = collection_create_op.get();

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "slug": "enid-blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "slug": "richard-lupoff"
            }"#,
        ),
    ];
    for json in documents.iter() {
        assert!(authors.add(json.dump()).ok());
    }

    schema_json = parse(
        r#"{
                "name": "authors_v2",
                "fields": [
                    {"name": "first_name", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut authors_v2 = collection_create_op.get();

    documents = vec![
        parse(
            r#"{
                "id": "dummy",
                "first_name": "dummy"
            }"#,
        ),
        parse(
            r#"{
                "id": "enid-blyton",
                "first_name": "Enid"
            }"#,
        ),
        parse(
            r#"{
                "id": "richard-lupoff",
                "first_name": "Richard"
            }"#,
        ),
    ];
    for json in documents.iter() {
        assert!(authors_v2.add(json.dump()).ok());
    }

    schema_json = parse(
        r#"{
                "name": "books",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author_id", "type": "string", "reference": "authors.slug", "async_reference": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut books = collection_create_op.get();

    documents = vec![
        parse(
            r#"{
                "id": "0",
                "title": "Famous Five",
                "author_id": "enid-blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "title": "Space War Blues",
                "author_id": "richard-lupoff"
            }"#,
        ),
    ];
    for json in documents.iter() {
        assert!(books.add(json.dump()).ok());
    }

    assert!(authors.is_referenced_in("books"));
    let mut authors_async_referenced_ins = authors.get_async_referenced_ins();
    assert_eq!(1, authors_async_referenced_ins.count("slug"));
    assert_eq!(1, authors_async_referenced_ins["slug"].count(reference_pair_t("books", "author_id")));
    assert!(!authors_v2.is_referenced_in("books"));

    let mut doc = books.get("0").get();
    assert_eq!(0, doc["author_id_sequence_id"]);

    doc = books.get("1").get();
    assert_eq!(1, doc["author_id_sequence_id"]);

    let mut alter_schema = parse(
        r#"{
        "fields":[
            {"name": "author_id", "drop": true},
            {"name": "author_id", "type": "string", "reference": "authors_v2.id", "async_reference": false}
        ]
    }"#,
    );

    let mut alter_op = books.alter(&mut alter_schema);
    assert!(alter_op.ok(), "{}", alter_op.error());

    let mut enid_ref_seq_id_op = authors_v2.doc_id_to_seq_id("enid-blyton");
    assert!(enid_ref_seq_id_op.ok(), "{}", enid_ref_seq_id_op.error());
    assert_eq!(1, enid_ref_seq_id_op.get());
    let mut richard_ref_seq_id_op = authors_v2.doc_id_to_seq_id("richard-lupoff");
    assert!(richard_ref_seq_id_op.ok(), "{}", richard_ref_seq_id_op.error());
    assert_eq!(2, richard_ref_seq_id_op.get());

    doc = books.get("0").get();
    assert_eq!(enid_ref_seq_id_op.get() as i64, doc["author_id_sequence_id"]);
    doc = books.get("1").get();
    assert_eq!(richard_ref_seq_id_op.get() as i64, doc["author_id_sequence_id"]);

    let mut schema = books.get_schema();
    assert_eq!(1, schema.count("author_id"));
    assert_eq!("authors_v2.id", schema["author_id"].reference);

    let mut reference_fields = books.get_reference_fields();
    assert_eq!(1, reference_fields.count("author_id"));
    assert_eq!("authors_v2", reference_fields["author_id"].collection);
    assert_eq!("id", reference_fields["author_id"].field);
    assert!(!reference_fields["author_id"].is_async);
    assert!(!reference_fields["author_id"].is_array);

    assert!(!authors.is_referenced_in("books"));
    authors_async_referenced_ins = authors.get_async_referenced_ins();
    assert_eq!(0, authors_async_referenced_ins.count("slug"));
    assert!(!env.is_referenced_in_with_lock("authors", "books").ok());

    assert!(authors_v2.is_referenced_in("books"));
    let mut authors_v2_async_referenced_ins = authors_v2.get_async_referenced_ins();
    assert_eq!(0, authors_v2_async_referenced_ins.count("id"));

    let mut referenced_in_op = env.is_referenced_in_with_lock("authors_v2", "books");
    assert!(referenced_in_op.ok(), "{}", referenced_in_op.error());
    let mut referenced_in = referenced_in_op.get();
    assert_eq!("books", referenced_in.collection);
    assert_eq!("author_id", referenced_in.field);
    assert_eq!("id", referenced_in.referenced_field_name);
    assert!(!referenced_in.is_async);

    let mut add_op = books.add(
        r#"{
        "id": "2",
        "title": "The Enchanted Wood",
        "author_id": "enid-blyton"
    }"#,
    );
    assert!(add_op.ok(), "{}", add_op.error());

    doc = books.get("2").get();
    assert_eq!(enid_ref_seq_id_op.get() as i64, doc["author_id_sequence_id"]);
}

#[test]
fn AlterArrayReferenceFieldReindexesHelperIndexAcrossBatches() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut authors = collection_create_op.get();

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
    ];
    for json in documents.iter() {
        assert!(authors.add(json.dump()).ok());
    }

    schema_json = parse(
        r#"{
                "name": "authors_v2",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut authors_v2 = collection_create_op.get();

    documents = vec![
        parse(
            r#"{
                "id": "dummy_0",
                "first_name": "dummy",
                "last_name": "dummy"
            }"#,
        ),
        parse(
            r#"{
                "id": "dummy_1",
                "first_name": "dummy",
                "last_name": "dummy"
            }"#,
        ),
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
    ];
    for json in documents.iter() {
        assert!(authors_v2.add(json.dump()).ok());
    }

    assert_eq!(0, authors.doc_id_to_seq_id("0").get());
    assert_eq!(1, authors.doc_id_to_seq_id("1").get());
    assert_eq!(2, authors_v2.doc_id_to_seq_id("0").get());
    assert_eq!(3, authors_v2.doc_id_to_seq_id("1").get());

    schema_json = parse(
        r#"{
                "name": "books",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author_ids", "type": "string[]", "reference": "authors.id", "async_reference": true}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut books = collection_create_op.get();

    for i in 0..1005 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Book ", (i).to_string()));
        doc["author_ids"] = json!(json!([(if i % 2 == 0 { "0" } else { "1" })]));
        assert!(books.add(doc.dump()).ok());
    }

    let related_ids_for_doc = |doc_id: &str| {
        let mut seq_id_op = books.doc_id_to_seq_id(doc_id);
        if !seq_id_op.ok() {
            panic!("{}", seq_id_op.error());
            return Vec::new();
        }

        let mut related_ids: Vec<u32> = vec![];
        let mut related_ids_op =
            books.get_related_parent_ids_with_lock("author_ids", [seq_id_op.get()], &mut related_ids);
        if !related_ids_op.ok() {
            panic!("{}", related_ids_op.error());
            return Vec::new();
        }

        return related_ids;
    };

    let mut doc = books.get("0").get();
    assert_eq!(1 as usize, doc["author_ids_sequence_id"].size());
    assert_eq!(0, doc["author_ids_sequence_id"][0]);
    let mut related_ids = related_ids_for_doc("0");
    assert_eq!(vec![0], related_ids);

    doc = books.get("1000").get();
    assert_eq!(1 as usize, doc["author_ids_sequence_id"].size());
    assert_eq!(0, doc["author_ids_sequence_id"][0]);
    related_ids = related_ids_for_doc("1000");
    assert_eq!(vec![0], related_ids);

    let mut alter_schema = parse(
        r#"{
        "fields":[
            {"name": "author_ids", "drop": true},
            {"name": "author_ids", "type": "string[]", "reference": "authors_v2.id", "async_reference": true}
        ]
    }"#,
    );

    let mut alter_op = books.alter(&mut alter_schema);
    assert!(alter_op.ok(), "{}", alter_op.error());

    doc = books.get("0").get();
    assert_eq!(1 as usize, doc["author_ids_sequence_id"].size());
    assert_eq!(2, doc["author_ids_sequence_id"][0]);
    related_ids = related_ids_for_doc("0");
    assert_eq!(vec![2], related_ids);

    doc = books.get("1").get();
    assert_eq!(1 as usize, doc["author_ids_sequence_id"].size());
    assert_eq!(3, doc["author_ids_sequence_id"][0]);
    related_ids = related_ids_for_doc("1");
    assert_eq!(vec![3], related_ids);

    doc = books.get("1000").get();
    assert_eq!(1 as usize, doc["author_ids_sequence_id"].size());
    assert_eq!(2, doc["author_ids_sequence_id"][0]);
    related_ids = related_ids_for_doc("1000");
    assert_eq!(vec![2], related_ids);

    doc = books.get("1001").get();
    assert_eq!(1 as usize, doc["author_ids_sequence_id"].size());
    assert_eq!(3, doc["author_ids_sequence_id"][0]);
    related_ids = related_ids_for_doc("1001");
    assert_eq!(vec![3], related_ids);
}

#[test]
fn AlteredReferenceFieldOnRestart() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name":  "books",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author_id", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "title": "Famous Five",
                "author_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "title": "Space War Blues",
                "author_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "title": "12:01 PM",
                "author_id": "1"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();
    for json in documents.iter() {
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "first_name": "William",
                "last_name": "Shakespeare"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut alter_schema = parse(
        r#"{
        "fields":[
            {"name": "author_id", "drop": true },
            {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": true}
        ]
    }"#,
    );

    let mut op = coll.alter(&mut alter_schema);
    if !op.ok() {
        FAIL();
    }

    let mut collection_summary = coll.get_summary_json();

    assert_eq!("books", collection_summary["name"]);
    assert_eq!(3, collection_summary["num_documents"].i());
    assert_eq!(2 as usize, collection_summary["fields"].size());
    assert_eq!("title", collection_summary["fields"][0]["name"]);
    assert_eq!("author_id", collection_summary["fields"][1]["name"]);
    assert_eq!("authors.id", collection_summary["fields"][1]["reference"]);

    let mut schema = coll.get_schema();
    assert_eq!(1, schema.count("author_id"));
    assert!(!schema["author_id"].reference.empty());
    assert_eq!("authors.id", schema["author_id"].reference);
    assert_eq!(schema.count("author_id_sequence_id"), 1);
    assert!(schema["author_id_sequence_id"].index);

    let mut reference_fields = coll.get_reference_fields();
    assert_eq!(1, reference_fields.count("author_id"));
    assert_eq!(reference_fields["author_id"].collection, "authors");
    assert_eq!(reference_fields["author_id"].field, "id");

    let mut doc = coll.get("0").get();
    assert_eq!(1, doc.count("author_id_sequence_id"));
    assert_eq!(0, doc["author_id_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("author_id_sequence_id", doc[".ref"][0]);

    let mut req_params = params(&[
        (&*("collection"), &*("books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$authors(id:1)")),
        (&*("include_fields"), &*("$authors(name) as author_name")),
    ]);
    let mut now_ts = now_micros_i64();
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);

    drop(collection_create_op);
    drop(coll);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}
    assert!(load_op.ok(), "{}", load_op.error());

    let mut coll = env.get_collection("books").unwrap();
    doc = coll.get("0").get();
    assert_eq!(1, doc.count("author_id_sequence_id"));
    assert_eq!(0, doc["author_id_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("author_id_sequence_id", doc[".ref"][0]);

    req_params = params(&[
        (&*("collection"), &*("books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$authors(id:1)")),
        (&*("include_fields"), &*("$authors(name) as author_name")),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);

    alter_schema = parse(
        r#"{
        "fields":[
            {"name": "author_id", "drop": true },
            {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": false}
        ]
    }"#,
    );

    op = coll.alter(&mut alter_schema);
    if !op.ok() {
        FAIL();
    }

    collection_summary = coll.get_summary_json();

    assert_eq!("books", collection_summary["name"]);
    assert_eq!(3, collection_summary["num_documents"].i());
    assert_eq!(2 as usize, collection_summary["fields"].size());
    assert_eq!("title", collection_summary["fields"][0]["name"]);
    assert_eq!("author_id", collection_summary["fields"][1]["name"]);
    assert_eq!("authors.id", collection_summary["fields"][1]["reference"]);

    schema = coll.get_schema();
    assert_eq!(1, schema.count("author_id"));
    assert!(!schema["author_id"].reference.empty());
    assert_eq!("authors.id", schema["author_id"].reference);
    assert_eq!(schema.count("author_id_sequence_id"), 1);
    assert!(schema["author_id_sequence_id"].index);

    reference_fields = coll.get_reference_fields();
    assert_eq!(1, reference_fields.count("author_id"));
    assert_eq!(reference_fields["author_id"].collection, "authors");
    assert_eq!(reference_fields["author_id"].field, "id");

    doc = coll.get("0").get();
    assert_eq!(1, doc.count("author_id_sequence_id"));
    assert_eq!(0, doc["author_id_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("author_id_sequence_id", doc[".ref"][0]);

    req_params = params(&[
        (&*("collection"), &*("books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$authors(id:1)")),
        (&*("include_fields"), &*("$authors(name) as author_name")),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);

    drop(coll);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}
    assert!(load_op.ok(), "{}", load_op.error());

    let mut coll = env.get_collection("books").unwrap();
    doc = coll.get("0").get();
    assert_eq!(1, doc.count("author_id_sequence_id"));
    assert_eq!(0, doc["author_id_sequence_id"]);
    assert_eq!(1, doc.count(".ref"));
    assert_eq!(1 as usize, doc[".ref"].size());
    assert_eq!("author_id_sequence_id", doc[".ref"][0]);

    req_params = params(&[
        (&*("collection"), &*("books")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$authors(id:1)")),
        (&*("include_fields"), &*("$authors(name) as author_name")),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
}

#[test]
fn RelatedDocsCount() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:=customer_a)")),
        (
            &*("include_fields"),
            &*("*, $Customers(*, strategy:nest_array, related_docs_count:product_count) as Customers"),
        ),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][0]["document"]["product_count"].i());
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(1, res_obj["hits"][1]["document"]["product_count"].i());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(id:*)")),
        (
            &*("include_fields"),
            &*("$Customers(customer_id, customer_name, related_docs_count:product_count, strategy:nest_array) as Customers"),
        ),
        (&*("exclude_fields"), &*("embedding")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(2, res_obj["hits"][0]["document"]["product_count"].i());
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(2, res_obj["hits"][1]["document"]["product_count"].i());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("product_name")),
        (&*("filter_by"), &*("$Customers(customer_id:*)")),
        (
            &*("include_fields"),
            &*("*, $Customers(*, strategy:nest_array, related_doc_count:product_count) as Customers"),
        ),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Unknown reference `include_fields` parameter: `related_doc_count`.", search_op.error());
}

#[test]
fn IncludeFieldsSortLimit() {
    let env = Env::new();
    setup_include_exclude(&env);
    let products = env.get_collection("Products").unwrap();
    let customers = env.get_collection("Customers").unwrap();
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let now_ts = 0i64;
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name":  "books",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": true, "facet": true},
                    {"name": "in_stock", "type": "bool"},
                    {"name": "popularity", "type": "float"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "title": "Famous Five",
                "author_id": "0",
                "in_stock": true,
                "popularity": 4.1
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "title": "Space War Blues",
                "author_id": "1",
                "in_stock": true,
                "popularity": 3.5
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "title": "12:01 PM",
                "author_id": "0",
                "in_stock": false,
                "popularity": 4.6
            }"#,
        ),
        parse(
            r#"{
                "id": "3",
                "title": "Vikings",
                "author_id": "1",
                "in_stock": true,
                "popularity": 3.8
            }"#,
        ),
        parse(
            r#"{
                "id": "4",
                "title": "Midnight Summer",
                "author_id": "1",
                "in_stock": true,
                "popularity": 4.4
            }"#,
        ),
        parse(
            r#"{
                "id": "5",
                "title": "Flamingo",
                "author_id": "1",
                "in_stock": false,
                "popularity": 4.8
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();
    for json in documents.iter() {
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "0",
                "first_name": "Enid",
                "last_name": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "first_name": "Richard",
                "last_name": "Lupoff"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "first_name": "William",
                "last_name": "Shakespeare"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("authors")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$books(id:*)")),
        (&*("include_fields"), &*("$books(*) as books")),
    ]);
    let mut now_ts = now_micros_i64();
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());

    assert_eq!("1", res_obj["hits"][0]["document"]["books"][0]["author_id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][0]["id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][1]["author_id"]);
    assert_eq!("3", res_obj["hits"][0]["document"]["books"][1]["id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][2]["author_id"]);
    assert_eq!("4", res_obj["hits"][0]["document"]["books"][2]["id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][3]["author_id"]);
    assert_eq!("5", res_obj["hits"][0]["document"]["books"][3]["id"]);

    assert_eq!("0", res_obj["hits"][1]["document"]["books"][0]["author_id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["books"][0]["id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["books"][1]["author_id"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["books"][1]["id"]);

    req_params = params(&[
        (&*("collection"), &*("authors")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$books(id:*)")),
        (&*("include_fields"), &*("$books(*, sort_by:_seq_id:desc) as books")),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());

    assert_eq!(4 as usize, res_obj["hits"][0]["document"]["books"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][0]["author_id"]);
    assert_eq!("5", res_obj["hits"][0]["document"]["books"][0]["id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][1]["author_id"]);
    assert_eq!("4", res_obj["hits"][0]["document"]["books"][1]["id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][2]["author_id"]);
    assert_eq!("3", res_obj["hits"][0]["document"]["books"][2]["id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][3]["author_id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][3]["id"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["books"].size());
    assert_eq!("0", res_obj["hits"][1]["document"]["books"][0]["author_id"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["books"][0]["id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["books"][1]["author_id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["books"][1]["id"]);

    req_params = params(&[
        (&*("collection"), &*("authors")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$books(id:*)")),
        (&*("include_fields"), &*("$books(*, sort_by:_seq_id:desc, limit:2) as books")),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());

    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["books"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][0]["author_id"]);
    assert_eq!("5", res_obj["hits"][0]["document"]["books"][0]["id"]);
    assert_eq!("1", res_obj["hits"][0]["document"]["books"][1]["author_id"]);
    assert_eq!("4", res_obj["hits"][0]["document"]["books"][1]["id"]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["books"].size());
    assert_eq!("0", res_obj["hits"][1]["document"]["books"][0]["author_id"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["books"][0]["id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["books"][1]["author_id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["books"][1]["id"]);

    req_params = params(&[
        (&*("collection"), &*("authors")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$books(id:*)")),
        (
            &*("include_fields"),
            &*("$books(*, sort_by:_eval(in_stock:true):desc, popularity:desc, strategy:merge) as books"),
        ),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());

    assert_eq!(4 as usize, res_obj["hits"][0]["document"]["books.in_stock"].size());
    assert_eq!(true, res_obj["hits"][0]["document"]["books.in_stock"][0].b());
    assert_eq!(true, res_obj["hits"][0]["document"]["books.in_stock"][1].b());
    assert_eq!(true, res_obj["hits"][0]["document"]["books.in_stock"][2].b());
    assert_eq!(false, res_obj["hits"][0]["document"]["books.in_stock"][3].b());

    assert_eq!(4 as usize, res_obj["hits"][0]["document"]["books.popularity"].size());
    assert_eq!(4.4, res_obj["hits"][0]["document"]["books.popularity"][0].f());
    assert_eq!(3.8, res_obj["hits"][0]["document"]["books.popularity"][1].f());
    assert_eq!(3.5, res_obj["hits"][0]["document"]["books.popularity"][2].f());
    assert_eq!(4.8, res_obj["hits"][0]["document"]["books.popularity"][3].f());

    req_params = params(&[
        (&*("collection"), &*("authors")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$books(id:*)")),
        (
            &*("include_fields"),
            &*("$books(*, sort_by:_eval([(in_stock:true):1, (popularity:>4):2], mode:sum):desc, strategy:merge, limit:2) as books"),
        ),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());

    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["books.id"].size());
    assert_eq!("4", res_obj["hits"][0]["document"]["books.id"][0]);
    assert_eq!("5", res_obj["hits"][0]["document"]["books.id"][1]);

    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["books.id"].size());
    assert_eq!("0", res_obj["hits"][1]["document"]["books.id"][0]);
    assert_eq!("2", res_obj["hits"][1]["document"]["books.id"][1]);

    req_params = params(&[
        (&*("collection"), &*("authors")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$books(id:*)")),
        (
            &*("include_fields"),
            &*("$books(*, sort_by:_eval(in_stock:true):asc, popularity:asc, strategy:merge, limit:1) as books"),
        ),
    ]);
    now_ts = now_micros_i64();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());

    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["books.in_stock"].size());
    assert_eq!(false, res_obj["hits"][0]["document"]["books.in_stock"][0].b());

    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["books.popularity"].size());
    assert_eq!(4.8, res_obj["hits"][0]["document"]["books.popularity"][0].f());

    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["books.in_stock"].size());
    assert_eq!(false, res_obj["hits"][1]["document"]["books.in_stock"][0].b());

    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["books.popularity"].size());
    assert_eq!(4.6, res_obj["hits"][1]["document"]["books.popularity"][0].f());
}

#[test]
fn SortLimitByNestedReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "products",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "title": "shampoo"
            }"#,
        ),
        parse(
            r#"{
                "title": "soap"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "product_variants",
                "fields": [
                    {"name": "title", "type": "string", "sort": true},
                    {"name": "product_id", "type": "string", "reference": "products.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "title": "panteen",
                "product_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "title": "loreal",
                "product_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "title": "pears",
                "product_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "title": "lifebuoy",
                "product_id": "1"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "retailers",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "location", "type": "geopoint"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "title": "retailer 1",
                "location": [48.872576479306765, 2.332291112241466]
            }"#,
        ),
        parse(
            r#"{
                "title": "retailer 2",
                "location": [48.888286721920934, 2.342340862419206]
            }"#,
        ),
        parse(
            r#"{
                "title": "retailer 3",
                "location": [48.87538726829884, 2.296113163780903]
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "inventory",
                "fields": [
                    {"name": "qty", "type": "int32"},
                    {"name": "retailer_id", "type": "string", "reference": "retailers.id"},
                    {"name": "product_variant_id", "type": "string", "reference": "product_variants.id"}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "qty": "1",
                "retailer_id": "0",
                "product_variant_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "qty": "2",
                "retailer_id": "0",
                "product_variant_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "qty": "3",
                "retailer_id": "0",
                "product_variant_id": "2"
            }"#,
        ),
        parse(
            r#"{
                "qty": "4",
                "retailer_id": "0",
                "product_variant_id": "3"
            }"#,
        ),
        parse(
            r#"{
                "qty": "5",
                "retailer_id": "1",
                "product_variant_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "qty": "6",
                "retailer_id": "1",
                "product_variant_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "qty": "7",
                "retailer_id": "1",
                "product_variant_id": "2"
            }"#,
        ),
        parse(
            r#"{
                "qty": "8",
                "retailer_id": "1",
                "product_variant_id": "3"
            }"#,
        ),
        parse(
            r#"{
                "qty": "9",
                "retailer_id": "2",
                "product_variant_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "qty": "10",
                "retailer_id": "2",
                "product_variant_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "qty": "11",
                "retailer_id": "2",
                "product_variant_id": "2"
            }"#,
        ),
        parse(
            r#"{
                "qty": "12",
                "retailer_id": "2",
                "product_variant_id": "3"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut now_ts = now_micros_i64();
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut req_params = params(&[
        (&*("collection"), &*("products")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("$product_variants($inventory($retailers(location:(48.87538726829884, 2.296113163780903,1 km))))"),
        ),
        (
            &*("include_fields"),
            &*("$product_variants(id,$inventory(qty,sku,$retailers(id,title), sort_by:qty:desc), sort_by:title:desc, limit:1)"),
        ),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("soap", res_obj["hits"][0]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["product_variants"].size());

    assert_eq!("2", res_obj["hits"][0]["document"]["product_variants"][0]["id"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["product_variants"][0]["inventory"].size());
    assert_eq!(11, res_obj["hits"][0]["document"]["product_variants"][0]["inventory"]["qty"]);
    assert_eq!(2 as usize, res_obj["hits"][0]["document"]["product_variants"][0]["inventory"]["retailers"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["product_variants"][0]["inventory"]["retailers"]["id"]);
    assert_eq!("retailer 3", res_obj["hits"][0]["document"]["product_variants"][0]["inventory"]["retailers"]["title"]);

    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("shampoo", res_obj["hits"][1]["document"]["title"]);
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["product_variants"].size());

    assert_eq!("0", res_obj["hits"][1]["document"]["product_variants"][0]["id"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["product_variants"][0]["inventory"].size());
    assert_eq!(9, res_obj["hits"][1]["document"]["product_variants"][0]["inventory"]["qty"]);
    assert_eq!(2 as usize, res_obj["hits"][1]["document"]["product_variants"][0]["inventory"]["retailers"].size());
    assert_eq!("2", res_obj["hits"][1]["document"]["product_variants"][0]["inventory"]["retailers"]["id"]);
    assert_eq!("retailer 3", res_obj["hits"][1]["document"]["product_variants"][0]["inventory"]["retailers"]["title"]);
}

#[test]
fn MutualReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name":  "books",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "author_id", "type": "string", "reference": "authors.id", "async_reference": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "0",
                "title": "Famous Five",
                "author_id": "0"
            }"#,
        ),
        parse(
            r#"{
                "id": "1",
                "title": "Space War Blues",
                "author_id": "1"
            }"#,
        ),
        parse(
            r#"{
                "id": "2",
                "title": "12:01 PM",
                "author_id": "1"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"},
                    {"name": "books", "type": "string[]", "reference": "books.id"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(!collection_create_op.ok());
    assert_eq!(
        "Collections having reference to each other are not allowed. `authors` collection is referenced by `books` collection's `author_id` field.",
        collection_create_op.error()
    );

    schema_json = parse(
        r#"{
                "name": "authors",
                "fields": [
                    {"name": "first_name", "type": "string"},
                    {"name": "last_name", "type": "string"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "reference_field", "type": "string", "reference": "books.id"}
        ]
    }"#,
    );
    let mut coll = env.get_collection("authors").unwrap();
    let mut alter_op = coll.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Collections having reference to each other are not allowed. `authors` collection is referenced by `books` collection's `author_id` field.",
        alter_op.error()
    );

    assert_eq!(0, collection_create_op.get().get_schema().count("reference_field"));
}

#[test]
fn PinnedHitsShouldIncludeJoinedFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name":  "products",
                "fields": [
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "124",
                "name": "Product 1"
            }"#,
        ),
        parse(
            r#"{
                "id": "125",
                "name": "Product 2"
            }"#,
        ),
        parse(
            r#"{
                "id": "126",
                "name": "Product 3"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut products_coll = collection_create_op.get();
    for json in documents.iter() {
        let mut add_op = products_coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "product_data",
                "fields": [
                    {"name": "product_id", "type": "string", "reference": "products.id" },
                    {"name": "extra_data", "type": "string" }
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "id": "11",
                "product_id": "124",
                "extra_data": "Blyton"
            }"#,
        ),
        parse(
            r#"{
                "id": "22",
                "product_id": "125",
                "extra_data": "Lupoff"
            }"#,
        ),
        parse(
            r#"{
                "id": "33",
                "product_id": "126",
                "extra_data": "Shakespeare"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut product_data_coll = collection_create_op.get();
    for json in documents.iter() {
        let mut add_op = product_data_coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$product_data(id:*)")),
        (&*("pinned_hits"), &*("124:1")),
        (&*("filter_curated_hits"), &*("true")),
        (&*("include_fields"), &*("$product_data(*) as product_data")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("124", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(true, res_obj["hits"][0]["curated"].b());
    assert_eq!("11", res_obj["hits"][0]["document"]["product_data"]["id"]);
    assert_eq!("Blyton", res_obj["hits"][0]["document"]["product_data"]["extra_data"]);
}

#[test]
fn FixReferencesAtQueryTime() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2"
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4"
            }"#,
        ),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "async_reference": true}
                ]
            }"#,
    );
    documents = vec![
        parse(
            r#"{
                "customer_id": "customer_a",
                "product_price": 143,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_a",
                "product_price": 73.5,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "product_price": 75,
                "product_id": "product_a"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_b",
                "product_price": 140,
                "product_id": "product_b"
            }"#,
        ),
        parse(
            r#"{
                "customer_id": "customer_c",
                "product_price": 140,
                "product_id": "product_c"
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut customer_collection = collection_create_op.get();
    let mut customer_doc_ids: Vec<String> = strs(&["4", "3", "2", "1", "0"]);
    let mut ref_seq_ids: Vec<i64> = vec![u32::MAX as i64, 1, 0, 1, 0];
    for i in 0..customer_doc_ids.size() {
        let mut customer_doc = customer_collection.get(customer_doc_ids[i].as_str()).get();
        assert_eq!(ref_seq_ids[i], customer_doc["product_id_sequence_id"]);
    }

    let mut now_ts = now_micros_i64();
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("id, $Products(id)")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!("4", res_obj["hits"][0]["document"]["id"]);
    assert!(!res_obj["hits"][0]["document"].contains("Products"));
    assert_eq!("3", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["Products"]["id"]);
    assert_eq!("2", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][2]["document"]["Products"]["id"]);
    assert_eq!("1", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][3]["document"]["Products"]["id"]);
    assert_eq!("0", res_obj["hits"][4]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][4]["document"]["Products"]["id"]);

    let mut dirty_values = ("REJECT").to_string();
    let mut update_op = customer_collection.update_matching_filter(
        "id: != 0",
        r#"{"product_id_sequence_id": 1000}"#,
        &dirty_values,
        true,
        1000,
    );
    assert!(update_op.ok(), "{}", update_op.error());
    customer_doc_ids = strs(&["4", "3", "2", "1", "0"]);
    ref_seq_ids = vec![1000, 1000, 1000, 1000, 0];
    for i in 0..customer_doc_ids.size() {
        let mut customer_doc = customer_collection.get(customer_doc_ids[i].as_str()).get();
        assert_eq!(ref_seq_ids[i], customer_doc["product_id_sequence_id"]);
    }

    req_params = params(&[
        (&*("collection"), &*("Customers")),
        (&*("q"), &*("*")),
        (&*("include_fields"), &*("id, $Products(id)")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!("4", res_obj["hits"][0]["document"]["id"]);
    assert!(!res_obj["hits"][0]["document"].contains("Products"));
    assert_eq!("3", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["Products"]["id"]);
    assert_eq!("2", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][2]["document"]["Products"]["id"]);
    assert_eq!("1", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][3]["document"]["Products"]["id"]);
    assert_eq!("0", res_obj["hits"][4]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][4]["document"]["Products"]["id"]);

    customer_doc_ids = strs(&["4", "3", "2", "1", "0"]);
    ref_seq_ids = vec![u32::MAX as i64, 1, 0, 1, 0];
    for i in 0..4 {
        let mut customer_doc = customer_collection.get(customer_doc_ids[i].as_str()).get();
        assert_eq!(ref_seq_ids[i], customer_doc["product_id_sequence_id"]);
    }

    dirty_values = "REJECT".to_string();
    update_op = customer_collection.update_matching_filter(
        "id: != 0",
        r#"{"product_id_sequence_id": 1000}"#,
        &dirty_values,
        true,
        1000,
    );
    assert!(update_op.ok(), "{}", update_op.error());
    customer_doc_ids = strs(&["4", "3", "2", "1", "0"]);
    ref_seq_ids = vec![1000, 1000, 1000, 1000, 0];
    for i in 0..customer_doc_ids.size() {
        let mut customer_doc = customer_collection.get(customer_doc_ids[i].as_str()).get();
        assert_eq!(ref_seq_ids[i], customer_doc["product_id_sequence_id"]);
    }

    let mut embedded_params_union = vec![json!({}); 2];
    let mut searches = parse(
        r#"[
                    {
                        "collection": "Customers",
                        "q": "*",
                        "filter_by": "id:[3, 4]",
                        "include_fields": "id, $Products(id) "
                    },
                    {
                        "collection": "Customers",
                        "q": "*",
                        "filter_by": "id:[0, 1, 2]",
                        "include_fields": "id, $Products(id) "
                    }
                ]"#,
    );

    res_obj.clear();
    search_op = union_search!(env, req_params, embedded_params_union, searches, res_obj, now_ts);
    assert!(search_op.ok(), "{}", search_op.error());

    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!("4", res_obj["hits"][0]["document"]["id"]);
    assert!(!res_obj["hits"][0]["document"].contains("Products"));
    assert_eq!("3", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["Products"]["id"]);
    assert_eq!("2", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][2]["document"]["Products"]["id"]);
    assert_eq!("1", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][3]["document"]["Products"]["id"]);
    assert_eq!("0", res_obj["hits"][4]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][4]["document"]["Products"]["id"]);
}

#[test]
fn MultipleJoinsSameCollection() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut products_schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(products_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut products_collection = collection_create_op.get();

    for i in 0..5 {
        let mut product_doc = json!({});
        product_doc["product_id"] = json!(format!("{}{}", "product_", (i).to_string()));
        product_doc["product_name"] = json!(format!("{}{}", "item ", (i).to_string()));
        assert!(products_collection.add(product_doc.dump()).ok());
    }

    let mut customers_schema_json = parse(
        r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id"}
                ]
            }"#,
    );

    collection_create_op = env.create_collection_json(customers_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut customers_collection = collection_create_op.get();

    for i in 0..5 {
        let mut customer_doc = json!({});
        customer_doc["customer_id"] = json!(format!("{}{}", "customer_", (i).to_string()));
        customer_doc["product_id"] = json!(format!("{}{}", "product_", (i).to_string()));
        customer_doc["product_price"] = json!(if i >= 2 { 50.0 + i as f64 } else { 150.0 + i as f64 });
        assert!(customers_collection.add(customer_doc.dump()).ok());
    }

    let mut filter_query = ("$Customers(id:*) && $Customers(product_price:<100)").to_string();

    let mut result = search!(
        products_collection,
        "item",
        ["product_name"],
        filter_query,
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD
    )
    .get();

    assert_eq!(3, result["found"].i());
    assert_eq!(3 as usize, result["hits"].size());

    env.drop_collection("Customers");
    env.drop_collection("Products");
}

#[test]
fn FilterByReference_UsesMaterializedReferenceCount() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "productId", "type": "int32", "sort": true},
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut products_coll = collection_create_op.get();

    for i in 0..100 {
        let mut document = json!({});
        document["productId"] = json!(i);
        document["name"] = json!(format!("{}{}", "product ", (i).to_string()));
        let mut add_op = products_coll.add(document.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    schema_json = parse(
        r#"{
                "name": "ProductWarehouses",
                "fields": [
                    {"name": "productId", "type": "int32", "reference": "Products.productId",
                     "async_reference": true, "cascade_delete": false, "range_index": true, "sort": true},
                    {"name": "tags", "type": "string[]"}
                ]
            }"#,
    );
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut product_warehouses_coll = collection_create_op.get();

    for i in 0..100 {
        let mut document = json!({});
        document["productId"] = json!(i);
        document["tags"] = json!(json!([(if i < 50 { "left" } else { "right" })]));
        let mut add_op = product_warehouses_coll.add(document.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("ProductWarehouses")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("tags:!=left && tags:!=right")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();
    let mut now_ts = now_micros_i64();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"].i());
    assert!(res_obj["hits"].empty());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("$ProductWarehouses(tags:!=left && tags:!=right)")),
    ]);
    json_res.clear();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"].i());
    assert!(res_obj["hits"].empty());
}
