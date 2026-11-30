//! v31 `test/collection_join_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, unreachable_code, suspicious_double_ref_op, clippy::all)]

use ts_v31_tests::*;

/// `JoinIncludeExcludeFieldsTest::setupCollection`: its collections and documents, created in order.
fn setup_include_exclude(env: &Env) {
    env.set_model_dir(test_models_dir());
    let colls: Vec<(&str, Vec<&str>)> = vec![
        (r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string", "infix": true},
                    {"name": "product_description", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}},
                    {"name": "rating", "type": "int32"}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id"}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Users",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "user_name", "type": "string"}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Repos",
                "fields": [
                    {"name": "repo_id", "type": "string"},
                    {"name": "repo_content", "type": "string"},
                    {"name": "repo_stars", "type": "int32"},
                    {"name": "repo_is_private", "type": "bool"}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Links",
                "fields": [
                    {"name": "repo_id", "type": "string", "reference": "Repos.repo_id"},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Organizations",
                "fields": [
                    {"name": "org_id", "type": "string"},
                    {"name": "name", "type": "object"},
                    {"name": "name.first", "type": "string"},
                    {"name": "name.last", "type": "string"}
                ],
                "enable_nested_fields": true
            }"#, vec![
            r#"{
                "org_id": "org_a",
                "name": {
                    "first": "type",
                    "last": "sense"
                }
            }"#,
        ]),
        (r#"{
                "name": "Participants",
                "fields": [
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"},
                    {"name": "org_id", "type": "string", "reference": "Organizations.org_id"}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Customers_Optional_Reference",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product_price", "type": "float", "optional": true},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "optional": true}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Customers_Object_Optional_Reference",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string"},
                    {"name": "product", "type": "object", "optional": true},
                    {"name": "product.price", "type": "float", "optional": true},
                    {"name": "product.id", "type": "string", "reference": "Products.product_id", "optional": true}
                ],
                "enable_nested_fields": true
            }"#, vec![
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
        ]),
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
        (r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string", "sort": true, "infix": true},
                    {"name": "product_description", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Customers",
                "fields": [
                    {"name": "customer_id", "type": "string"},
                    {"name": "customer_name", "type": "string", "sort": true},
                    {"name": "product_price", "type": "float"},
                    {"name": "product_available", "type": "bool"},
                    {"name": "product_location", "type": "geopoint"},
                    {"name": "product_id", "type": "string", "reference": "Products.product_id", "sort": true}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Users",
                "fields": [
                    {"name": "user_id", "type": "string"},
                    {"name": "user_name", "type": "string", "sort": true}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Repos",
                "fields": [
                    {"name": "repo_id", "type": "string"},
                    {"name": "repo_content", "type": "string"},
                    {"name": "repo_stars", "type": "int32"},
                    {"name": "repo_is_private", "type": "bool"},
                    {"name": "repo_location", "type": "geopoint", "optional": true}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Links",
                "fields": [
                    {"name": "repo_id", "type": "string", "reference": "Repos.repo_id"},
                    {"name": "user_id", "type": "string", "reference": "Users.user_id"}
                ]
            }"#, vec![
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
        ]),
        (r#"{
                "name": "Structures",
                "fields": [
                    {"name": "id", "type": "string"},
                    {"name": "name", "type": "string", "sort": true}
                ]
            }"#, vec![
            r#"{ "id": "struct_a", "name": "foo" }"#,
            r#"{ "id": "struct_b", "name": "bar" }"#,
        ]),
        (r#"{
                "name": "Ads",
                "fields": [
                    {"name": "id", "type": "string"},
                    {"name": "structure", "type": "string", "reference": "Structures.id"}
                ]
            }"#, vec![
            r#"{ "id": "ad_a", "structure": "struct_b" }"#,
            r#"{ "id": "ad_b", "structure": "struct_a" }"#,
        ]),
        (r#"{
                "name": "Candidates",
                "fields": [
                   {"name": "structure", "type": "string", "reference": "Structures.id", "optional": true},
                   {"name": "ad", "type": "string", "reference": "Ads.id", "optional": true}
                ]
            }"#, vec![
            r#"{ "structure": "struct_b" }"#,
            r#"{ "ad": "ad_a" }"#,
            r#"{ "structure": "struct_a" }"#,
            r#"{ "ad": "ad_b" }"#,
        ]),
        (r#"{
                "name": "product",
                "fields": [
                    {"name": "entity_id", "type": "string"},
                    {"name": "name", "type": "string", "sort": true},
                    {"name": "location", "type": "geopoint", "optional": true}
                ]
            }"#, vec![
            r#"{"entity_id": "P0",  "name": "Generic brand Tablet", "location": [12.98973, 80.23095]}"#,
            r#"{"entity_id": "P1", "name": "Tablet from samsung"}"#,
            r#"{"entity_id": "P2", "name": "Tablet from apple", "location": [13.22112, 80.30511]}"#,
            r#"{"entity_id": "P3", "name": "Tablet from oppo", "location": [12.98973, 80.23095]}"#,
            r#"{"entity_id": "P4", "name": "Tablet from vivo"}"#,
            r#"{"entity_id": "P5", "name": "Phone from samsung"}"#,
            r#"{"entity_id": "P6", "name": "Tablet from xiaomi", "location": [13.12752, 79.90136]}"#,
        ]),
        (r#"{
                "name": "stock",
                "fields": [
                    {"name": "entity_id", "type": "string", "reference": "product.entity_id"},
                    {"name": "store_.*", "type": "bool", "sort": true}
                ]
            }"#, vec![
            r#"{"entity_id": "P0", "store_1": true, "store_2": true}"#,
            r#"{"entity_id": "P1", "store_1": false, "store_2": false}"#,
            r#"{"entity_id": "P2", "store_1": false, "store_2": true}"#,
            r#"{"entity_id": "P4", "store_1": true, "store_2": true}"#,
            r#"{"entity_id": "P6", "store_1": false, "store_2": false}"#,
            r#"{"entity_id": "P3", "store_1": true, "store_2": false}"#,
            r#"{"entity_id": "P5", "store_1": true, "store_2": true}"#,
        ]),
        (r#"{
                    "name": "skus",
                    "fields": [
                        {"name": "id", "type": "string"},
                        {"name": "sku_id", "type": "string"},
                        {"name": "sku_name", "type": "string"},
                        {"name": "seller_id", "type": "string"}
                    ]
                }"#, vec![
            r#"{"id": "x_y_1_1", "sku_id": "1", "sku_name": "Sku Name 1", "seller_id": "1"}"#,
            r#"{"id": "x_y_1_2", "sku_id": "2", "sku_name": "Sku Name 2", "seller_id": "1"}"#,
            r#"{"id": "x_y_1_3", "sku_id": "3", "sku_name": "Sku Name 3", "seller_id": "1"}"#,
            r#"{"id": "x_y_2_1", "sku_id": "1", "sku_name": "Sku Name 1", "seller_id": "2"}"#,
            r#"{"id": "x_y_2_2", "sku_id": "2", "sku_name": "Sku Name 2", "seller_id": "2"}"#,
        ]),
        (r#"{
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
                }"#, vec![
            r#"{"id": "x_y_1_1_null_null", "reference": "x_y_1_1", "sku_id": "1", "seller_id": "1", "price": 1, "cluster": "null", "payment": "null"}"#,
            r#"{"id": "x_y_1_1_c1_p1", "reference": "x_y_1_1", "sku_id": "1", "seller_id": "1", "price": 1.1, "cluster": "c1", "payment": "p1"}"#,
            r#"{"id": "x_y_1_1_c2_p2", "reference": "x_y_1_1", "sku_id": "1", "seller_id": "1", "price": 1.2, "cluster": "c2", "payment": "p2"}"#,
            r#"{"id": "x_y_1_2_null_null", "reference": "x_y_1_2", "sku_id": "2", "seller_id": "1", "price": 2, "cluster": "null", "payment": "null" }"#,
            r#"{"id": "x_y_1_3_null_null", "reference": "x_y_1_3", "sku_id": "3", "seller_id": "1", "price": 3, "cluster": "null", "payment": "null" }"#,
        ]),
        (r#"{
                    "name": "collections",
                    "fields": [
                        {"name": "id", "type": "string"},
                        {"name": "sku_id", "type": "string"},
                        {"name": "collection_id", "type": "string"},
                        {"name": "collection_name", "type": "string"},
                        {"name": "sort_in_collection", "type": "int32", "sort": true},
                        {"name": "reference", "type": "string", "reference": "skus.id"}
                    ]
                }"#, vec![
            r#"{"id": "1", "sku_id": "1", "collection_name": "Summer Collection", "collection_id": "abc-abc", "sort_in_collection": 1, "reference": "x_y_1_1"}"#,
            r#"{"id": "2", "sku_id": "2", "collection_name": "Summer Collection", "collection_id": "abc-abc", "sort_in_collection": 2, "reference": "x_y_1_2"}"#,
            r#"{"id": "3", "sku_id": "3", "collection_name": "Summer Collection", "collection_id": "abc-abc", "sort_in_collection": 3, "reference": "x_y_1_3"}"#,
        ]),
        (r#"{
                    "name": "movies",
                    "fields": [
                        {"name": "movie_id", "type": "string"},
                        {"name": "title", "type": "string", "sort": true},
                        {"name": "release_year", "type": "int32"}
                    ]
                }"#, vec![
            r#"{"movie_id": "movie_a", "title": "Tenet", "release_year": 2020}"#,
            r#"{"movie_id": "movie_b", "title": "Oppenheimer", "release_year": 2023}"#,
            r#"{"movie_id": "movie_c", "title": "Barbie", "release_year": 2023}"#,
        ]),
        (r#"{
                    "name": "people",
                    "fields": [
                        {"name": "person_id", "type": "string"},
                        {"name": "full_name", "type": "string"}
                    ]
                }"#, vec![
            r#"{"person_id": "person_a", "full_name": "Christopher Nolan"}"#,
            r#"{"person_id": "person_b", "full_name": "Greta Gerwig"}"#,
        ]),
        (r#"{
                    "name": "movie_directors",
                    "fields": [
                        {"name": "movie_id", "type": "string", "reference": "movies.movie_id"},
                        {"name": "person_id", "type": "string", "reference": "people.person_id"}
                    ]
                }"#, vec![
            r#"{"person_id": "person_a", "movie_id": "movie_a"}"#,
            r#"{"person_id": "person_a", "movie_id": "movie_b"}"#,
            r#"{"person_id": "person_b", "movie_id": "movie_c"}"#,
        ]),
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
fn upsert_symlink_with_corruptor(env: &Env, child: &Coll<'_>, field: &str, alias: &str, target: &str, doc_id: &str) -> (Op<bool>, bool) {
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
                        let key = format!("{}_{}", child.get_seq_id_collection_prefix(), serialize_uint32_t(seq_id_op.get()));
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
    let op = env.create_collection_json(json!({"name": name, "fields": [{"name": "name", "type": "string", "facet": true}]}));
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
