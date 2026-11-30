//! v31's test/auth_manager_test.cpp, and the authorization cases of test/core_api_utils_test.cpp.
//! (test/api_acl_test.cpp tests `APIAcl`, the `/proxy` source-IP and destination-CIDR filter, not keys.)

mod common;

use common::{FUTURE_TS, TempStore, key, now, strs};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use ts_auth::handlers::{patch_key, post_create_key};
use ts_auth::{
    AUTH_RESOLVED_COLLECTION_PARAM, ApiKey, AuthManager, AuthRequest, CollectionKey, base64_encode,
    collections_for_auth, hmac_sha256_base64, route_action,
};
use ts_schema::ApiError;

fn ck(collection: &str, api_key: &str) -> CollectionKey {
    CollectionKey::new(collection, api_key)
}

fn auth(am: &AuthManager, action: &str, keys: &[CollectionKey]) -> bool {
    am.authenticate(action, keys, &()).is_some()
}

fn prefix(k: &ApiKey) -> String {
    k.to_listing_json().unwrap()["value_prefix"].as_str().unwrap().to_string()
}

#[test]
fn create_list_delete_api_keys() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    assert!(am.list_keys().unwrap().is_empty());
    assert_eq!(am.get_key(0).unwrap_err().code, 404);

    let api_key1 = key("abcd1", "test key 1", &["read", "write"], &["collection1", "collection2"], FUTURE_TS);
    let mut api_key2 = key("abcd2", "test key 2", &["admin"], &["*"], FUTURE_TS);
    assert_eq!(am.create_key(api_key1).unwrap().value.len(), 5);
    assert_eq!(am.create_key(api_key2.clone()).unwrap().value.len(), 5);

    // reject on conflict
    let err = am.create_key(api_key2.clone()).unwrap_err();
    assert_eq!(err, ApiError::new(409, "API key generation conflict."));
    api_key2.value = "bootstrap-key".into();
    assert_eq!(am.create_key(api_key2).unwrap_err(), ApiError::new(409, "API key generation conflict."));

    let key1 = am.get_key(0).unwrap();
    assert_eq!(prefix(&key1), "abcd");
    assert_eq!(key1.description, "test key 1");
    assert_eq!(key1.actions, ["read", "write"]);
    assert_eq!(key1.collections, ["collection1", "collection2"]);

    let key2 = am.get_key(1).unwrap();
    assert_eq!(prefix(&key2), "abcd");
    assert_eq!(key2.description, "test key 2");
    assert_eq!(key2.value, "abcd2");
    assert!(am.get_key(2).is_err());

    let list = am.list_keys().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!((list[0].description.as_str(), prefix(&list[0]).as_str()), ("test key 1", "abcd"));
    assert_eq!((list[1].description.as_str(), prefix(&list[1]).as_str()), ("test key 2", "abcd"));

    assert!(am.remove_key(1).is_ok());
    assert_eq!(am.remove_key(1000).unwrap_err().code, 404);
}

#[test]
fn check_restore_of_api_keys() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let v1 = am.create_key(key("abcd1", "test key 1", &["read", "write"], &["collection1", "collection2"], FUTURE_TS));
    let v2 = am.create_key(key("abcd2", "test key 2", &["admin"], &["*"], FUTURE_TS));
    let (v1, v2) = (v1.unwrap().value, v2.unwrap().value);

    let am2 = s.auth("bootstrap-key");
    let list = am2.list_keys().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].description, "test key 1");
    assert_eq!(prefix(&list[0]), v1[..4]);
    assert_eq!(list[0].expires_at, FUTURE_TS);
    assert_eq!(list[1].description, "test key 2");
    assert_eq!(prefix(&list[1]), v2[..4]);
    assert_eq!(list[1].expires_at, FUTURE_TS);
    // Restored keys authenticate, and the id counter continues.
    assert!(auth(&am2, "read", &[ck("collection1", "abcd1")]));
    assert!(!auth(&am2, "documents:get", &[ck("collection1", "abcd1")]));
    assert_eq!(am2.create_key(key("abcd3", "k3", &["*"], &["*"], FUTURE_TS)).unwrap().id, 2);
}

#[test]
fn verify_authentication() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    // when no keys are present at all
    assert!(!auth(&am, "", &[ck("", "jdlaslasdasd")]));

    // wildcard permission
    am.create_key(key("abcd1", "wildcard all key", &["*"], &["*"], FUTURE_TS)).unwrap();
    assert!(!auth(&am, "documents:create", &[ck("collection1", "jdlaslasdasd")]));
    assert!(auth(&am, "metrics:get", &[ck("", "abcd1")]));

    // long API key
    let long_api_key = "x".repeat(50);
    am.create_key(key(&long_api_key, "long api key", &["*"], &["*"], FUTURE_TS)).unwrap();
    assert!(auth(&am, "metrics:get", &[ck(&long_api_key, "abcd1")]));

    // wildcard on a collection
    am.create_key(key("abcd2", "wildcard coll key", &["*"], &["collection1"], FUTURE_TS)).unwrap();
    assert!(!auth(&am, "documents:create", &[ck("collection1", "adasda")]));
    assert!(auth(&am, "documents:get", &[ck("collection1", "abcd2")]));
    assert!(!auth(&am, "documents:get", &[ck("collection2", "abcd2")]));

    // wildcard on multiple collections
    am.create_key(key("abcd3", "wildcard coll key", &["*"], &["collection1", "collection2", "collection3"], FUTURE_TS))
        .unwrap();
    assert!(auth(&am, "documents:get", &[ck("collection1", "abcd3")]));
    assert!(auth(&am, "documents:search", &[ck("collection2", "abcd3")]));
    assert!(auth(&am, "documents:create", &[ck("collection3", "abcd3")]));
    assert!(!auth(&am, "documents:get", &[ck("collection4", "abcd3")]));
    assert!(!auth(&am, "documents:get", &[ck("*", "abcd3")]));

    // only 1 action on multiple collections
    am.create_key(key("abcd4", "one action key", &["documents:search"], &["collection1", "collection2"], FUTURE_TS))
        .unwrap();
    assert!(auth(&am, "documents:search", &[ck("collection1", "abcd4")]));
    assert!(!auth(&am, "documents:get", &[ck("collection2", "abcd4")]));
    assert!(!auth(&am, "documents:search", &[ck("collection5", "abcd4")]));
    assert!(!auth(&am, "*", &[ck("collection2", "abcd4")]));

    // multiple actions on multiple collections
    am.create_key(key(
        "abcd5",
        "multiple action/collection key",
        &["documents:get", "collections:list"],
        &["metacollection", "collection2"],
        FUTURE_TS,
    ))
    .unwrap();
    assert!(auth(&am, "documents:get", &[ck("metacollection", "abcd5")]));
    assert!(auth(&am, "collections:list", &[ck("collection2", "abcd5")]));
    assert!(auth(&am, "collections:list", &[ck("metacollection", "abcd5")]));
    assert!(!auth(&am, "documents:search", &[ck("collection2", "abcd5")]));
    assert!(!auth(&am, "documents:get", &[ck("collection5", "abcd5")]));
    assert!(!auth(&am, "*", &[ck("*", "abcd5")]));

    // regexp match
    am.create_key(key("abcd6", "regexp coll key", &["*"], &["coll.*"], FUTURE_TS)).unwrap();
    assert!(auth(&am, "collections:list", &[ck("collection2", "abcd6")]));
    assert!(auth(&am, "documents:get", &[ck("collection5", "abcd6")]));
    am.create_key(key("abcd7", "regexp coll key", &["*"], &[".*meta.*"], FUTURE_TS)).unwrap();
    assert!(auth(&am, "collections:list", &[ck("metacollection", "abcd7")]));
    assert!(auth(&am, "collections:list", &[ck("ametacollection", "abcd7")]));

    // check for expiry
    am.create_key(key("abcd8", "expiry key", &["*"], &["*"], 1606542716)).unwrap();
    assert!(!auth(&am, "collections:list", &[ck("collection", "abcd8")]));
    am.create_key(key("abcd9", "expiry key", &["*"], &["*"], 2237712220)).unwrap();
    assert!(auth(&am, "collections:list", &[ck("collection", "abcd9")]));

    // wildcard action on any collection
    am.create_key(key("abcd10", "wildcard coll action key", &["collections:*"], &["*"], FUTURE_TS)).unwrap();
    assert!(auth(&am, "collections:create", &[ck("collection1", "abcd10")]));
    assert!(auth(&am, "collections:delete", &[ck("collection1", "abcd10"), ck("collection2", "abcd10")]));
    assert!(!auth(&am, "documents:create", &[ck("collection1", "abcd10")]));

    // create action on a specific collection
    am.create_key(key("abcd11", "create action+coll key", &["collections:create"], &["collection1"], FUTURE_TS))
        .unwrap();
    assert!(auth(&am, "collections:create", &[ck("collection1", "abcd11")]));
    assert!(!auth(&am, "collections:create", &[ck("collection2", "abcd11")]));

    // two keys against 2 different collections: both should be valid
    am.create_key(key("coll_a", "one action key", &["documents:search"], &["collectionA"], FUTURE_TS)).unwrap();
    am.create_key(key("coll_b", "one action key", &["documents:search"], &["collectionB"], FUTURE_TS)).unwrap();
    assert!(auth(&am, "documents:search", &[ck("collectionA", "coll_a"), ck("collectionB", "coll_b")]));
    assert!(!auth(&am, "documents:search", &[ck("collectionA", "coll_a"), ck("collection1", "coll_b")]));
    assert!(!auth(&am, "documents:search", &[ck("collection1", "coll_a"), ck("collectionB", "coll_b")]));

    // bad collection allow regexp
    am.create_key(key("coll_c", "one action key", &["documents:search"], &["*coll_c"], FUTURE_TS)).unwrap();
    assert!(!auth(&am, "documents:search", &[ck("coll_c", "coll_c")]));

    // operation key exception case
    am.create_key(key("zxcvbnm", "operation get", &["operations/schema_changes:get"], &["*"], FUTURE_TS)).unwrap();
    assert!(!auth(&am, "operations/schema_changes:list", &[ck("", "zxcvbnm")]));
    assert!(auth(&am, "operations/schema_changes:get", &[ck("", "zxcvbnm")]));
}

#[test]
fn generation_of_api_action() {
    let a = |m: &str, p: &[&str]| route_action(m, p);
    assert_eq!(a("GET", &["collections", ":collection", "documents", "search"]), "documents:search");
    assert_eq!(a("POST", &["multi_search"]), "documents:search");
    assert_eq!(a("POST", &["collections"]), "collections:create");
    assert_eq!(a("GET", &["collections", ":collection"]), "collections:get");
    assert_eq!(a("POST", &["collections", ":collection", "documents", "import"]), "documents:import");
    assert_eq!(a("GET", &["collections", ":collection", "documents", "export"]), "documents:export");
    assert_eq!(a("GET", &["collections"]), "collections:list");
    assert_eq!(a("POST", &["keys"]), "keys:create");
    assert_eq!(a("DELETE", &["collections", ":collection", "documents", ":id"]), "documents:delete");
    assert_eq!(a("PUT", &["collections", ":collection", "curations", ":id"]), "curations:upsert");
    assert_eq!(a("PATCH", &["collections", ":collection", "documents", ":id"]), "documents:update");
    assert_eq!(a("GET", &["analytics", "rules"]), "analytics/rules:list");
    assert_eq!(a("GET", &["analytics", "rules", ":id"]), "analytics/rules:get");
    assert_eq!(a("PUT", &["analytics", "rules", ":id"]), "analytics/rules:upsert");
    assert_eq!(a("POST", &["operations", "cache", "clear"]), "operations/cache/clear:create");
    assert_eq!(a("GET", &["conversations", "models"]), "conversations/models:list");
    // Beyond v31's test: the quirks of the derivation.
    assert_eq!(a("GET", &["operations", "schema_changes"]), "operations/schema_changes:get");
    assert_eq!(a("GET", &["collections", ":collection", "synonyms"]), "synonyms:get");
    assert_eq!(a("GET", &["keys"]), "keys:list");
    assert_eq!(a("GET", &["keys", ":id"]), "keys:get");
    assert_eq!(a("PATCH", &["keys", ":id"]), "keys:update");
    assert_eq!(a("DELETE", &["keys", ":id"]), "keys:delete");
    assert_eq!(a("POST", &["health"]), "health:create");
    assert_eq!(a("GET", &["synonym_sets", ":name", "items", ":id"]), "synonym_sets/items:get");
    assert_eq!(a("OPTIONS", &["keys"]), "keys:unknown");
}

fn req<'a>(
    method: &'a str,
    route: &'a [&'a str],
    params: &'a BTreeMap<String, String>,
    body: &'a str,
    key: &'a str,
) -> AuthRequest<'a> {
    AuthRequest { method, route, params, body: body.as_bytes(), api_key: key }
}

#[test]
fn handle_authentication_with_non_string_nested_multi_search_preset() {
    let s = TempStore::new();
    let am = s.auth("auth_key");
    let params = BTreeMap::new();
    let body = r#"{"searches": [{"preset": false}]}"#;
    let presets: HashMap<String, Value> = HashMap::new();
    let out = am.handle_authentication(&req("POST", &["multi_search"], &params, body, "auth_key"), &presets);
    assert!(out.authenticated);
}

/// A scoped key signed with `signing_key` but carrying `parent`'s prefix, as v31's tests build them.
fn scoped(parent: &str, signing_key: &str, raw: &str) -> String {
    let mut payload = hmac_sha256_base64(signing_key.as_bytes(), raw.as_bytes()).into_bytes();
    payload.extend_from_slice(&parent.as_bytes()[..4]);
    payload.extend_from_slice(raw.as_bytes());
    base64_encode(&payload)
}

#[test]
fn scoped_preset_collection_authorization() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let presets: HashMap<String, Value> = [
        ("allowed", json!({"collection": "allowed"})),
        ("blocked", json!({"collection": "blocked"})),
        ("missing_collection", json!({"q": "*"})),
        ("empty_collection", json!({"collection": ""})),
        ("invalid_collection", json!({"collection": 42})),
        ("multi", json!({"collection": "blocked", "searches": []})),
        ("scalar", json!("blocked")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let mut parent = am
        .create_key(key("PresetCollectionParent", "preset parent", &["documents:search"], &["allowed"], FUTURE_TS))
        .unwrap();
    let pv = parent.value.clone();
    let authenticate = |am: &AuthManager, payload: Value, collection: &str, signing: &str| {
        let raw = ts_json::to_string(&payload);
        let key = scoped(&pv, if signing.is_empty() { &pv } else { signing }, &raw);
        am.authenticate("documents:search", &[ck(collection, &key)], &presets).map(|mut v| v.remove(0))
    };
    let resolved = |m: &Map<String, Value>| m[AUTH_RESOLVED_COLLECTION_PARAM].as_str().unwrap().to_string();

    let r = authenticate(&am, json!({"preset": "allowed", AUTH_RESOLVED_COLLECTION_PARAM: "blocked"}), "", "");
    assert_eq!(resolved(&r.unwrap()), "allowed");
    assert!(authenticate(&am, json!({"preset": "blocked"}), "", "").is_none());
    assert_eq!(resolved(&authenticate(&am, json!({"preset": "blocked"}), "allowed", "").unwrap()), "allowed");
    assert!(authenticate(&am, json!({"preset": "allowed"}), "blocked", "").is_none());
    let r = authenticate(&am, json!({"preset": "blocked", "collection": "allowed"}), "", "");
    assert_eq!(resolved(&r.unwrap()), "allowed");
    assert!(authenticate(&am, json!({"preset": "allowed", "collection": "blocked"}), "allowed", "").is_none());
    assert!(authenticate(&am, json!({"preset": "allowed", "collection": 42}), "", "").is_none());
    let r = authenticate(&am, json!({"preset": "allowed", "collection": ""}), "", "");
    assert_eq!(resolved(&r.unwrap()), "");

    for name in ["missing", "missing_collection", "empty_collection", "invalid_collection", "multi", "scalar"] {
        let r = authenticate(&am, json!({ "preset": name }), "", "");
        assert_eq!(resolved(&r.expect(name)), "", "{name}");
    }
    assert_eq!(resolved(&authenticate(&am, json!({"preset": 42}), "", "").unwrap()), "");
    assert_eq!(resolved(&authenticate(&am, json!({}), "", "").unwrap()), "");
    assert!(authenticate(&am, json!({"preset": "allowed"}), "", "incorrect signing key").is_none());
    assert!(authenticate(&am, json!({"preset": "allowed", "expires_at": 1}), "", "").is_none());

    parent.collections = strs(&["allow.*"]);
    am.update_key(parent.id, parent.clone()).unwrap();
    assert!(authenticate(&am, json!({"preset": "allowed"}), "", "").is_some());
    assert!(authenticate(&am, json!({"preset": "blocked"}), "", "").is_none());
    parent.actions = strs(&["documents:*"]);
    am.update_key(parent.id, parent).unwrap();
    assert!(authenticate(&am, json!({"preset": "allowed"}), "", "").is_none());
}

#[test]
fn scoped_api_keys() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let search = |keys: &[CollectionKey]| am.authenticate("documents:search", keys, &());

    // create a API key bound to search scope and a given collection
    am.create_key(key("KeyVal", "test key", &["documents:search"], &["coll1"], FUTURE_TS)).unwrap();
    let scoped_key = base64_encode(br#"IvjqWNZ5M5ElcvbMoXj45BxkQrZG4ZKEaNQoRioCx2s=KeyV{"filter_by": "user_id:1080"}"#);
    let e = search(&[ck("coll1", &scoped_key)]).unwrap();
    assert_eq!(e[0]["filter_by"], "user_id:1080");

    // should scope to collection bound by the parent key
    assert!(search(&[ck("coll2", &scoped_key)]).is_none());
    // should scope to search action only
    assert!(am.authenticate("documents:create", &[ck("coll1", &scoped_key)], &()).is_none());
    // check with corrupted key
    assert!(search(&[ck("coll1", "asdasasd")]).is_none());
    // with multiple collections, all should be authenticated
    assert!(search(&[ck("coll1", &scoped_key), ck("coll2", &scoped_key)]).is_none());
    // send both regular key and scoped key
    assert!(search(&[ck("coll1", "KeyVal"), ck("coll1", &scoped_key)]).is_some());

    // when more than a single key prefix matches, must pick the correct underlying key
    am.create_key(key("KeyVal2", "test key", &["documents:search"], &["coll2"], FUTURE_TS)).unwrap();
    assert!(search(&[ck("coll1", &scoped_key)]).is_some());
    assert!(search(&[ck("coll2", &scoped_key)]).is_none());

    // scoped key generated from key_search_coll2
    let scoped_key_prefix2 =
        "QmNlNXdkUThaeDJFZXNiOXB4VUFCT1BmN01GSEJnRUdiMng2aTJESjJqND1LZXlWeyJmaWx0ZXJfYnkiOiAidXNlcl9pZDoxMDgwIn0=";
    assert!(search(&[ck("coll2", scoped_key_prefix2)]).is_some());
    assert!(search(&[ck("coll1", scoped_key_prefix2)]).is_none());

    // should only allow scoped API keys derived from parent key with documents:search action
    am.create_key(key("AdminKey", "admin key", &["*"], &["*"], FUTURE_TS)).unwrap();
    let scoped_key2 =
        base64_encode(b"BXbsk+xLT1gxOjDyip6+PE4MtOzOm/H7kbkN1d/j/s4=Admi{\"filter_by\": \"user_id:1080\"}");
    assert!(search(&[ck("coll2", &scoped_key2)]).is_none());

    // {"filter_by": "user_id:1080", "expires_at": 2237712220} (NOT expired)
    am.create_key(key("ExpireKey", "expire key", &["documents:search"], &["*"], FUTURE_TS)).unwrap();
    let scoped_key3 = "K1M2STRDelZYNHpxNGVWUTlBTGpOWUl4dk8wNU8xdnVEZi9aSUcvZE5tcz1FeHBpeyJmaWx0ZXJfYnkiOiAidXNlcl9pZDoxMDgwIiwgImV4cGlyZXNfYXQiOiAyMjM3NzEyMjIwfQ==";
    let e = search(&[ck("coll1", scoped_key3)]).unwrap();
    assert_eq!(e[0]["filter_by"], "user_id:1080");
    assert_eq!(e.len(), 1);

    // {"filter_by": "user_id:1080", "expires_at": 1606563316} (expired)
    am.create_key(key("ExpireKey2", "expire key", &["documents:search"], &["*"], FUTURE_TS)).unwrap();
    let scoped_key4 = "SXFKNldZZWRiWkVKVmI2RCt3OTlKNHpBZ24yWlRUbEdJdERtTy9IZ2REZz1FeHBpeyJmaWx0ZXJfYnkiOiAidXNlcl9pZDoxMDgwIiwgImV4cGlyZXNfYXQiOiAxNjA2NTYzMzE2fQ==";
    assert!(search(&[ck("coll1", scoped_key4)]).is_none());

    // {"filter_by": "user_id:1080", "expires_at": 64723363200}: cannot outlive the parent key
    am.create_key(key("ExpireKey3", "expire key", &["documents:search"], &["*"], 1606563841)).unwrap();
    let scoped_key5 = "V3JMNFJlZHRMVStrZHphNFVGZDh4MWltSmx6Yzk2R3QvS2ZwSE8weGRWQT1FeHBpeyJmaWx0ZXJfYnkiOiAidXNlcl9pZDoxMDgwIiwgImV4cGlyZXNfYXQiOiA2NDcyMzM2MzIwMH0=";
    assert!(search(&[ck("coll1", scoped_key5)]).is_none());

    // bad scoped API key
    for bad in [
        " XhsdBdhehdDheruyhvbdhwjhHdhgyeHbfheR",
        "cXYPvkNKRlQrBzVTEgY4a3FrZfZ2MEs4kFJ6all3eldwM GhKZnRId3Y3TT1RZmxZeYJmaWx0ZXJfYnkiOkJ1aWQ6OElVm1lUVm15SG9ZOHM4NUx2VFk4S2drNHJIMiJ9",
        "SXZqcVdOWjVNNUVsY3ZiTW9YajQ1QnhrUXJaRzRaS0VhTlFvUmlvQ3gycz1LZXlWeyJmaWx0ZXJfYnkiOiAidXNlcl9pZDoxMDgw In0=",
    ] {
        assert!(search(&[ck("coll1", bad)]).is_none(), "{bad}");
    }
}

#[test]
fn join_policy_is_persisted_and_inherited_by_scoped_keys() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let joins = json!({"authors": {"allowed_fields": ["name"], "denied_fields": ["private_notes"]}});
    let mut parent = key("JoinPolicyKey", "join policy key", &["documents:search"], &["books"], FUTURE_TS);
    parent.joins = joins.clone();
    let created = am.create_key(parent.clone()).unwrap();
    let stored = am.get_key(created.id).unwrap();
    assert_eq!(stored.joins, joins);
    assert_eq!(stored.to_json()["joins"], joins);

    let e = am.authenticate("documents:search", &[ck("books", &parent.value)], &()).unwrap();
    assert_eq!(e[0]["__typesense_join_policy"], joins);

    let custom_params = r#"{"filter_by":"id:*","__typesense_join_policy":{}}"#;
    let scoped_key = scoped(&parent.value, &parent.value, custom_params);
    let e = am.authenticate("documents:search", &[ck("books", &scoped_key)], &()).unwrap();
    assert_eq!(e[0]["__typesense_join_policy"], joins);
    // Only reads carry the policy.
    let e = am.authenticate("documents:get", &[ck("books", &parent.value)], &());
    assert!(e.is_none());
}

#[test]
fn validates_join_policy_shape() {
    let mut key_json = json!({
        "description": "join policy",
        "actions": ["documents:search"],
        "collections": ["books"],
        "joins": {"authors": {"allowed_fields": ["name"], "denied_fields": []}}
    });
    assert!(ApiKey::validate(&key_json).is_ok());
    let check = |k: &Value, msg: &str| assert_eq!(ApiKey::validate(k), Err(ApiError::bad_request(msg)));

    key_json["joins"] = Value::Null;
    check(&key_json, "Wrong format for `joins`. It should be an object.");
    key_json["joins"] = json!([]);
    check(&key_json, "Wrong format for `joins`. It should be an object.");
    key_json["joins"] = json!({"authors": {"allowed_fields": "name"}});
    check(&key_json, "`joins.authors.allowed_fields` must be an array of strings.");
    key_json["joins"] = json!({"authors": {"allowed_fields": ["name", 10]}});
    check(&key_json, "`joins.authors.allowed_fields` must be an array of strings.");
    key_json["joins"] = json!({"authors": {"unknown": []}});
    check(&key_json, "Unknown `joins` property `unknown`.");
    // Errors come in nlohmann's key order, not the body's.
    key_json["joins"] = json!({"b": {"zz": []}, "a": 1});
    check(&key_json, "Each `joins` entry must have a non-empty collection name and an object value.");
    key_json["joins"] = json!({"a": {"zz": [], "allowed_fields": "x"}});
    check(&key_json, "`joins.a.allowed_fields` must be an array of strings.");
}

#[test]
fn resolves_scoped_api_key_prefix() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    am.create_key(key("KeyVal", "test key", &["documents:search"], &["coll1"], FUTURE_TS)).unwrap();
    let scoped_key = base64_encode(br#"IvjqWNZ5M5ElcvbMoXj45BxkQrZG4ZKEaNQoRioCx2s=KeyV{"filter_by": "user_id:1080"}"#);
    assert_eq!(am.api_key_prefix("KeyVal"), "KeyV");
    assert_eq!(am.api_key_prefix(&scoped_key), "KeyV");
    assert_eq!(am.api_key_prefix(""), "");
    // Unknown keys log their own first 4 bytes.
    assert_eq!(am.api_key_prefix("unknown"), "unkn");
    assert_eq!(am.api_key_prefix("bootstrap-key"), "boot");
}

#[test]
fn validate_bad_key_properties() {
    let check = |k: &Value, msg: &str| assert_eq!(ApiKey::validate(k), Err(ApiError::bad_request(msg)));
    let mut key_obj1 = json!({"description": "desc", "actions": ["*"], "collections": [1]});
    check(&key_obj1, "Wrong format for `collections`. It should be an array of string.");
    key_obj1["actions"] = json!(["*", 1]);
    key_obj1["collections"] = json!([1, "*"]);
    check(&key_obj1, "Wrong format for `actions`. It should be an array of string.");
    key_obj1["actions"] = json!(1);
    key_obj1["collections"] = json!(["*"]);
    check(&key_obj1, "Wrong format for `actions`. It should be an array of string.");

    let mut key_obj2 = json!({"description": "desc", "actions": ["*"], "collections": ["foobar"], "expires_at": -100});
    check(&key_obj2, "Wrong format for `expires_at`. It should be an unsigned integer.");
    key_obj2["expires_at"] = json!("expiry_ts");
    check(&key_obj2, "Wrong format for `expires_at`. It should be an unsigned integer.");
    key_obj2["expires_at"] = json!(1606539880);
    assert!(ApiKey::validate(&key_obj2).is_ok());

    let key_obj3 = json!({"description": "desc", "actions": ["*"], "collections": ["foobar"], "value": 100});
    check(&key_obj3, "Key value must be a string.");
    let key_obj4 = json!({"description": 42, "actions": ["*"], "collections": ["foobar"], "value": "abcd"});
    check(&key_obj4, "Key description must be a string.");
}

#[test]
fn auto_delete_keys_on_expiry() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    assert!(am.list_keys().unwrap().is_empty());
    am.create_key(key("abcd", "test key 1", &["read", "write"], &["collection1", "collection2"], FUTURE_TS)).unwrap();
    let mut expired = key("wxyz", "test key 2", &["admin"], &["*"], now() - 100);
    expired.autodelete = true;
    am.create_key(expired).unwrap();
    // Expired without autodelete: kept.
    am.create_key(key("keep", "expired, kept", &["admin"], &["*"], now() - 100)).unwrap();

    let list = am.list_keys().unwrap();
    assert_eq!(list.iter().map(|k| k.value.as_str()).collect::<Vec<_>>(), ["abcd", "wxyz", "keep"]);
    assert_eq!(am.do_housekeeping(), [1]);
    let list = am.list_keys().unwrap();
    assert_eq!(list.iter().map(|k| k.value.as_str()).collect::<Vec<_>>(), ["abcd", "keep"]);
    assert!(am.api_key_collections("wxyz").is_empty());
}

#[test]
fn collections_by_scope() {
    // v31 lists only these collections on `GET /collections`; the listing itself is the engine's.
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let body = r#"{"description": "Write key", "actions": ["collections:*", "documents:*", "synonyms:*"],
                   "collections": ["collection_.*"], "value": "3859c47b98"}"#;
    post_create_key(&am, body.as_bytes(), "unused").unwrap();
    assert_eq!(am.api_key_collections("3859c47b98"), ["collection_.*"]);
    assert!(am.api_key_collections("").is_empty());
    let body =
        r#"{"description": "Write key", "actions": ["collections:*"], "collections": ["*"], "value": "00071e2108"}"#;
    post_create_key(&am, body.as_bytes(), "unused").unwrap();
    assert_eq!(am.api_key_collections("00071e2108"), ["*"]);
}

fn create(am: &AuthManager, body: &str) -> Value {
    post_create_key(am, body.as_bytes(), "unused-generated-value").unwrap()
}

#[test]
fn patch_key_update_single_field() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let created = create(
        &am,
        r#"{"description": "original description", "actions": ["documents:search"],
        "collections": ["collection1"], "value": "patchtest1"}"#,
    );
    let id = created["id"].to_string();
    let updated = patch_key(&am, &id, br#"{"description": "updated description"}"#).unwrap();
    assert_eq!(updated["description"], "updated description");
    assert_eq!(updated["actions"], json!(["documents:search"]));
    assert_eq!(updated["collections"], json!(["collection1"]));
    assert_eq!(updated["value_prefix"], "patc");
    assert!(updated.get("value").is_none());
    assert_eq!(updated["id"], created["id"]);
}

#[test]
fn patch_key_can_remove_join_policy() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let created = create(
        &am,
        r#"{"description": "restricted join key", "actions": ["documents:search"],
        "collections": ["books"], "value": "patchjoins", "joins": {"authors": {"allowed_fields": ["name"]}}}"#,
    );
    assert!(created.get("joins").is_some());
    let id = created["id"].to_string();

    // Omitting joins preserves the existing policy.
    let updated = patch_key(&am, &id, br#"{"description":"still restricted"}"#).unwrap();
    assert!(updated.get("joins").is_some());
    // Explicit null removes the policy and restores unrestricted join access.
    let updated = patch_key(&am, &id, br#"{"joins":null}"#).unwrap();
    assert!(updated.get("joins").is_none());
    assert!(am.get_key(created["id"].as_u64().unwrap() as u32).unwrap().joins.is_null());
    let e = am.authenticate("documents:search", &[ck("books", "patchjoins")], &()).unwrap();
    assert!(!e[0].contains_key("__typesense_join_policy"));
}

#[test]
fn patch_key_update_multiple_fields() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let created = create(
        &am,
        r#"{"description": "original", "actions": ["documents:search"],
        "collections": ["collection1"], "value": "patchtest2"}"#,
    );
    let id = created["id"].to_string();
    let updated =
        patch_key(&am, &id, br#"{"actions": ["documents:get", "documents:search"], "collections": ["*"]}"#).unwrap();
    assert_eq!(updated["description"], "original");
    assert_eq!(updated["actions"], json!(["documents:get", "documents:search"]));
    assert_eq!(updated["collections"], json!(["*"]));
    assert!(updated.get("value_prefix").is_some());
    assert_eq!(updated["id"], created["id"]);
}

#[test]
fn patch_key_empty_body() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let created = create(
        &am,
        r#"{"description": "stays the same", "actions": ["documents:search"],
        "collections": ["collection1"], "expires_at": 64723363199, "autodelete": false, "value": "patchtest3"}"#,
    );
    let updated = patch_key(&am, &created["id"].to_string(), b"{}").unwrap();
    assert_eq!(updated["description"], "stays the same");
    assert_eq!(updated["actions"], json!(["documents:search"]));
    assert_eq!(updated["collections"], json!(["collection1"]));
    assert_eq!(updated["expires_at"], 64723363199u64);
    assert_eq!(updated["autodelete"], false);
    assert!(updated.get("value_prefix").is_some());
    assert_eq!(updated["id"], created["id"]);
}

#[test]
fn patch_key_non_existent() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let err = patch_key(&am, "9999", br#"{"description": "does not exist"}"#).unwrap_err();
    assert_eq!(err, ApiError::not_found("Not found."));
}

#[test]
fn patch_key_invalid_field_formats() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let created = create(
        &am,
        r#"{"description": "test key", "actions": ["documents:search"],
        "collections": ["collection1"], "value": "patchtest4"}"#,
    );
    let id = created["id"].to_string();
    for (body, msg) in [
        (r#"{"description": 123}"#, "Key description must be a string."),
        (r#"{"actions": "not_an_array"}"#, "Wrong format for `actions`. It should be an array of string."),
        (r#"{"actions": []}"#, "Wrong format for `actions`. It should be an array of string."),
        (r#"{"actions": [123]}"#, "Wrong format for `actions`. It should be an array of string."),
        (r#"{"collections": []}"#, "Wrong format for `collections`. It should be an array of string."),
        (r#"{"collections": [true]}"#, "Wrong format for `collections`. It should be an array of string."),
        (r#"{"expires_at": -1}"#, "Wrong format for `expires_at`. It should be an unsigned integer."),
        (r#"{"expires_at": "not_a_number"}"#, "Wrong format for `expires_at`. It should be an unsigned integer."),
    ] {
        assert_eq!(patch_key(&am, &id, body.as_bytes()), Err(ApiError::bad_request(msg)), "{body}");
    }
}

#[test]
fn patch_key_expires_at_and_autodelete() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    let created = create(
        &am,
        r#"{"description": "test key", "actions": ["documents:search"],
        "collections": ["collection1"], "expires_at": 64723363199, "autodelete": false, "value": "patchtest5"}"#,
    );
    let updated =
        patch_key(&am, &created["id"].to_string(), br#"{"expires_at": 2222222222, "autodelete": true}"#).unwrap();
    assert_eq!(updated["description"], "test key");
    assert_eq!(updated["actions"][0], "documents:search");
    assert_eq!(updated["collections"][0], "collection1");
    assert_eq!(updated["expires_at"], 2222222222u64);
    assert_eq!(updated["autodelete"], true);
    assert!(updated.get("value_prefix").is_some());
    assert!(updated.get("value").is_none());
    assert_eq!(updated["id"], created["id"]);
}

// --- test/core_api_utils_test.cpp -----------------------------------------------------------------------

const MULTI: &[&str] = &["multi_search"];
const SEARCH: &[&str] = &["collections", ":collection", "documents", "search"];

#[test]
fn multi_search_authentication_returns_body_api_key_prefixes() {
    let s = TempStore::new();
    let am = s.auth("auth_key");
    am.create_key(key("BodyKey1", "body key 1", &["documents:search"], &["*"], FUTURE_TS)).unwrap();
    am.create_key(key("ZodyKey2", "body key 2", &["documents:search"], &["*"], FUTURE_TS)).unwrap();
    let body = r#"{"searches":[
        {"collection": "products", "q": "battery", "query_by": "name", "x-typesense-api-key": "BodyKey1"},
        {"collection": "products", "q": "charger", "query_by": "name", "x-typesense-api-key": "ZodyKey2"}]}"#;
    let params = BTreeMap::new();
    let out = am.handle_authentication(&req("POST", MULTI, &params, body, ""), &());
    assert!(out.authenticated);
    assert_eq!(out.api_key_prefix, "Body,Zody");
}

#[test]
fn multi_search_authentication_returns_body_api_key_prefix_on_failure() {
    let s = TempStore::new();
    let am = s.auth("auth_key");
    let body = r#"{"searches":[{"collection": "products", "q": "battery", "query_by": "name",
        "x-typesense-api-key": "NopeKey1"}]}"#;
    let params = BTreeMap::new();
    let out = am.handle_authentication(&req("POST", MULTI, &params, body, ""), &());
    assert!(!out.authenticated);
    assert_eq!(out.api_key_prefix, "Nope");
}

#[test]
fn multi_search_with_preset_should_use_preset_for_auth() {
    let mut presets: HashMap<String, Value> = HashMap::new();
    presets.insert(
        "apple".into(),
        json!({"searches": [{"collection": "foo", "q": "apple", "query_by": "title"},
                            {"collection": "bar", "q": "apple", "query_by": "title"}]}),
    );
    let colls = |params: &BTreeMap<String, String>, body: &str, presets: &HashMap<String, Value>| {
        collections_for_auth(&req("POST", MULTI, params, body, ""), presets)
            .into_iter()
            .map(|c| c.collection)
            .collect::<Vec<_>>()
    };
    let mut params = BTreeMap::new();
    let body = r#"{"searches":[{"collection":"foo1","q":"apple", "query_by": "title"},
                               {"collection":"bar1","q":"apple", "query_by": "title"}]}"#;
    // without preset parameter, use collections from request body
    assert_eq!(colls(&params, body, &presets), ["foo1", "bar1"]);
    // with preset parameter, use collections from preset configuration
    params.insert("preset".into(), "apple".into());
    assert_eq!(colls(&params, body, &presets), ["foo", "bar"]);

    // try using multi_search preset within individual search param
    presets.insert("single_preset".into(), json!({"collection": "preset_coll"}));
    params.clear();
    let body = r#"{"searches":[
        {"collection":"foo1","q":"apple", "query_by": "title", "preset": "single_preset"},
        {"collection":"bar1","q":"apple", "query_by": "title", "preset": "single_preset"}]}"#;
    assert_eq!(colls(&params, body, &presets), ["foo1", "bar1"]);
    // without collection in search array
    let body = r#"{"searches":[{"q":"apple", "query_by": "title", "preset": "single_preset"},
                               {"q":"apple", "query_by": "title", "preset": "single_preset"}]}"#;
    assert_eq!(colls(&params, body, &presets), ["preset_coll", "preset_coll"]);
}

fn resolved(out: &ts_auth::AuthOutcome, i: usize) -> &str {
    out.embedded_params[i][AUTH_RESOLVED_COLLECTION_PARAM].as_str().unwrap()
}

#[test]
fn scoped_key_embedded_collection_conflict_fails_authentication() {
    let s = TempStore::new();
    let am = s.auth("auth_key");
    let parent = "ScopedKeyConflictCollection2";
    am.create_key(key(parent, "scoped search parent", &["documents:search"], &["allowed_coll"], FUTURE_TS)).unwrap();
    let scoped_key = scoped(parent, parent, r#"{"collection":"blocked_coll"}"#);
    let params: BTreeMap<String, String> = [("collection", "allowed_coll"), ("q", "blocked"), ("query_by", "title")]
        .map(|(k, v)| (k.into(), v.into()))
        .into();
    assert!(!am.handle_authentication(&req("GET", SEARCH, &params, "", &scoped_key), &()).authenticated);
}

#[test]
fn multi_search_uses_authenticated_body_collection_instead_of_top_level_collection() {
    let s = TempStore::new();
    let am = s.auth("auth_key");
    let params: BTreeMap<String, String> = [("collection".to_string(), "query_coll".to_string())].into();
    let body = r#"{"searches":[{"collection":"body_coll","q":"body","query_by":"title"}]}"#;
    let out = am.handle_authentication(&req("POST", MULTI, &params, body, "auth_key"), &());
    assert!(out.authenticated);
    assert_eq!(resolved(&out, 0), "body_coll");
}

#[test]
fn scoped_key_embedded_collection_can_supply_missing_multi_search_collection() {
    let s = TempStore::new();
    let am = s.auth("auth_key");
    let parent = "ScopedKeyMissingCollection1";
    am.create_key(key(parent, "scoped search parent", &["documents:search"], &["scoped_coll"], FUTURE_TS)).unwrap();
    let scoped_key = scoped(parent, parent, r#"{"collection":"scoped_coll"}"#);
    let params = BTreeMap::new();
    let body = r#"{"searches":[{"q":"scoped","query_by":"title"}]}"#;
    let out = am.handle_authentication(&req("POST", MULTI, &params, body, &scoped_key), &());
    assert!(out.authenticated);
    assert_eq!(resolved(&out, 0), "scoped_coll");
}

#[test]
fn scoped_key_preset_can_supply_missing_multi_search_collection() {
    let s = TempStore::new();
    let am = s.auth("auth_key");
    let parent = "ScopedPresetMissingCollection1";
    am.create_key(key(parent, "scoped search parent", &["documents:search"], &["scoped_coll"], FUTURE_TS)).unwrap();
    let mut presets: HashMap<String, Value> = HashMap::new();
    presets.insert("scoped_preset".into(), json!({"collection": "scoped_coll", "per_page": 1}));
    let scoped_key = scoped(parent, parent, r#"{"preset":"scoped_preset"}"#);
    let params = BTreeMap::new();
    let body = r#"{"searches":[{"q":"scoped","query_by":"title"}]}"#;
    let out = am.handle_authentication(&req("POST", MULTI, &params, body, &scoped_key), &presets);
    assert!(out.authenticated);
    assert_eq!(resolved(&out, 0), "scoped_coll");

    let other_parent = "OtherScopedPresetParent";
    am.create_key(key(other_parent, "other", &["documents:search"], &["other_scoped_coll"], FUTURE_TS)).unwrap();
    presets.insert("other_scoped_preset".into(), json!({"collection": "other_scoped_coll"}));
    let other_key = scoped(other_parent, other_parent, r#"{"preset":"other_scoped_preset"}"#);
    presets.insert("caller_preset".into(), json!({"per_page": 0}));
    // A per-search key resolves independently.
    let body = json!({"searches": [
        {"x-typesense-api-key": scoped_key, "preset": "caller_preset", "q": "scoped", "query_by": "title"},
        {"x-typesense-api-key": other_key, "q": "scoped", "query_by": "title"}]})
    .to_string();
    let out = am.handle_authentication(&req("POST", MULTI, &params, &body, parent), &presets);
    assert!(out.authenticated);
    assert_eq!((resolved(&out, 0), resolved(&out, 1)), ("scoped_coll", "other_scoped_coll"));
    assert_eq!(out.api_key_prefix, "Scop,Othe");

    // A preset now pointing elsewhere no longer authorizes.
    presets.insert("scoped_preset".into(), json!({"collection": "blocked_coll"}));
    let body = r#"{"searches":[{"q":"scoped","query_by":"title"}]}"#;
    assert!(!am.handle_authentication(&req("POST", MULTI, &params, body, &scoped_key), &presets).authenticated);
}

// --- beyond v31's tests --------------------------------------------------------------------------------

/// A scoped key built the way the official clients build it (typesense-js `generateScopedSearchKey`:
/// `base64(base64(HMAC-SHA256(searchKey, JSON.stringify(params))) + searchKey[0..4] + paramsJSON)`), with
/// the hmac/sha2 crates and a base64 written here, not the crate's.
#[test]
fn client_generated_scoped_key_validates_and_embeds_params() {
    use hmac::{Hmac, KeyInit, Mac};
    fn std_base64(input: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in input.chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
            for i in 0..4 {
                out.push(if i <= chunk.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
            }
        }
        out
    }
    let search_key = "RN23GFr1s6jQ9kgSNg2O7fYcAUXU7127";
    let params_json = r#"{"filter_by":"company_id:124","expires_at":1906054106}"#;
    let mut mac = <Hmac<sha2::Sha256> as KeyInit>::new_from_slice(search_key.as_bytes()).unwrap();
    mac.update(params_json.as_bytes());
    let digest = std_base64(&mac.finalize().into_bytes());
    let scoped_key = std_base64(format!("{digest}{}{params_json}", &search_key[..4]).as_bytes());
    // Same key from Python's hmac/base64 modules, and from the crate's helper.
    let python = "OW9DYWZGS1Q1RGdSbmo0S1QrOWxhbk9PL2kxbTU1eXA3bCthdmE5eXJKRT1STjIzeyJmaWx0ZXJfYnkiOiJjb21wYW55X2lkOjEyNCIsImV4cGlyZXNfYXQiOjE5MDYwNTQxMDZ9";
    assert_eq!(scoped_key, python);
    assert_eq!(ts_auth::generate_scoped_search_key(search_key, params_json), python);

    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    am.create_key(key(search_key, "search companies", &["documents:search"], &["companies"], FUTURE_TS)).unwrap();
    let params: BTreeMap<String, String> = [("collection".to_string(), "companies".to_string())].into();
    let out = am.handle_authentication(&req("GET", SEARCH, &params, "", &scoped_key), &());
    assert!(out.authenticated);
    assert_eq!(out.api_key_prefix, "RN23");
    let e = &out.embedded_params[0];
    assert_eq!(e["filter_by"], "company_id:124");
    assert_eq!(e["expires_at"], 1906054106u64);
    assert_eq!(e[AUTH_RESOLVED_COLLECTION_PARAM], "companies");

    // Not for another collection, not for another action, not once tampered with.
    let other: BTreeMap<String, String> = [("collection".to_string(), "people".to_string())].into();
    assert!(!am.handle_authentication(&req("GET", SEARCH, &other, "", &scoped_key), &()).authenticated);
    let get_doc = ["collections", ":collection", "documents", ":id"];
    assert!(!am.handle_authentication(&req("GET", &get_doc, &params, "", &scoped_key), &()).authenticated);
    let tampered = std_base64(format!("{digest}{}{}", &search_key[..4], params_json.replace("124", "125")).as_bytes());
    assert!(!am.handle_authentication(&req("GET", SEARCH, &params, "", &tampered), &()).authenticated);
}

#[test]
fn stored_layout_matches_v31() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    post_create_key(&am, br#"{"description":"d","actions":["*"],"collections":["*"],"value":"abc"}"#, "x").unwrap();
    let mut k = key("joins-key", "ñ", &["documents:search"], &["books"], 5);
    k.autodelete = true;
    k.joins = json!({"authors": {"denied_fields": [], "allowed_fields": ["name"]}});
    am.create_key(k).unwrap();
    let get = |k: &str| String::from_utf8(s.store.get(k).unwrap().unwrap()).unwrap();
    assert_eq!(s.store.get("$KN").unwrap().unwrap(), [0, 0, 0, 2]);
    assert_eq!(
        get("$KP_0"),
        r#"{"actions":["*"],"autodelete":false,"collections":["*"],"description":"d","expires_at":64723363199,"id":0,"value":"abc"}"#
    );
    assert_eq!(
        get("$KP_1"),
        r#"{"actions":["documents:search"],"autodelete":true,"collections":["books"],"description":"ñ","expires_at":5,"id":1,"joins":{"authors":{"allowed_fields":["name"],"denied_fields":[]}},"value":"joins-key"}"#
    );
    am.remove_key(0).unwrap();
    assert!(s.store.get("$KP_0").unwrap().is_none());
    // The counter is not reused after a delete.
    assert_eq!(am.create_key(key("again", "", &["*"], &["*"], 1)).unwrap().id, 2);
    assert_eq!(s.store.get("$KN").unwrap().unwrap(), [0, 0, 0, 3]);
}

#[test]
fn keys_without_optional_fields_load_with_defaults() {
    // Keys stored by versions before `expires_at` / `autodelete` existed.
    let s = TempStore::new();
    s.store
        .insert("$KP_0", r#"{"actions":["*"],"collections":["*"],"description":"old","id":0,"value":"oldkey"}"#)
        .unwrap();
    let am = s.auth("bootstrap-key");
    let k = am.get_key(0).unwrap();
    assert_eq!((k.expires_at, k.autodelete), (FUTURE_TS, false));
    assert!(am.authenticate("collections:list", &[ck("", "oldkey")], &()).is_some());
}

#[test]
fn regex_collections_match_whole_names_and_reject_bad_patterns() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    am.create_key(key("re1", "", &["*"], &["books"], FUTURE_TS)).unwrap();
    am.create_key(key("re2", "", &["*"], &["a)(b"], FUTURE_TS)).unwrap();
    am.create_key(key("re3", "", &["*"], &[r"\d+"], FUTURE_TS)).unwrap();
    let get = |k: &str, c: &str| am.authenticate("collections:get", &[ck(c, k)], &()).is_some();
    assert!(get("re1", "books"));
    assert!(!get("re1", "books2"));
    assert!(!get("re1", "my-books"));
    // Equal names pass before any regex; an invalid pattern matches nothing else, and is not repaired by
    // the anchoring group ("(?:a)(b)" would match "ab").
    assert!(get("re2", "a)(b"));
    assert!(!get("re2", "ab"));
    assert!(get("re3", "2024"));
    assert!(!get("re3", "٣")); // ASCII digits only, like ECMAScript `\d`

    // Inline flags and named groups throw in libstdc++'s ECMAScript grammar, so they allow nothing.
    am.create_key(key("re4", "", &["*"], &["(?i)books", "(?P<n>movies)", "(?:bo)oks", r"\(?x", "[(?]y"], FUTURE_TS))
        .unwrap();
    assert!(!get("re4", "BOOKS"));
    assert!(!get("re4", "movies"));
    assert!(get("re4", "(?i)books"));
    assert!(get("re4", "books"));
    assert!(get("re4", "x"));
    assert!(get("re4", "(x"));
    assert!(get("re4", "?y"));
}

#[test]
fn bootstrap_key_short_circuits() {
    let s = TempStore::new();
    let am = s.auth("boot");
    am.create_key(key("good", "", &["documents:search"], &["a"], FUTURE_TS)).unwrap();
    // A failing pair before the bootstrap key fails; pairs after it are not checked.
    assert!(am.authenticate("documents:search", &[ck("b", "good"), ck("x", "boot")], &()).is_none());
    let e = am.authenticate("documents:search", &[ck("a", "good"), ck("x", "boot"), ck("y", "bad")], &()).unwrap();
    assert_eq!(e.len(), 3);
    assert!(am.authenticate("documents:search", &[ck("a", "")], &()).is_none());
    // health routes
    let params = BTreeMap::new();
    let am = am.with_health_rusage_api_key("rusage");
    let rusage = ["health_with_rusage"];
    assert!(am.handle_authentication(&req("GET", &["health"], &params, "", ""), &()).authenticated);
    assert!(!am.handle_authentication(&req("POST", &["health"], &params, "", ""), &()).authenticated);
    let out = am.handle_authentication(&req("GET", &rusage, &params, "", "rusage"), &());
    assert!(out.authenticated);
    assert_eq!(out.api_key_prefix, "rusa");
    assert!(am.handle_authentication(&req("GET", &rusage, &params, "", "boot"), &()).authenticated);
    assert!(!am.handle_authentication(&req("GET", &rusage, &params, "", "good"), &()).authenticated);
    assert!(!am.handle_authentication(&req("GET", &rusage, &params, "", ""), &()).authenticated);
}

#[test]
fn concurrent_creates_get_distinct_ids() {
    let s = TempStore::new();
    let am = std::sync::Arc::new(s.auth("boot"));
    let ids: Vec<u32> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..8)
            .map(|t| {
                let am = am.clone();
                sc.spawn(move || {
                    (0..25)
                        .map(|i| am.create_key(key(&format!("k{t}-{i}"), "", &["*"], &["*"], 1)).unwrap().id)
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let mut sorted = ids;
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted, (0..200).collect::<Vec<_>>());
    assert_eq!(s.store.get("$KN").unwrap().unwrap(), 200u32.to_be_bytes());
}
