//! Replays requests recorded against typesense/typesense:31.0.rc25 (tests/fixtures/v31_keys_auth.json:
//! status and body of each) through the port, and the v31 auth tests on merging a scoped key's filter.
//!
//! The recorder ran each case through a fresh v31: key
//! management with good and bad bodies, then authorization of searches, multi searches and other routes with
//! regular and scoped keys. Here every case goes through `handle_authentication`; a 401 must match v31's,
//! `/keys` answers must match byte for byte, and for authorized searches the collection auth resolved and the
//! parameters a scoped key merges (with ts-query's `apply_embedded_params`) must be the ones v31 searched with.

mod common;

use common::{TempStore, copy_dir};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use ts_auth::handlers;
use ts_auth::{AUTH_RESOLVED_COLLECTION_PARAM, AuthManager, AuthRequest};
use ts_query::params::{add_item_to_params, apply_embedded_params};
use ts_schema::ApiError;

const FORBIDDEN: &str = r#"{"message": "Forbidden - a valid `x-typesense-api-key` header must be sent."}"#;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/v31_keys_auth.json")).unwrap()
}

fn message(e: &ApiError) -> String {
    ts_json::to_string(&json!({ "message": e.message }))
}

fn keys_call(
    am: &AuthManager,
    method: &str,
    route: &str,
    params: &BTreeMap<String, String>,
    body: &[u8],
    c: &Value,
) -> (u16, String) {
    let id = params.get("id").map_or("", String::as_str);
    let r = match (method, route) {
        ("GET", "/keys") => handlers::get_keys(am),
        ("GET", "/keys/:id") => handlers::get_key(am, id),
        ("POST", "/keys") => {
            // v31 generated the value of a create without one; reuse it so the bodies compare.
            let recorded: Value = c["response"].as_str().and_then(|r| serde_json::from_str(r).ok()).unwrap_or_default();
            handlers::post_create_key(am, body, recorded["value"].as_str().unwrap_or("not-generated"))
        }
        ("PATCH", "/keys/:id") => handlers::patch_key(am, id, body),
        ("DELETE", "/keys/:id") => handlers::del_key(am, id),
        other => panic!("no keys handler for {other:?}"),
    };
    match r {
        Ok(v) => (if method == "POST" { 201 } else { 200 }, ts_json::to_string(&v)),
        Err(e) => (e.code, message(&e)),
    }
}

/// Cases where the port answers differently from rc25 on purpose.
fn known_difference(id: &str) -> Option<&'static str> {
    match id {
        "multi-scoped-preset" => Some(
            "rc25 predates v31 6c0de96c (src/auth_manager.cpp:255): it authorizes the search for collection \"\" \
             and answers 404 Collection not found; the reference source resolves the preset's collection, books",
        ),
        "auth-regex-lookahead" => Some(
            "the collection pattern `(?=b)books` has a lookahead, which std::regex runs and the regex crate does \
             not have: v31 allows `books`, the port allows nothing for that pattern",
        ),
        _ => None,
    }
}

#[test]
fn replay_v31_recorded_cases() {
    let fx = fixture();
    let s = TempStore::new();
    let am = s.auth(fx["bootstrap_key"].as_str().unwrap());
    let mut presets: HashMap<String, Value> = HashMap::new();
    let mut failures = Vec::new();
    let (mut compared, mut no_response, mut differences) = (0, Vec::new(), Vec::new());

    for c in fx["cases"].as_array().unwrap() {
        let id = c["id"].as_str().unwrap();
        let (method, route, kind) =
            (c["method"].as_str().unwrap(), c["route"].as_str().unwrap(), c["kind"].as_str().unwrap());
        let parts: Vec<&str> = route.split('/').filter(|p| !p.is_empty()).collect();
        let params: BTreeMap<String, String> = c["params"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
            .collect();
        let body = c["body"].as_str().unwrap_or("").as_bytes();
        let status = c["status"].as_u64().unwrap() as u16;
        let response = c["response"].as_str();
        let mut fail = |what: String| failures.push(format!("{id}: {what}"));

        let out = am.handle_authentication(
            &AuthRequest { method, route: &parts, params: &params, body, api_key: c["key"].as_str().unwrap_or("") },
            &presets,
        );
        compared += 1;
        if !out.authenticated {
            if let Some(why) = known_difference(id).filter(|_| status != 401) {
                differences.push(format!("{id}: rejected, v31 answered {status}; {why}"));
            } else if status != 401 || response != Some(FORBIDDEN) {
                fail(format!("rejected, v31 answered {status} {response:?}"));
            }
            continue;
        }
        if status == 401 {
            fail("authorized, v31 answered 401".into());
            continue;
        }

        match kind {
            "keys" => {
                let (st, text) = keys_call(&am, method, route, &params, body, c);
                if c["v31_no_response"] == true {
                    // v31 throws in a GET handler and never answers; the port answers 400.
                    if (st, text.as_str()) != (400, r#"{"message":"Bad request."}"#) {
                        fail(format!("v31 gave no answer; port answered {st} {text}"));
                    }
                    no_response.push(id.to_string());
                } else if st != status || Some(text.as_str()) != response {
                    fail(format!("port {st} {text}\n      v31 {status} {}", response.unwrap_or("")));
                }
            }
            "setup" if route == "/presets/:name" => {
                let preset: Value = serde_json::from_slice(body).unwrap();
                presets.insert(params["name"].clone(), preset["value"].clone());
            }
            "search" => {
                let recorded: Value = response.and_then(|r| serde_json::from_str(r).ok()).unwrap_or_default();
                // The collection v31 searched, per search, where it answered one.
                let searched: Vec<Option<&str>> = match recorded.get("results").and_then(Value::as_array) {
                    Some(results) => results.iter().map(|r| r["request_params"]["collection_name"].as_str()).collect(),
                    None => vec![recorded["request_params"]["collection_name"].as_str()],
                };
                for (i, e) in out.embedded_params.iter().enumerate() {
                    let resolved = e[AUTH_RESOLVED_COLLECTION_PARAM].as_str().unwrap();
                    let v31 = searched.get(i).copied().flatten();
                    // A search without a collection resolves to "" and v31 answers it 404.
                    let v31_resolved = v31.unwrap_or("");
                    if status == 200 && resolved != v31_resolved && !(v31.is_none() && resolved.is_empty()) {
                        match known_difference(id) {
                            Some(why) => differences.push(format!("{id}: resolved {resolved:?}; {why}")),
                            None => fail(format!("search {i} authorized for {resolved:?}, v31 searched {v31:?}")),
                        }
                    }
                }
                if method == "GET" {
                    let mut p = params;
                    let applied = apply_embedded_params(&out.embedded_params[0], &mut p);
                    let v31_apply_error = response.is_some_and(|r| r.contains("Error applying search parameters"));
                    match (&applied, v31_apply_error) {
                        (Err(e), true) if Some(message(e).as_str()) == response => {}
                        (Ok(()), false) => {
                            for (k, v) in c["expect_params"].as_object().into_iter().flatten() {
                                if p.get(k).map(String::as_str) != v.as_str() {
                                    fail(format!("param {k} = {:?}, expected {v}", p.get(k)));
                                }
                            }
                        }
                        _ => fail(format!("embedded params: {applied:?}, v31 {status} {response:?}")),
                    }
                }
            }
            _ => {}
        }
    }
    eprintln!(
        "{compared} cases compared; v31 gave no answer to {no_response:?}; differences by design: {differences:#?}"
    );
    assert!(failures.is_empty(), "{} mismatches:\n{}", failures.len(), failures.join("\n"));
    assert_eq!(no_response, ["get-non-numeric", "get-out-of-range", "list-with-split-prefix", "get-split-prefix"]);
    assert_eq!(differences.len(), 2);
}

/// The `$KN` and `$KP_*` rows of the v31 data dir the fixture was recorded on (after the last case).
fn store_rows() -> Value {
    serde_json::from_str(include_str!("fixtures/v31_store_rows.json")).unwrap()
}

fn final_listing() -> String {
    let fx = fixture();
    let c = fx["cases"].as_array().unwrap().iter().find(|c| c["id"] == "list-final").unwrap();
    c["response"].as_str().unwrap().to_string()
}

#[test]
fn v31_stored_rows_load_and_round_trip() {
    let rows = store_rows();
    let s = TempStore::new();
    let next_id: Vec<u8> = rows["next_id_be"].as_array().unwrap().iter().map(|b| b.as_u64().unwrap() as u8).collect();
    s.store.insert("$KN", &next_id).unwrap();
    for (k, v) in rows["rows"].as_object().unwrap() {
        s.store.insert(k, v.as_str().unwrap()).unwrap();
    }
    let am = s.auth("tsauth-boot-key-v31");
    assert_eq!(ts_json::to_string(&handlers::get_keys(&am).unwrap()), final_listing());
    // What the port would store for each key is byte for byte what v31 stored.
    for (k, v) in rows["rows"].as_object().unwrap() {
        let id: u32 = k.strip_prefix("$KP_").unwrap().parse().unwrap();
        assert_eq!(ts_json::to_string(&am.get_key(id).unwrap().to_json()), v.as_str().unwrap(), "{k}");
    }
    // The id counter continues where v31 left it.
    let next = u32::from_be_bytes(next_id.try_into().unwrap());
    let k = am.create_key(ts_auth::ApiKey::new("after-v31", "", vec!["*".into()], vec!["*".into()], 1)).unwrap();
    assert_eq!(k.id, next);
}

/// Opens a v31 data dir directly (a copy of it): `TS_AUTH_V31_DB=<data dir>/db cargo test -- --ignored`.
/// With `TS_AUTH_DUMP=1` it prints the rows in the format of fixtures/v31_store_rows.json.
#[test]
#[ignore = "needs TS_AUTH_V31_DB, a v31 RocksDB directory"]
fn loads_v31_data_dir() {
    let src = PathBuf::from(std::env::var("TS_AUTH_V31_DB").unwrap());
    let dir = std::env::temp_dir().join(format!("ts-auth-v31-db-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir);
    let copy = TempStore::open(dir);
    let kn = copy.store.get("$KN").unwrap().unwrap();
    let rows: serde_json::Map<String, Value> = copy
        .store
        .scan_prefix("$KP_")
        .map(|r| r.unwrap())
        .map(|(k, v)| (String::from_utf8(k.to_vec()).unwrap(), String::from_utf8(v.to_vec()).unwrap().into()))
        .collect();
    if std::env::var("TS_AUTH_DUMP").is_ok() {
        println!("{}", serde_json::to_string_pretty(&json!({"next_id_be": kn, "rows": rows})).unwrap());
    }
    let am = copy.auth("tsauth-boot-key-v31");
    assert_eq!(ts_json::to_string(&handlers::get_keys(&am).unwrap()), final_listing());
}

// --- v31 tests that merge filters ---------------------------------------------------------------------

fn filter_param(f: &str) -> BTreeMap<String, String> {
    [("filter_by".to_string(), f.to_string())].into()
}

#[test]
fn rejects_unterminated_filter_before_appending_embedded_filter() {
    // test/auth_manager_test.cpp RejectsUnterminatedFilterBeforeAppendingEmbeddedFilter
    let embedded = json!("tenant:=A");
    let mut params = filter_param("status:=open) || tenant:=B || name:=`zz");
    assert!(!add_item_to_params(&mut params, "filter_by", &embedded, true));
    assert_eq!(params["filter_by"], "status:=open) || tenant:=B || name:=`zz");

    let mut params = filter_param("$C(x:=(1");
    assert!(!add_item_to_params(&mut params, "filter_by", &embedded, true));
    assert_eq!(params["filter_by"], "$C(x:=(1");

    let mut params = filter_param("status:=open && name:=`zz`");
    assert!(add_item_to_params(&mut params, "filter_by", &embedded, true));
    assert_eq!(params["filter_by"], "(status:=open && name:=`zz`) && (tenant:=A)");
}

#[test]
fn appends_embedded_join_filter_without_merging() {
    // test/auth_manager_test.cpp AppendsEmbeddedJoinFilterWithoutMerging
    let embedded = json!("$iso(tenant:=A)");
    let mut params = filter_param("$iso(status:=closed || tenant:=B)");
    assert!(add_item_to_params(&mut params, "filter_by", &embedded, true));
    assert_eq!(params["filter_by"], "($iso(status:=closed || tenant:=B)) && ($iso(tenant:=A))");

    let mut params = filter_param("$iso(id:=zzz) || amt:>0");
    assert!(add_item_to_params(&mut params, "filter_by", &embedded, true));
    assert_eq!(params["filter_by"], "($iso(id:=zzz) || amt:>0) && ($iso(tenant:=A))");
}

#[test]
fn multi_search_embedded_keys_filter_merging() {
    // test/core_api_utils_test.cpp MultiSearchEmbeddedKeys: the search's params are added without overwriting
    // (a filter is joined), then the embedded ones with overwriting.
    let embedded: serde_json::Map<String, Value> =
        std::iter::once(("filter_by".to_string(), json!("foo: bar"))).collect();
    let run = |req_filter: &str, search_filter: &str| {
        let mut params = filter_param(req_filter);
        assert!(add_item_to_params(&mut params, "filter_by", &json!(search_filter), false));
        apply_embedded_params(&embedded, &mut params).unwrap();
        params["filter_by"].clone()
    };
    assert_eq!(run("user_id: 100", "age: > 100"), "((user_id: 100) && (age: > 100)) && (foo: bar)");
    assert_eq!(run("", "age: > 100"), "((age: > 100)) && (foo: bar)");
    assert_eq!(run("user_id: 100", ""), "((user_id: 100)) && (foo: bar)");
    assert_eq!(run("", ""), "(foo: bar)");

    // Embedded params overwrite the request's; without a request value they are just added.
    let mut limit: serde_json::Map<String, Value> =
        std::iter::once(("limit_multi_searches".to_string(), json!(0))).collect();
    let mut params: BTreeMap<String, String> = [("limit_multi_searches".to_string(), "100".to_string())].into();
    apply_embedded_params(&limit, &mut params).unwrap();
    assert_eq!(params["limit_multi_searches"], "0");
    limit.insert(AUTH_RESOLVED_COLLECTION_PARAM.into(), json!("pinned"));
    limit.insert("expires_at".into(), json!(1));
    limit.insert("__typesense_join_policy".into(), json!({}));
    let mut params = BTreeMap::new();
    apply_embedded_params(&limit, &mut params).unwrap();
    assert_eq!(
        params,
        [("collection", "pinned"), ("limit_multi_searches", "0")].map(|(k, v)| (k.into(), v.into())).into()
    );
}

#[test]
fn non_scalar_embedded_param_is_an_error() {
    let embedded: serde_json::Map<String, Value> = std::iter::once(("facet_by".to_string(), json!(["a"]))).collect();
    let mut params = BTreeMap::new();
    assert_eq!(
        apply_embedded_params(&embedded, &mut params),
        Err(ApiError::bad_request("Error applying search parameters inside Scoped Search API key"))
    );
    // Without an existing request filter the embedded one is added as is, unchecked.
    let mut params = BTreeMap::new();
    assert!(add_item_to_params(&mut params, "filter_by", &json!("a:`b"), true));
    assert_eq!(params["filter_by"], "a:`b");
}
