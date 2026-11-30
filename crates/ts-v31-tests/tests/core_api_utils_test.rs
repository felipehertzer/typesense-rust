//! v31 `test/core_api_utils_test.cpp`, ported (see `src/lib.rs`): v31's `core_api` handlers are the Rust
//! server's routes (`ts_server::routes::handle`), driven with an `http_req` / `http_res` of the test's own.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    non_camel_case_types,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

use std::collections::BTreeMap;
use ts_server::routes::H;
use ts_v31_tests::handlers;
use ts_v31_tests::http_api::*;
use ts_v31_tests::*;

handlers! {
    post_multi_search => H::MultiSearch,
    get_search => H::Search,
    post_proxy => H::Proxy,
    get_fetch_document => H::FetchDocument,
    get_collections => H::GetCollections,
    patch_update_collection => H::UpdateCollection,
    del_remove_documents => H::DeleteDocuments,
    del_remove_document => H::DeleteDocument,
    post_conversation_model => H::PostConversationModel,
    get_conversation_models => H::GetConversationModels,
    get_conversation_model => H::GetConversationModel,
    del_conversation_model => H::DeleteConversationModel,
    put_curation_set_item => H::PutCurationItem,
    get_synonym_set_items => H::GetSynonymItems,
    get_curation_set_items => H::GetCurationItems,
    get_collection_summary => H::GetCollection,
    post_create_collection => H::CreateCollection,
}

/// `get_export_documents(req, res)`: the export streamed into `res.body`.
fn get_export_documents(env: &Env, req: &mut HttpReq, res: &mut HttpRes) -> bool {
    let st = env.server();
    let Some(c) = env.mgr.get(req.params.get("collection").map(String::as_str).unwrap_or("")) else {
        res.status_code = 404;
        res.body = r#"{"message": "Collection not found"}"#.into();
        return false;
    };
    let r = ts_server::http::Req {
        params: req.params.clone(),
        body: Vec::new(),
        api_key: String::new(),
        embedded_params: req.embedded_params_vec.iter().map(|e| e.as_object().cloned().unwrap_or_default()).collect(),
        client_ip: req.client_ip.clone(),
        metadata: String::new(),
    };
    let prep = (|| {
        let inc_exc = ts_server::routes::include_exclude(
            &c,
            &r,
            r.params.get("filter_by").map(String::as_str).unwrap_or(""),
            &*st.manager,
        )?;
        let source = ts_server::routes::export_source(&c, &r, &*st.manager)?;
        Ok::<_, ts_schema::ApiError>((inc_exc, source))
    })();
    let (inc_exc, source) = match prep {
        Ok(x) => x,
        Err(e) => {
            res.status_code = u32::from(e.code);
            res.body = ts_json::to_string(&json!({"message": e.message}));
            return false;
        }
    };
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    let mgr = st.manager.clone();
    let worker = std::thread::spawn(move || ts_server::routes::export_documents(&mgr, &c, source, inc_exc, tx));
    let mut out = Vec::new();
    while let Some(Ok(chunk)) = rx.blocking_recv() {
        out.extend_from_slice(&chunk);
    }
    let _ = worker.join();
    res.status_code = 200;
    res.body = String::from_utf8_lossy(&out).into_owned();
    true
}

/// v31 `hash_request(req)`: the response cache's key of the request.
fn hash_request(req: &HttpReq) -> u64 {
    let (method, parts) = req.route.clone().unwrap_or_else(|| {
        ("GET".into(), vec!["collections".into(), ":collection".into(), "documents".into(), "search".into()])
    });
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let embedded: Vec<serde_json::Map<String, Value>> =
        req.embedded_params_vec.iter().map(|e| e.as_object().cloned().unwrap_or_default()).collect();
    ts_server::cache::key(&method, &parts, req.body.as_bytes(), &req.params, &embedded)
}

/// v31 `use_response_cache(params)`: the server's check.
fn use_response_cache(params: &BTreeMap<String, String>) -> bool {
    ts_server::cache::wanted(params)
}

/// The fixture's `setupCollection`: the `conversation_store` collection.
fn setup_collection(env: &Env) {
    let schema = parse(
        r#"{"name": "conversation_store", "fields": [
        {"name": "conversation_id", "type": "string"}, {"name": "role", "type": "string", "index": false},
        {"name": "message", "type": "string", "index": false}, {"name": "timestamp", "type": "int32", "sort": true}]}"#,
    );
    let _ = env.create_collection_json(schema);
}

/// `AzureConversationModel::get_minimum_required_bytes()` (the OpenAI-style providers' markers).
fn azure_minimum_required_bytes() -> u64 {
    ts_engine::conversation::model::minimum_required_bytes(&json!({"model_name": "azure/x"})).unwrap_or(0) as u64
}

/// `ConversationModelManager::insert_model_for_testing(id, model)`.
fn insert_conversation_model(env: &Env, id: impl AsRef<str>, model: Value) {
    env.mgr.conversations().insert_model(id.as_ref(), model);
}

/// v31 `route_path(method, parts, handler, async_req, async_res)`.
#[derive(Debug, Clone)]
struct RoutePath {
    method: String,
    parts: Vec<String>,
}
impl RoutePath {
    fn route(&self) -> (String, Vec<String>) {
        (self.method.clone(), self.parts.clone())
    }
}
/// v31 dispatches on the handler (`rpath.handler == post_multi_search`): a known handler gets the method and
/// path the server serves it at, whatever the test wrote.
fn route_path<F: 'static, P: AsRef<[S]>, S: AsRef<str>>(
    method: &str,
    parts: P,
    handler: F,
    _async_req: bool,
    _async_res: bool,
) -> RoutePath {
    if let Some(h) = handler_route(&handler)
        && let Some(r) = ts_server::routes::table().into_iter().find(|r| r.handler == h)
    {
        return RoutePath { method: r.method.to_string(), parts: r.parts.iter().map(|p| p.to_string()).collect() };
    }
    RoutePath { method: method.to_string(), parts: parts.as_ref().iter().map(|p| p.as_ref().to_string()).collect() }
}

/// v31 `handle_authentication(params, embedded_params_vec, body, route, api_key)`: the server's check; the
/// embedded params (one per search) replace `embedded`.
fn handle_authentication(
    env: &Env,
    params: &mut BTreeMap<String, String>,
    embedded: &mut Vec<Value>,
    body: &str,
    route: &RoutePath,
    api_key: impl AsRef<str>,
) -> bool {
    let st = env.server();
    let parts: Vec<&str> = route.parts.iter().map(String::as_str).collect();
    let presets = st.manager.presets();
    let out = st.auth.handle_authentication(
        &ts_auth::AuthRequest {
            method: &route.method,
            route: &parts,
            params,
            body: body.as_bytes(),
            api_key: api_key.as_ref(),
        },
        &*presets,
    );
    *embedded = out.embedded_params.into_iter().map(Value::Object).collect();
    out.authenticated
}

/// `handle_authentication(…, &api_key_prefix)`: also the key prefixes the access log shows.
fn handle_authentication_with_prefix(
    env: &Env,
    params: &mut BTreeMap<String, String>,
    embedded: &mut Vec<Value>,
    body: &str,
    route: &RoutePath,
    api_key: impl AsRef<str>,
    prefix: &mut String,
) -> bool {
    let st = env.server();
    let parts: Vec<&str> = route.parts.iter().map(String::as_str).collect();
    let presets = st.manager.presets();
    let out = st.auth.handle_authentication(
        &ts_auth::AuthRequest {
            method: &route.method,
            route: &parts,
            params,
            body: body.as_bytes(),
            api_key: api_key.as_ref(),
        },
        &*presets,
    );
    *embedded = out.embedded_params.into_iter().map(Value::Object).collect();
    *prefix = out.api_key_prefix;
    out.authenticated
}

/// v31 `get_collections_for_auth`: the (collection, key) pairs, and an empty embedded object for each.
fn get_collections_for_auth(
    env: &Env,
    params: &BTreeMap<String, String>,
    body: impl AsRef<str>,
    route: &RoutePath,
    api_key: impl AsRef<str>,
    collections: &mut Vec<ts_auth::CollectionKey>,
    embedded: &mut Vec<Value>,
) {
    let st = env.server();
    let parts: Vec<&str> = route.parts.iter().map(String::as_str).collect();
    let presets = st.manager.presets();
    let found = ts_auth::collections_for_auth(
        &ts_auth::AuthRequest {
            method: &route.method,
            route: &parts,
            params,
            body: body.as_ref().as_bytes(),
            api_key: api_key.as_ref(),
        },
        &*presets,
    );
    embedded.extend(found.iter().map(|_| json!({})));
    collections.extend(found);
}

/// `StringUtils::hmac(parent, params) + parent.substr(0, PREFIX_LEN) + params`: a scoped key before base64.
fn scoped_key_payload(parent: &str, params: &str) -> String {
    let prefix = parent.get(..ts_auth::PREFIX_LEN).unwrap_or(parent);
    format!("{}{prefix}{params}", ts_auth::hmac_sha256_base64(parent.as_bytes(), params.as_bytes()))
}

/// `StringUtils::randstring(n)`.
fn randstring(n: usize) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut x = NEXT.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ std::process::id() as u64;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (b'a' + (x % 26) as u8) as char
        })
        .collect()
}

/// A request through the server's whole pipeline (`route_request`: authentication with `key`, the response
/// cache, the handler), as v31's handlers run behind its HTTP server: its status and body.
fn pipeline(env: &Env, method: &str, uri: &str, body: &str, key: &str) -> (u16, String) {
    let st = env.server();
    let req = axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .header("x-typesense-api-key", key)
        .body(axum::body::Body::from(body.to_string()))
        .unwrap();
    http_api::block_on(async move {
        let res = ts_server::route_request(st, req).await;
        let status = res.status().as_u16();
        let b = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
        (status, String::from_utf8_lossy(&b).into_owned())
    })
}

/// The query string of `params`, encoded.
fn query_string(params: &[(&str, &str)]) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", ts_engine::manager::url_encode(k), ts_engine::manager::url_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}
#[test]
fn StatefulRemoveDocs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 2, &fields, "points").get();

    for i in 0..100 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    let mut done = false;
    let mut deletion_state = DeletionShim::default();
    deletion_state.set_collection(&coll1);
    deletion_state.num_removed = 0;

    // single document match

    let mut filter_results = FilterResult::default();
    coll1.get_filter_ids_with_lock("points: 99", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 5, &mut done);
    assert_eq!(1, deletion_state.num_removed);
    assert!(done);

    // match 12 documents (multiple batches)

    deletion_state.index_ids.clear();
    deletion_state.offsets.clear();
    deletion_state.num_removed = 0;

    coll1.get_filter_ids_with_lock("points:< 11", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 4, &mut done);
    assert_eq!(4, deletion_state.num_removed);
    assert!(!done);

    stateful_remove_docs(&env, &mut deletion_state, 4, &mut done);
    assert_eq!(8, deletion_state.num_removed);
    assert!(!done);

    stateful_remove_docs(&env, &mut deletion_state, 4, &mut done);
    assert_eq!(11, deletion_state.num_removed);
    assert!(done);

    // match 9 documents (multiple batches)

    deletion_state.index_ids.clear();
    deletion_state.offsets.clear();
    deletion_state.num_removed = 0;

    coll1.get_filter_ids_with_lock("points:< 20", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 7, &mut done);
    assert_eq!(7, deletion_state.num_removed);
    assert!(!done);

    stateful_remove_docs(&env, &mut deletion_state, 7, &mut done);
    assert_eq!(9, deletion_state.num_removed);
    assert!(done);

    // fetch raw document IDs
    for i in 0..100 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    deletion_state.index_ids.clear();
    deletion_state.offsets.clear();
    deletion_state.num_removed = 0;

    coll1.get_filter_ids_with_lock("id:[0, 1, 2]", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 5, &mut done);
    assert_eq!(3, deletion_state.num_removed);
    assert!(done);

    // delete single doc

    deletion_state.index_ids.clear();
    deletion_state.offsets.clear();
    deletion_state.num_removed = 0;

    coll1.get_filter_ids_with_lock("id :10", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 5, &mut done);
    assert_eq!(1, deletion_state.num_removed);
    assert!(done);

    deletion_state.index_ids.clear();
    deletion_state.offsets.clear();
    deletion_state.num_removed = 0;

    filter_results = FilterResult::default();
    // bad filter query
    let mut op = coll1.get_filter_ids_with_lock("bad filter", &mut filter_results);
    assert!(!op.ok());
    assert_eq!("Could not parse the filter query.", op.error());

    let mut should_timeout = true;
    let mut validate_field_names = true;
    op = coll1.get_filter_ids_with_lock_opts("foo: 99", &mut filter_results, should_timeout, validate_field_names);
    assert!(!op.ok());
    assert_eq!("Could not find a filter field named `foo` in the schema.", op.error());

    validate_field_names = false.clone();
    op = coll1.get_filter_ids_with_lock_opts("foo: 99", &mut filter_results, should_timeout, validate_field_names);
    assert!(op.ok(), "{}", op.error());
    assert_eq!(0, filter_results.count);
    assert!(filter_results.docs.is_empty());

    env.drop_collection("coll1");
}

#[test]
fn MultiSearchEmbeddedKeys() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    req.set_param("filter_by", "user_id: 100");
    let mut body = json!({});
    body["searches"] = json!(json!([]));
    let mut search = json!({});
    search["collection"] = json!("users");
    search["filter_by"] = json!("age: > 100");
    body["searches"].push_back(search.clone());

    req.body = body.dump();
    let mut embedded_params = json!({});
    embedded_params["filter_by"] = json!("foo: bar");
    req.embedded_params_vec.push_back(embedded_params.clone());

    post_multi_search(&env, &mut req, &mut res);

    // ensure that req params are appended to (embedded params are also rolled into req params)
    assert_eq!("((user_id: 100) && (age: > 100)) && (foo: bar)", req.param("filter_by"));

    // when empty filter_by is present in req params, don't add ()
    req.set_param("filter_by", "");
    post_multi_search(&env, &mut req, &mut res);
    assert_eq!("((age: > 100)) && (foo: bar)", req.param("filter_by"));

    // when empty filter_by in collection search params, don't add ()
    req.set_param("filter_by", "user_id: 100");
    search["filter_by"] = json!("");
    body["searches"].clear();
    body["searches"].push_back(search.clone());
    req.body = body.dump();
    post_multi_search(&env, &mut req, &mut res);
    assert_eq!("((user_id: 100)) && (foo: bar)", req.param("filter_by"));

    // when both are empty, don't add ()
    req.set_param("filter_by", "");
    search["filter_by"] = json!("");
    body["searches"].clear();
    body["searches"].push_back(search.clone());
    req.body = body.dump();
    post_multi_search(&env, &mut req, &mut res);
    assert_eq!("(foo: bar)", req.param("filter_by"));

    // try setting max search limit
    req.embedded_params_vec[0]["limit_multi_searches"] = json!(0);
    assert!(!post_multi_search(&env, &mut req, &mut res));
    assert_eq!("{\"message\":\"Number of multi searches exceeds `limit_multi_searches` parameter.\"}", res.body);

    req.embedded_params_vec[0]["limit_multi_searches"] = json!(1);
    assert!(post_multi_search(&env, &mut req, &mut res));

    // req params must be overridden by embedded param
    req.embedded_params_vec[0]["limit_multi_searches"] = json!(0);
    req.set_param("limit_multi_searches", "100");
    assert!(!post_multi_search(&env, &mut req, &mut res));
    assert_eq!("{\"message\":\"Number of multi searches exceeds `limit_multi_searches` parameter.\"}", res.body);

    // use req params if embedded param not present
    req.embedded_params_vec[0].erase("limit_multi_searches");
    assert!(post_multi_search(&env, &mut req, &mut res));
}

#[test]
fn ScopedKeyEmbeddedCollectionCanSupplyMissingMultiSearchCollection() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "scoped_coll",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut scoped_coll = op.get();
    scoped_coll.add_with(r#"{"id":"1","title":"scoped doc"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT);

    let mut parent_key = api_key_t(
        "ScopedKeyMissingCollection1",
        "scoped search parent",
        ["documents:search"],
        ["scoped_coll"],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    let mut key_op = env.getAuthManager().create_key(parent_key.clone());
    assert!(key_op.ok(), "{}", key_op.error());

    let mut custom_params = (r#"{"collection":"scoped_coll"}"#).to_string();
    let mut scoped_key_payload = (scoped_key_payload(&parent_key.value, &custom_params)).to_string();
    let mut scoped_key = (ts_auth::base64_encode(scoped_key_payload.as_bytes())).to_string();

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    let mut body = json!({});
    let mut search = json!({"q": "scoped", "query_by": "title"});
    body["searches"] = json!(json!([]));
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    let mut rpath_multi_search = route_path("POST", ["multi_search"], post_multi_search, false, false);
    assert!(handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_multi_search,
        &scoped_key
    ));
    assert_eq!("scoped_coll", req.embedded_params_vec[0]["__typesense_authorized_collection"].s());

    assert!(post_multi_search(&env, &mut req, &mut res));

    let mut response = parse(&res.body);
    assert_eq!("scoped_coll", response["results"][0]["request_params"]["collection_name"].s());
    assert_eq!(1, response["results"][0]["found"].i());
    assert_eq!("scoped doc", response["results"][0]["hits"][0]["document"]["title"].s());
}

#[test]
fn ScopedKeyPresetCanSupplyMissingMultiSearchCollection() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "scoped_coll",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut scoped_coll = op.get();
    scoped_coll.add_with(r#"{"id":"1","title":"scoped doc"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT);

    let mut parent_key = api_key_t(
        "ScopedPresetMissingCollection1",
        "scoped search parent",
        ["documents:search"],
        ["scoped_coll"],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    let mut key_op = env.getAuthManager().create_key(parent_key.clone());
    assert!(key_op.ok(), "{}", key_op.error());

    assert!(env.upsert_preset("scoped_preset", parse(r#"{"collection":"scoped_coll","per_page":1}"#)).ok());
    let mut custom_params = (r#"{"preset":"scoped_preset"}"#).to_string();
    let mut scoped_key_payload = (scoped_key_payload(&parent_key.value, &custom_params)).to_string();
    let mut scoped_key = (ts_auth::base64_encode(scoped_key_payload.as_bytes())).to_string();

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    let mut body = json!({});
    let mut search = json!({"q": "scoped", "query_by": "title"});
    body["searches"] = json!(json!([]));
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    let mut rpath_multi_search = route_path("POST", ["multi_search"], post_multi_search, false, false);
    assert!(handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_multi_search,
        &scoped_key
    ));
    assert_eq!("scoped_coll", req.embedded_params_vec[0]["__typesense_authorized_collection"].s());

    assert!(post_multi_search(&env, &mut req, &mut res));

    let mut response = parse(&res.body);
    assert_eq!("scoped_coll", response["results"][0]["request_params"]["collection_name"].s());
    assert_eq!(1, response["results"][0]["found"].i());
    assert_eq!("scoped doc", response["results"][0]["hits"][0]["document"]["title"].s());

    let mut other_schema = parse(r#"{"name":"other_scoped_coll","fields":[{"name":"title","type":"string"}]}"#);
    let mut other_op = env.create_collection_json(other_schema.clone());
    assert!(other_op.ok(), "{}", other_op.error());
    assert!(
        other_op
            .get()
            .add_with(r#"{"id":"2","title":"other scoped doc"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT)
            .ok()
    );
    assert!(env.upsert_preset("other_scoped_preset", parse(r#"{"collection":"other_scoped_coll"}"#)).ok());
    let mut other_parent = api_key_t(
        "OtherScopedPresetParent",
        "other scoped parent",
        ["documents:search"],
        ["other_scoped_coll"],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    assert!(env.getAuthManager().create_key(other_parent.clone()).ok());
    let mut other_payload = (r#"{"preset":"other_scoped_preset"}"#).to_string();
    let mut other_key = ts_auth::generate_scoped_search_key(&other_parent.value, &other_payload);

    // A per-search key resolves independently, and the embedded preset wins over a caller preset.
    assert!(env.upsert_preset("caller_preset", parse(r#"{"per_page":0}"#)).ok());
    body["searches"] = json!(
        json!([{"x-typesense-api-key": scoped_key, "preset": "caller_preset", "q": "scoped", "query_by": "title"}, {"x-typesense-api-key": other_key, "q": "scoped", "query_by": "title"}])
    );
    req = HttpReq::new();
    res = HttpRes::new();
    req.body = body.dump();
    assert!(handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_multi_search,
        &parent_key.value
    ));
    assert!(post_multi_search(&env, &mut req, &mut res));
    response = parse(&res.body);
    assert_eq!(2 as usize, response["results"].size());
    assert_eq!(1, response["results"][0]["found"]);
    assert_eq!(1 as usize, response["results"][0]["hits"].size());
    assert_eq!(1, response["results"][1]["found"]);
    assert_eq!("scoped_coll", response["results"][0]["request_params"]["collection_name"]);
    assert_eq!("other_scoped_coll", response["results"][1]["request_params"]["collection_name"]);
    assert_eq!("other scoped doc", response["results"][1]["hits"][0]["document"]["title"]);

    // Union follows the same signed-key authentication and collection pin.
    body["union"] = json!(true);
    body["searches"] = json!(json!([search.clone()]));
    req = HttpReq::new();
    res = HttpRes::new();
    req.body = body.dump();
    assert!(handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_multi_search,
        &scoped_key
    ));
    assert!(post_multi_search(&env, &mut req, &mut res));
    response = parse(&res.body);
    assert_eq!(1, response["found"]);
    assert_eq!("scoped doc", response["hits"][0]["document"]["title"]);

    // Updating a preset after authentication cannot change the authorized execution target.
    body.erase("union");
    req = HttpReq::new();
    res = HttpRes::new();
    req.body = body.dump();
    assert!(handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_multi_search,
        &scoped_key
    ));
    assert!(env.upsert_preset("scoped_preset", parse(r#"{"collection":"blocked_coll"}"#)).ok());
    assert!(post_multi_search(&env, &mut req, &mut res));
    response = parse(&res.body);
    assert_eq!(1, response["results"][0]["found"]);
    assert_eq!("scoped_coll", response["results"][0]["request_params"]["collection_name"]);

    req = HttpReq::new();
    req.body = body.dump();
    assert!(!handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_multi_search,
        &scoped_key
    ));
}

#[test]
fn ScopedKeyEmbeddedCollectionConflictFailsAuthentication() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "allowed_coll",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut parent_key = api_key_t(
        "ScopedKeyConflictCollection2",
        "scoped search parent",
        ["documents:search"],
        ["allowed_coll"],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    let mut key_op = env.getAuthManager().create_key(parent_key.clone());
    assert!(key_op.ok(), "{}", key_op.error());

    let mut custom_params = (r#"{"collection":"blocked_coll"}"#).to_string();
    let mut scoped_key_payload = (scoped_key_payload(&parent_key.value, &custom_params)).to_string();
    let mut scoped_key = (ts_auth::base64_encode(scoped_key_payload.as_bytes())).to_string();

    let mut req = HttpReq::new();
    req.set_param("collection", "allowed_coll");
    req.set_param("q", "blocked");
    req.set_param("query_by", "title");

    let mut rpath_search =
        route_path("GET", ["collections", ":collection", "documents", "search"], get_search, false, false);
    assert!(!handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_search,
        &scoped_key
    ));
}

#[test]
fn MultiSearchUsesAuthenticatedBodyCollectionInsteadOfTopLevelCollection() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut body_schema = parse(
        r#"{
        "name": "body_coll",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    let mut op = env.create_collection_json(body_schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut body_coll = op.get();

    let mut query_schema = parse(
        r#"{
        "name": "query_coll",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    op = env.create_collection_json(query_schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut query_coll = op.get();

    body_coll.add_with(r#"{"id":"1","title":"body match"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT);
    query_coll.add_with(r#"{"id":"1","title":"query match"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT);

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "query_coll");

    let mut body = json!({});
    let mut search = json!({"collection": "body_coll", "q": "body", "query_by": "title"});
    body["searches"] = json!(json!([]));
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    let mut rpath_multi_search = route_path("POST", ["multi_search"], post_multi_search, false, false);
    assert!(handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_multi_search,
        "auth_key"
    ));
    assert_eq!("body_coll", req.embedded_params_vec[0]["__typesense_authorized_collection"].s());

    assert!(post_multi_search(&env, &mut req, &mut res));

    let mut response = parse(&res.body);
    assert_eq!("body_coll", response["results"][0]["request_params"]["collection_name"].s());
    assert_eq!(1, response["results"][0]["found"].i());
    assert_eq!("body match", response["results"][0]["hits"][0]["document"]["title"].s());
}

#[test]
fn ScopedJoinFilterCannotBeBypassedWithOr() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut orders_schema = parse(
        r#"{
        "name": "orders",
        "fields": [
          {"name": "amt", "type": "int32"}
        ]
    }"#,
    );
    let mut op = env.create_collection_json(orders_schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut orders = op.get();
    assert!(orders.add_with(r#"{"id":"o1","amt":10}"#, CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    assert!(orders.add_with(r#"{"id":"o2","amt":20}"#, CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut iso_schema = parse(
        r#"{
        "name": "iso",
        "fields": [
          {"name": "tenant", "type": "string"},
          {"name": "status", "type": "string"},
          {"name": "order_id", "type": "string", "reference": "orders.id"}
        ]
    }"#,
    );
    op = env.create_collection_json(iso_schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut iso = op.get();
    assert!(
        iso.add_with(
            r#"{"id":"i1","tenant":"A","status":"closed","order_id":"o1"}"#,
            CREATE,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );
    assert!(
        iso.add_with(
            r#"{"id":"i2","tenant":"B","status":"open","order_id":"o2"}"#,
            CREATE,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );

    let mut parent_key = api_key_t(
        "ScopedJoinBypassParentKey",
        "scoped join parent",
        ["documents:search"],
        ["orders"],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    let mut key_op = env.getAuthManager().create_key(parent_key.clone());
    assert!(key_op.ok(), "{}", key_op.error());

    let mut custom_params = ("{\"filter_by\":\"$iso(tenant:=A)\"}").to_string();
    let mut scoped_key_payload = (scoped_key_payload(&parent_key.value, &custom_params)).to_string();
    let mut scoped_key = (ts_auth::base64_encode(scoped_key_payload.as_bytes())).to_string();
    let mut bypass_filters: Vec<String> = strs(&["$iso(status:=closed || tenant:=B)", "$iso(id:=zzz) || amt:>0"]);

    let mut rpath_search =
        route_path("GET", ["collections", ":collection", "documents", "search"], get_search, false, false);
    for bypass_filter in bypass_filters.iter() {
        let mut req = HttpReq::new();
        let mut res = HttpRes::new();
        req.params = ts_v31_tests::params(&[
            (&*("collection"), &*("orders")),
            (&*("q"), &*("*")),
            (&*("filter_by"), &*(bypass_filter)),
        ]);

        assert!(handle_authentication(
            &env,
            &mut req.params,
            &mut req.embedded_params_vec,
            &req.body,
            &rpath_search,
            &scoped_key
        ));
        assert!(get_search(&env, &mut req, &mut res));

        let mut response = parse(&res.body);
        assert_eq!(1, response["found"].i());
        assert_eq!(1 as usize, response["hits"].size());
        assert_eq!("o1", response["hits"][0]["document"]["id"].s());
    }

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    let mut body = json!({});
    body["searches"] = json!(json!([]));
    for bypass_filter in bypass_filters.iter() {
        body["searches"].push_back(json!({"collection": "orders", "q": "*", "filter_by": bypass_filter}));
    }
    req.body = body.dump();

    let mut rpath_multi_search = route_path("POST", ["multi_search"], post_multi_search, false, false);
    assert!(handle_authentication(
        &env,
        &mut req.params,
        &mut req.embedded_params_vec,
        &req.body,
        &rpath_multi_search,
        &scoped_key
    ));
    assert!(post_multi_search(&env, &mut req, &mut res));

    let mut response = parse(&res.body);
    assert_eq!(2 as usize, response["results"].size());
    for result in response["results"].iter() {
        assert_eq!(1, result["found"].i());
        assert_eq!(1 as usize, result["hits"].size());
        assert_eq!("o1", result["hits"][0]["document"]["id"].s());
    }
}

#[test]
fn SearchCacheShouldRespectScopedEmbeddedFilters() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut coll_name = (format!("{}{}", "scoped_cache_", randstring(8))).to_string();
    let mut query = (format!("{}{}", "cache-", randstring(6))).to_string();

    let mut schema = json!({"name": coll_name, "fields": json!([{"name": "title", "type": "string"}, {"name": "user_id", "type": "int32", "facet": true}])});
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    assert!(
        coll.add_with(
            format!("{}{}{}", "{\"id\":\"1\",\"title\":\"", query, "\",\"user_id\":1}"),
            CREATE,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );
    assert!(
        coll.add_with(
            format!("{}{}{}", "{\"id\":\"2\",\"title\":\"", query, "\",\"user_id\":2}"),
            CREATE,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );

    let mut parent_key = api_key_t(
        format!("{}{}", "ScopedCacheLeak", randstring(8)),
        "scoped cache parent",
        ["documents:search"],
        [coll_name.clone()],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    let mut key_op = env.getAuthManager().create_key(parent_key.clone());
    assert!(key_op.ok(), "{}", key_op.error());

    let build_scoped_key = |filter_by: &str| {
        let mut custom_params = (format!("{}{}{}", "{\"filter_by\":\"", filter_by, "\"}")).to_string();
        let mut scoped_key_payload = (scoped_key_payload(&parent_key.value, &custom_params)).to_string();
        return ts_auth::base64_encode(scoped_key_payload.as_bytes());
    };

    let mut scoped_key_user_1 = (build_scoped_key("user_id:1")).to_string();
    let mut scoped_key_user_2 = (build_scoped_key("user_id:2")).to_string();

    let mut rpath_search =
        route_path("GET", ["collections", ":collection", "documents", "search"], get_search, false, false);

    let mut req1 = HttpReq::new();
    let mut res1 = HttpRes::new();
    req1.route = Some(rpath_search.route());
    req1.set_param("collection", &coll_name);
    req1.set_param("q", &query);
    req1.set_param("query_by", "title");
    req1.set_param("use_cache", "1");

    assert!(handle_authentication(
        &env,
        &mut req1.params,
        &mut req1.embedded_params_vec,
        &req1.body,
        &rpath_search,
        &scoped_key_user_1
    ));
    assert_eq!("user_id:1", req1.embedded_params_vec[0]["filter_by"].s());
    assert!(get_search(&env, &mut req1, &mut res1));

    let mut response1 = parse(&res1.body);
    assert_eq!(1, response1["found"].i());
    assert_eq!(1, response1["hits"][0]["document"]["user_id"].i());

    let mut req2 = HttpReq::new();
    let mut res2 = HttpRes::new();
    req2.route = Some(rpath_search.route());
    req2.set_param("collection", &coll_name);
    req2.set_param("q", &query);
    req2.set_param("query_by", "title");
    req2.set_param("use_cache", "1");

    assert!(handle_authentication(
        &env,
        &mut req2.params,
        &mut req2.embedded_params_vec,
        &req2.body,
        &rpath_search,
        &scoped_key_user_2
    ));
    assert_eq!("user_id:2", req2.embedded_params_vec[0]["filter_by"].s());
    assert!(get_search(&env, &mut req2, &mut res2));

    let mut response2 = parse(&res2.body);
    assert_eq!(1, response2["found"].i());
    assert_eq!(2, response2["hits"][0]["document"]["user_id"].i());
}

#[test]
fn ScopedPresetCacheIsolatesAuthorizedCollections() {
    let env = Env::new();
    setup_collection(&env);
    let suffix = randstring(8);
    let collection_a = format!("preset_cache_a_{suffix}");
    let collection_b = format!("preset_cache_b_{suffix}");
    let preset_name = format!("preset_cache_{suffix}");
    for name in [&collection_a, &collection_b] {
        let op = env.create_collection_json(json!({"name": name, "fields": [{"name": "title", "type": "string"}]}));
        assert!(op.ok(), "{}", op.error());
        assert!(op.get().add(json!({"id": "1", "title": name}).dump()).ok());
    }
    let parent_a = api_key_t(
        format!("PresetCacheParentA{suffix}"),
        "cache parent A",
        ["documents:search"],
        [collection_a.as_str()],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    let parent_b = api_key_t(
        format!("PresetCacheParentB{suffix}"),
        "cache parent B",
        ["documents:search"],
        [collection_b.as_str()],
        ts_auth::FAR_FUTURE_TIMESTAMP,
    );
    assert!(env.getAuthManager().create_key(parent_a.clone()).ok());
    assert!(env.getAuthManager().create_key(parent_b.clone()).ok());
    let payload = json!({"preset": preset_name}).dump();
    let key_a = ts_auth::generate_scoped_search_key(&parent_a.value, &payload);
    let key_b = ts_auth::generate_scoped_search_key(&parent_b.value, &payload);
    let route = route_path("POST", ["multi_search"], (), false, false);

    for is_union in [false, true] {
        let body = json!({"union": is_union, "searches": [{"q": "*", "query_by": "title"}]}).dump();
        // Through the server's pipeline: authentication, the response cache, the handler.
        let execute = |key: &str, cached: bool| -> Value {
            let uri = format!(
                "/multi_search?{}",
                query_string(&[("use_cache", if cached { "1" } else { "0" }), ("cache_ttl", "3600")])
            );
            let (status, res) = pipeline(&env, "POST", &uri, &body, key);
            assert_eq!(200, status, "{res}");
            let response = parse(&res);
            if is_union { response } else { response["results"][0].clone() }
        };
        assert!(env.upsert_preset(&preset_name, json!({"collection": collection_a})).ok());
        let warm_a = execute(&key_a, true);
        assert_eq!(collection_a, warm_a["hits"][0]["document"]["title"]);

        assert!(env.upsert_preset(&preset_name, json!({"collection": collection_b})).ok());
        let mut params = BTreeMap::new();
        params.insert("use_cache".to_string(), "1".to_string());
        let mut embedded: Vec<Value> = vec![];
        assert!(handle_authentication(&env, &mut params, &mut embedded, &body, &route, &key_b));
        assert_eq!(collection_b, embedded[0][ts_auth::AUTH_RESOLVED_COLLECTION_PARAM]);
        let cached_b = execute(&key_b, true);
        assert_eq!(collection_b, cached_b["hits"][0]["document"]["title"]);
        let cold_b = execute(&key_b, false);
        assert_eq!(cold_b["hits"][0]["document"], cached_b["hits"][0]["document"]);
        if !is_union {
            assert_eq!(collection_b, cached_b["request_params"]["collection_name"]);
        }

        // A corpus change makes a cache hit observable, independently of identical responses.
        let collection_b_view = env.get_collection(&collection_b).unwrap();
        assert!(collection_b_view.add_with(json!({"id": "1", "title": "changed"}).dump(), "upsert", "", "").ok());
        let repeated_b = execute(&key_b, true);
        assert_eq!(collection_b, repeated_b["hits"][0]["document"]["title"]);
        assert_eq!("changed", execute(&key_b, false)["hits"][0]["document"]["title"]);
        assert!(collection_b_view.add_with(json!({"id": "1", "title": collection_b}).dump(), "upsert", "", "").ok());

        let mut denied_params = BTreeMap::new();
        let mut denied_embedded: Vec<Value> = vec![];
        assert!(!handle_authentication(&env, &mut denied_params, &mut denied_embedded, &body, &route, &key_a));
    }
}

#[test]
fn SearchCacheShouldIncludeParamNamesAndAuthorizedCollections() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut coll_name = (format!("{}{}", "cache_collision_", randstring(8))).to_string();

    let mut schema = json!({"name": coll_name, "fields": json!([{"name": "c", "type": "string"}, {"name": "bc", "type": "string"}])});
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    assert!(coll.add_with(r#"{"id":"1","c":"ab","bc":"x"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    assert!(coll.add_with(r#"{"id":"2","c":"x","bc":"a"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut rpath_search =
        route_path("GET", ["collections", ":collection", "documents", "search"], get_search, false, false);

    let make_req = |q: &str, query_by: &str| {
        let mut req = HttpReq::new();
        req.route = Some(rpath_search.route());
        req.set_param("collection", &coll_name);
        req.set_param("q", &q);
        req.set_param("query_by", &query_by);
        req.set_param("use_cache", "1");
        req.embedded_params_vec.push_back(json!({}));
        return req;
    };

    let mut req1 = make_req("a", "bc");
    let mut req2 = make_req("ab", "c");

    assert_ne!(hash_request(&req1), hash_request(&req2));

    let mut res1 = HttpRes::new();
    let mut res2 = HttpRes::new();

    assert!(get_search(&env, &mut req1, &mut res1));
    let mut response1 = parse(&res1.body);
    assert_eq!(1, response1["found"].i());
    assert_eq!("2", response1["hits"][0]["document"]["id"].s());

    assert!(get_search(&env, &mut req2, &mut res2));
    let mut response2 = parse(&res2.body);
    assert_eq!(1, response2["found"].i());
    assert_eq!("1", response2["hits"][0]["document"]["id"].s());

    let mut hash_req_base = make_req("a", "bc");
    hash_req_base
        .embedded_params_vec
        .push_back(json!({"filter_by": "user_id:1", "expires_at": 111, "__typesense_authorized_collection": "alpha"}));

    let mut hash_req_variant = make_req("a", "bc");
    hash_req_variant.embedded_params_vec.push_back(
        json!({"filter_by": "user_id:1", "expires_at": 999999, "__typesense_authorized_collection": "alpha"}),
    );

    // Expiry does not affect response identity, but a later search's target does.
    assert_eq!(hash_request(&hash_req_base), hash_request(&hash_req_variant));
    hash_req_variant.embedded_params_vec[1][ts_auth::AUTH_RESOLVED_COLLECTION_PARAM] = json!("beta");
    assert_ne!(hash_request(&hash_req_base), hash_request(&hash_req_variant));
    hash_req_base.embedded_params_vec[0][ts_auth::AUTH_RESOLVED_COLLECTION_PARAM] = json!("beta");
    hash_req_variant.embedded_params_vec[0][ts_auth::AUTH_RESOLVED_COLLECTION_PARAM] = json!("alpha");
    assert_ne!(hash_request(&hash_req_base), hash_request(&hash_req_variant));
}

#[test]
fn ConversationSearchShouldBypassHttpResponseCache() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut params = ts_v31_tests::params(&[
        (&*("use_cache"), &*("1")),
        (&*("conversation"), &*("true")),
        (&*("q"), &*("cache conversation")),
    ]);

    let mut cacheable_params = ts_v31_tests::params(&[(&*("use_cache"), &*("1")), (&*("q"), &*("cache conversation"))]);

    assert!(use_response_cache(&cacheable_params));
    assert!(!use_response_cache(&params));
}

#[test]
fn ConversationMultiSearchShouldBypassHttpResponseCache() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut params = ts_v31_tests::params(&[
        (&*("use_cache"), &*("true")),
        (&*("conversation"), &*("true")),
        (&*("q"), &*("cache conversation")),
    ]);

    let mut cacheable_params =
        ts_v31_tests::params(&[(&*("use_cache"), &*("true")), (&*("q"), &*("cache conversation"))]);

    assert!(use_response_cache(&cacheable_params));
    assert!(!use_response_cache(&params));
}

#[test]
fn MultiSearchConversationWithEarlierErrorShouldNotReuseFirstSearchCollection() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "stale_res_index_docs",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    assert!(coll.add_with(r#"{"id":"1","title":"duck story"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut model_id = (format!("{}{}", "stale-res-index-model-", randstring(8))).to_string();
    let mut model = json!({"id": model_id, "model_name": "azure/test-model", "api_key": "dummy", "url": "http://127.0.0.1:1", "history_collection": "conversation_store", "max_bytes": 1});
    insert_conversation_model(&env, &model_id, model.clone());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("conversation", "true");
    req.set_param("conversation_model_id", &model_id);
    req.set_param("q", "duck");
    req.embedded_params_vec.push_back(json!({}));
    req.embedded_params_vec.push_back(json!({}));

    let mut body = json!({});
    body["searches"] = json!(json!([]));
    body["searches"].push_back(json!({"collection": false, "query_by": "missing_field"}));
    body["searches"].push_back(json!({"collection": "stale_res_index_docs", "query_by": "title"}));
    req.body = body.dump();

    let mut handled = true;
    handled = post_multi_search(&env, &mut req, &mut res);
    assert!(!handled);
    assert_eq!(400, res.status_code);

    if res.status_code != 400 {
        return;
    }

    let mut expected_min_bytes = azure_minimum_required_bytes();
    let mut response = parse(&res.body);
    assert_eq!(
        format!(
            "{}{}{}",
            "`max_bytes` of the conversation model is less than the minimum required bytes(",
            (expected_min_bytes).to_string(),
            ")."
        ),
        response["message"].s()
    );
}

#[test]
fn GetSearchConversationUnderlyingSearchErrorShouldNotThrow() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "conversation_error_docs",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut model_id = (format!("{}{}", "conversation-error-model-", randstring(8))).to_string();
    let mut model = json!({"id": model_id, "model_name": "azure/test-model", "api_key": "dummy", "url": "http://127.0.0.1:1", "history_collection": "conversation_store", "max_bytes": azure_minimum_required_bytes() + 16});
    insert_conversation_model(&env, &model_id, model.clone());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "conversation_error_docs");
    req.set_param("q", "duck");
    req.set_param("query_by", "missing_field");
    req.set_param("conversation", "true");
    req.set_param("conversation_model_id", &model_id);
    req.embedded_params_vec.push_back(json!({}));

    let mut handled = true;
    handled = get_search(&env, &mut req, &mut res);
    assert!(!handled);
    assert_ne!(0, res.status_code);

    let mut response = parse(&res.body);
    assert_eq!("Could not find a field named `missing_field` in the schema.", response["message"].s());
}

#[test]
fn MultiSearchConversationAllSearchesFailedSkipsModelCall() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "conversation_all_fail_docs",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut model_id = (format!("{}{}", "conversation-all-fail-model-", randstring(8))).to_string();
    let mut model = json!({"id": model_id, "model_name": "azure/test-model", "api_key": "dummy", "url": "http://127.0.0.1:1", "history_collection": "conversation_store", "max_bytes": 100000});
    insert_conversation_model(&env, &model_id, model.clone());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("conversation", "true");
    req.set_param("conversation_model_id", &model_id);
    req.set_param("q", "duck");
    req.embedded_params_vec.push_back(json!({}));

    let mut body = json!({});
    body["searches"] = json!(json!([]));
    body["searches"].push_back(json!({"collection": "conversation_all_fail_docs", "query_by": "missing_field"}));
    req.body = body.dump();

    let mut handled = post_multi_search(&env, &mut req, &mut res);
    assert!(handled);
    assert_eq!(200, res.status_code);

    let mut response = parse(&res.body);
    // The error result should be present
    assert!(response.contains("results"));
    assert_eq!(1 as usize, response["results"].size());
    assert!(response["results"][0].contains("code"));
    // The conversation block should NOT be present since model call was skipped
    assert!(!response.contains("conversation"));
}

#[test]
fn GetSearchConversationStreamWithoutConversationShouldNotFrameAsSSE() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "conversation_stream_no_convo_docs",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut coll = op.get();
    assert!(coll.add_with(r#"{"id":"1","title":"duck story"}"#, CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "conversation_stream_no_convo_docs");
    req.set_param("q", "duck");
    req.set_param("query_by", "title");
    req.set_param("conversation_stream", "true");
    // conversation is NOT set to true
    req.embedded_params_vec.push_back(json!({}));

    let mut handled = get_search(&env, &mut req, &mut res);
    assert!(handled);
    assert_eq!(200, res.status_code);

    // Response body should be plain JSON, not SSE-framed
    assert_eq!(None, res.body.find("data: "));

    // Should parse as valid JSON
    let mut response = json!({});
    response = parse(&res.body);
    assert!(response.contains("hits"));
}

#[test]
fn MultiSearchConversationZeroHitTrimmingShouldNotHang() {
    let env = Env::new();
    setup_collection(&env);
    let op = env.create_collection_json(parse(
        r#"{"name": "conversation_zero_hits_docs", "fields": [{"name": "title", "type": "string"}]}"#,
    ));
    assert!(op.ok());
    assert!(op.get().add(r#"{"id":"1","title":"duck story"}"#).ok());

    let model_id = format!("conversation-zero-hits-model-{}", randstring(8));
    let model = json!({
        "id": model_id,
        "model_name": "azure/test-model",
        "api_key": "dummy",
        "url": "http://127.0.0.1:1",
        "history_collection": "conversation_store",
        "max_bytes": azure_minimum_required_bytes() + 1
    });
    insert_conversation_model(&env, &model_id, model);

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("conversation", "true");
    req.set_param("conversation_model_id", &model_id);
    req.set_param("q", "x");
    req.embedded_params_vec.push(json!({}));
    req.body = json!({"searches": [{"collection": "conversation_zero_hits_docs", "query_by": "title"}]}).dump();

    // v31 runs it under a one-second alarm: it must come back with an error, not hang.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            let handled = post_multi_search(&env, &mut req, &mut res);
            let _ = tx.send((handled, res.status_code));
        });
        let (handled, status) =
            rx.recv_timeout(std::time::Duration::from_secs(1)).expect("the multi search returned within a second");
        assert!(!handled && status != 0);
    });
}

#[test]
fn SearchEmbeddedPresetKey() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut preset_value = parse(
        r#"
        {"per_page": 100}
    "#,
    );

    let mut success_op = env.upsert_preset("apple", preset_value);
    assert!(success_op.ok(), "{}", success_op.error());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    let mut embedded_params = json!({});
    embedded_params["preset"] = json!("apple");
    req.embedded_params_vec.push_back(embedded_params.clone());
    req.set_param("collection", "foo");

    get_search(&env, &mut req, &mut res);
    assert_eq!("100", req.param("per_page"));

    // with multi search

    req.params.clear();
    let mut body = json!({});
    body["searches"] = json!(json!([]));
    let mut search = json!({});
    search["collection"] = json!("users");
    search["filter_by"] = json!("age: > 100");
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    post_multi_search(&env, &mut req, &mut res);
    assert_eq!("100", req.param("per_page"));
}

#[test]
fn ExtractCollectionsFromRequestBody() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut body = (r#"
      {
        "name": "coll1",
        "fields": [
          {"name": "title", "type": "string" },
          {"name": "points", "type": "int32" }
        ],
        "default_sorting_field": "points"
      }
    "#)
    .to_string();

    let mut rpath = route_path("POST", ["collections"], post_create_collection, false, false);
    let mut collections = Vec::<ts_auth::CollectionKey>::new();
    let mut embedded_params_vec: Vec<Value> = vec![];

    get_collections_for_auth(&env, &req_params, &body, &rpath, "foo", &mut collections, &mut embedded_params_vec);
    assert_eq!(1 as usize, collections.size());
    assert_eq!("coll1", collections[0].collection);
    assert_eq!("foo", collections[0].api_key);

    // badly constructed collection schema body
    collections.clear();
    embedded_params_vec.clear();
    body = r#"
      {
        "name": "coll1
        "fields": [
          {"name": "title", "type": "string" },
          {"name": "points", "type": "int32" }
        ],
        "default_sorting_field": "points"
      }
    "#
    .to_string();

    get_collections_for_auth(&env, &req_params, &body, &rpath, "foo", &mut collections, &mut embedded_params_vec);
    assert_eq!(1 as usize, collections.size());
    assert_eq!("", collections[0].collection);
    assert_eq!("foo", collections[0].api_key);
    assert_eq!(1 as usize, embedded_params_vec.size());

    collections.clear();
    embedded_params_vec.clear();

    // missing collection name
    body = r#"
      {
        "fields": [
          {"name": "title", "type": "string" },
          {"name": "points", "type": "int32" }
        ],
        "default_sorting_field": "points"
      }
    "#
    .to_string();

    get_collections_for_auth(&env, &req_params, &body, &rpath, "foo", &mut collections, &mut embedded_params_vec);
    assert_eq!(1 as usize, collections.size());
    assert_eq!("", collections[0].collection);
    assert_eq!("foo", collections[0].api_key);

    // check for multi_search
    collections.clear();
    embedded_params_vec.clear();
    rpath = route_path("POST", ["collections"], post_multi_search, false, false);
    body = r#"
        {"searches":[
              {
                "query_by": "concat",
                "collection": "products",
                "q": "battery",
                "x-typesense-api-key": "bar"
              }
          ]
        }
    "#
    .to_string();

    get_collections_for_auth(&env, &req_params, &body, &rpath, "foo", &mut collections, &mut embedded_params_vec);
    assert_eq!(1 as usize, collections.size());
    assert_eq!("products", collections[0].collection);
    assert_eq!("bar", collections[0].api_key);

    // when api key type is bad
    collections.clear();
    embedded_params_vec.clear();
    rpath = route_path("POST", ["collections"], post_multi_search, false, false);
    body = r#"
        {"searches":[
              {
                "query_by": "concat",
                "collection": "products",
                "q": "battery",
                "x-typesense-api-key": 123
              }
          ]
        }
    "#
    .to_string();

    get_collections_for_auth(&env, &req_params, &body, &rpath, "foo", &mut collections, &mut embedded_params_vec);
    assert_eq!("foo", collections[0].api_key);

    // when collection name is bad
    collections.clear();
    embedded_params_vec.clear();
    rpath = route_path("POST", ["collections"], post_multi_search, false, false);
    body = r#"
            {"searches":[
                  {
                    "query_by": "concat",
                    "collection": 123,
                    "q": "battery"
                  }
              ]
            }
        "#
    .to_string();

    get_collections_for_auth(&env, &req_params, &body, &rpath, "foo", &mut collections, &mut embedded_params_vec);
    assert_eq!("", collections[0].collection);

    // get collection for multi-search
    collections.clear();
    embedded_params_vec.clear();
    body = r#"
        {"searches":
              {
                "query_by": "concat",
                "collection": "products",
                "q": "battery"
              }
          ]
        }
    "#
    .to_string();

    get_collections_for_auth(&env, &req_params, &body, &rpath, "foo", &mut collections, &mut embedded_params_vec);
    assert_eq!(1 as usize, collections.size());
    assert_eq!("", collections[0].collection);
    assert_eq!("foo", collections[0].api_key);

    collections.clear();
    embedded_params_vec.clear();
    body = r#"
        {"searches":[
              {
                "query_by": "concat",
                "q": "battery",
                "x-typesense-api-key": "bar"
              }
          ]
        }
    "#
    .to_string();

    get_collections_for_auth(&env, &req_params, &body, &rpath, "foo", &mut collections, &mut embedded_params_vec);
    assert_eq!(1 as usize, collections.size());
    assert_eq!("", collections[0].collection);
    assert_eq!("bar", collections[0].api_key);
}

#[test]
fn ExtractCollectionsFromRequestBodyExtended() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut rpath_multi_search = route_path("POST", ["multi_search"], post_multi_search, false, false);
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();

    let mut collections = Vec::<ts_auth::CollectionKey>::new();
    let mut embedded_params_vec: Vec<Value> = vec![];

    get_collections_for_auth(
        &env,
        &req_params,
        &"{]",
        &rpath_multi_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(1 as usize, collections.size());
    assert_eq!("", collections[0].collection);
    assert_eq!(1 as usize, embedded_params_vec.size());

    let mut sample_search_body = json!({});
    sample_search_body["searches"] = json!(json!([]));
    let mut search_query = json!({});
    search_query["q"] = json!("aaa");
    search_query["collection"] = json!("company1");

    sample_search_body["searches"].push_back(search_query.clone());

    search_query["collection"] = json!("company2");
    sample_search_body["searches"].push_back(search_query.clone());

    collections.clear();
    embedded_params_vec.clear();
    get_collections_for_auth(
        &env,
        &req_params,
        &sample_search_body.dump(),
        &rpath_multi_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(2 as usize, collections.size());
    assert_eq!("company1", collections[0].collection);
    assert_eq!("company2", collections[1].collection);

    collections.clear();
    req_params.insert(("collection").to_string(), ("foo").into());

    get_collections_for_auth(
        &env,
        &req_params,
        &sample_search_body.dump(),
        &rpath_multi_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(2 as usize, collections.size());
    assert_eq!("company1", collections[0].collection);
    assert_eq!("company2", collections[1].collection);

    collections.clear();
    embedded_params_vec.clear();

    // when one of the search arrays don't have an explicit collection, use the collection name from req param
    sample_search_body["searches"][1].erase("collection");

    get_collections_for_auth(
        &env,
        &req_params,
        &sample_search_body.dump(),
        &rpath_multi_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(2 as usize, collections.size());
    assert_eq!("company1", collections[0].collection);
    assert_eq!("foo", collections[1].collection);

    collections.clear();
    embedded_params_vec.clear();
    req_params.clear();

    let mut rpath_search =
        route_path("GET", ["collections", ":collection", "documents", "search"], get_search, false, false);
    get_collections_for_auth(
        &env,
        &req_params,
        &sample_search_body.dump(),
        &rpath_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(1 as usize, collections.size());
    assert_eq!("", collections[0].collection);
    assert_eq!(1 as usize, embedded_params_vec.size());

    collections.clear();
    embedded_params_vec.clear();
    req_params.clear();
    req_params.insert(("collection").to_string(), ("foo").into());

    get_collections_for_auth(
        &env,
        &req_params,
        &sample_search_body.dump(),
        &rpath_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(1 as usize, collections.size());
    assert_eq!("foo", collections[0].collection);
    assert_eq!(1 as usize, embedded_params_vec.size());
}

#[test]
fn MultiSearchAuthenticationReturnsBodyApiKeyPrefixes() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut auth_manager = env.getAuthManager();
    let mut body_key1 = api_key_t("BodyKey1", "body key 1", ["documents:search"], ["*"], ts_auth::FAR_FUTURE_TIMESTAMP);
    let mut body_key2 = api_key_t("ZodyKey2", "body key 2", ["documents:search"], ["*"], ts_auth::FAR_FUTURE_TIMESTAMP);
    auth_manager.create_key(body_key1.clone());
    auth_manager.create_key(body_key2.clone());

    let mut rpath_multi_search = route_path("POST", ["multi_search"], post_multi_search, false, false);
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params_vec: Vec<Value> = vec![];
    let mut api_key_prefix = String::new();

    let mut body = (r#"
        {"searches":[
              {
                "collection": "products",
                "q": "battery",
                "query_by": "name",
                "x-typesense-api-key": "BodyKey1"
              },
              {
                "collection": "products",
                "q": "charger",
                "query_by": "name",
                "x-typesense-api-key": "ZodyKey2"
              }
          ]
        }
    "#)
    .to_string();

    assert!(handle_authentication_with_prefix(
        &env,
        &mut req_params,
        &mut embedded_params_vec,
        &body,
        &rpath_multi_search,
        "",
        &mut api_key_prefix
    ));
    assert_eq!("Body,Zody", api_key_prefix);
}

#[test]
fn MultiSearchAuthenticationReturnsBodyApiKeyPrefixOnFailure() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut rpath_multi_search = route_path("POST", ["multi_search"], post_multi_search, false, false);
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut embedded_params_vec: Vec<Value> = vec![];
    let mut api_key_prefix = String::new();

    let mut body = (r#"
        {"searches":[
              {
                "collection": "products",
                "q": "battery",
                "query_by": "name",
                "x-typesense-api-key": "NopeKey1"
              }
          ]
        }
    "#)
    .to_string();

    assert!(!handle_authentication_with_prefix(
        &env,
        &mut req_params,
        &mut embedded_params_vec,
        &body,
        &rpath_multi_search,
        "",
        &mut api_key_prefix
    ));
    assert_eq!("Nope", api_key_prefix);
}

#[test]
fn MultiSearchWithPresetShouldUsePresetForAuth() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut preset_value = parse(
        r#"
        {"searches":[
            {"collection":"foo","q":"apple", "query_by": "title"},
            {"collection":"bar","q":"apple", "query_by": "title"}
        ]}
    "#,
    );

    let mut success_op = env.upsert_preset("apple", preset_value);

    let mut rpath_multi_search = route_path("POST", ["multi_search"], post_multi_search, false, false);
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();

    let mut collections = Vec::<ts_auth::CollectionKey>::new();
    let mut embedded_params_vec: Vec<Value> = vec![];

    let mut search_body = (r#"
        {"searches":[
            {"collection":"foo1","q":"apple", "query_by": "title"},
            {"collection":"bar1","q":"apple", "query_by": "title"}
        ]}
    "#)
    .to_string();

    // without preset parameter, use collections from request body

    get_collections_for_auth(
        &env,
        &req_params,
        &search_body,
        &rpath_multi_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(2 as usize, collections.size());
    assert_eq!("foo1", collections[0].collection);
    assert_eq!("bar1", collections[1].collection);
    assert_eq!(2 as usize, embedded_params_vec.size());

    // with preset parameter, use collections from preset configuration
    collections.clear();
    embedded_params_vec.clear();

    req_params.insert(("preset").to_string(), ("apple").into());
    get_collections_for_auth(
        &env,
        &req_params,
        &search_body,
        &rpath_multi_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(2 as usize, collections.size());
    assert_eq!("foo", collections[0].collection);
    assert_eq!("bar", collections[1].collection);
    assert_eq!(2 as usize, embedded_params_vec.size());

    // try using multi_search preset within individual search param

    preset_value = parse(
        r#"
        {"collection":"preset_coll"}
    "#,
    );

    env.upsert_preset("single_preset", preset_value);

    req_params.clear();
    collections.clear();
    embedded_params_vec.clear();

    search_body = r#"
        {"searches":[
            {"collection":"foo1","q":"apple", "query_by": "title", "preset": "single_preset"},
            {"collection":"bar1","q":"apple", "query_by": "title", "preset": "single_preset"}
        ]}
    "#
    .to_string();

    get_collections_for_auth(
        &env,
        &req_params,
        &search_body,
        &rpath_multi_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(2 as usize, collections.size());
    assert_eq!("foo1", collections[0].collection);
    assert_eq!("bar1", collections[1].collection);
    assert_eq!(2 as usize, embedded_params_vec.size());

    // without collection in search array
    req_params.clear();
    collections.clear();
    embedded_params_vec.clear();

    search_body = r#"
        {"searches":[
            {"q":"apple", "query_by": "title", "preset": "single_preset"},
            {"q":"apple", "query_by": "title", "preset": "single_preset"}
        ]}
    "#
    .to_string();

    get_collections_for_auth(
        &env,
        &req_params,
        &search_body,
        &rpath_multi_search,
        "",
        &mut collections,
        &mut embedded_params_vec,
    );

    assert_eq!(2 as usize, collections.size());
    assert_eq!("preset_coll", collections[0].collection);
    assert_eq!("preset_coll", collections[1].collection);
    assert_eq!(2 as usize, embedded_params_vec.size());
}

#[test]
fn PresetMultiSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "name", "type": "string" },
          {"name": "points", "type": "int32" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut preset_value = parse(
        r#"
        {"collection":"preset_coll", "per_page": "12"}
    "#,
    );

    env.upsert_preset("single_preset", preset_value);

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "coll1");

    let mut search_body = (r#"
        {"searches":[
            {"collection":"coll1","q":"apple", "query_by": "name", "preset": "single_preset"}
        ]}
    "#)
    .to_string();

    req.body = search_body;
    let mut embedded_params = json!({});
    req.embedded_params_vec.push_back(embedded_params.clone());

    post_multi_search(&env, &mut req, &mut res);

    let mut res_json = parse(&res.body);
    assert_eq!(1 as usize, res_json["results"].size());
    assert_eq!(0, res_json["results"][0]["found"].i());

    // with multiple "searches" preset configuration
    preset_value = parse(
        r#"
        {"searches":[
            {"collection":"coll1", "q": "*", "per_page": "8"},
            {"collection":"coll1", "q": "*", "per_page": "11"}
        ]}
    "#,
    );

    env.upsert_preset("multi_preset", preset_value);
    embedded_params.clear();
    req.params.clear();
    req.set_param("preset", "multi_preset");
    req.embedded_params_vec.clear();
    req.embedded_params_vec.push_back(embedded_params.clone());
    req.embedded_params_vec.push_back(embedded_params.clone());

    //  "preset": "multi_preset"
    search_body = r#"
        {"searches":[
            {"collection":"coll1","q":"apple", "query_by": "title"}
        ]}
    "#
    .to_string();

    req.body = search_body;

    post_multi_search(&env, &mut req, &mut res);
    res_json = parse(&res.body);
    assert_eq!(2 as usize, res_json["results"].size());
    assert_eq!(0, res_json["results"][0]["found"].i());
    assert_eq!(0, res_json["results"][1]["found"].i());

    env.drop_collection("coll1");
}

#[test]
fn SearchPagination() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "name", "type": "string" },
          {"name": "points", "type": "int32" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    for i in 0..20 {
        let mut doc = json!({});
        doc["name"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);
        coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    }

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    let mut body = json!({});

    // without any pagination params, default is top 10 records by sort order

    body["searches"] = json!(json!([]));
    let mut search = json!({});
    search["collection"] = json!("coll1");
    search["q"] = json!("title");
    search["query_by"] = json!("name");
    search["sort_by"] = json!("points:desc");
    body["searches"].push_back(search.clone());

    req.body = body.dump();
    let mut embedded_params = json!({});
    req.embedded_params_vec.push_back(embedded_params.clone());

    post_multi_search(&env, &mut req, &mut res);
    let mut results = parse(&res.body)["results"][0].clone();
    assert_eq!(10 as usize, results["hits"].size());
    assert_eq!(19, results["hits"][0]["document"]["points"].i());
    assert_eq!(1, results["page"].i());

    // when offset is used we should expect the same but "offset" should be returned in response
    search.clear();
    req.params.clear();
    body["searches"] = json!(json!([]));
    search["collection"] = json!("coll1");
    search["q"] = json!("title");
    search["offset"] = json!("1");
    search["query_by"] = json!("name");
    search["sort_by"] = json!("points:desc");
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    post_multi_search(&env, &mut req, &mut res);
    results = parse(&res.body)["results"][0].clone();
    assert_eq!(10 as usize, results["hits"].size());
    assert_eq!(18, results["hits"][0]["document"]["points"].i());
    assert_eq!(1, results["offset"].i());

    // use limit to restrict page size
    search.clear();
    req.params.clear();
    body["searches"] = json!(json!([]));
    search["collection"] = json!("coll1");
    search["q"] = json!("title");
    search["offset"] = json!("1");
    search["limit"] = json!("5");
    search["query_by"] = json!("name");
    search["sort_by"] = json!("points:desc");
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    post_multi_search(&env, &mut req, &mut res);
    results = parse(&res.body)["results"][0].clone();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(18, results["hits"][0]["document"]["points"].i());
    assert_eq!(1, results["offset"].i());

    // when page is -1
    search.clear();
    req.params.clear();
    body["searches"] = json!(json!([]));
    search["collection"] = json!("coll1");
    search["q"] = json!("title");
    search["page"] = json!("-1");
    search["limit"] = json!("5");
    search["query_by"] = json!("name");
    search["sort_by"] = json!("points:desc");
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    post_multi_search(&env, &mut req, &mut res);
    results = parse(&res.body)["results"][0].clone();
    assert_eq!(400, results["code"].i());
    assert_eq!("Parameter `page` must be an unsigned integer.", results["error"].s());

    // when offset is -1
    search.clear();
    req.params.clear();
    body["searches"] = json!(json!([]));
    search["collection"] = json!("coll1");
    search["q"] = json!("title");
    search["offset"] = json!("-1");
    search["query_by"] = json!("name");
    search["sort_by"] = json!("points:desc");
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    post_multi_search(&env, &mut req, &mut res);
    results = parse(&res.body)["results"][0].clone();
    assert_eq!(400, results["code"].i());
    assert_eq!("Parameter `offset` must be an unsigned integer.", results["error"].s());

    // when page is 0 and offset is NOT sent, we will treat as page=1
    search.clear();
    req.params.clear();
    body["searches"] = json!(json!([]));
    search["collection"] = json!("coll1");
    search["q"] = json!("title");
    search["page"] = json!("0");
    search["query_by"] = json!("name");
    search["sort_by"] = json!("points:desc");
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    post_multi_search(&env, &mut req, &mut res);
    results = parse(&res.body)["results"][0].clone();
    assert_eq!(10 as usize, results["hits"].size());
    assert_eq!(1, results["page"].i());
    assert_eq!(0, results.count("offset"));

    // when both page and offset are sent, use page
    search.clear();
    req.params.clear();
    body["searches"] = json!(json!([]));
    search["collection"] = json!("coll1");
    search["q"] = json!("title");
    search["page"] = json!("2");
    search["offset"] = json!("30");
    search["query_by"] = json!("name");
    search["sort_by"] = json!("points:desc");
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    post_multi_search(&env, &mut req, &mut res);
    results = parse(&res.body)["results"][0].clone();
    assert_eq!(10 as usize, results["hits"].size());
    assert_eq!(2, results["page"].i());
    assert_eq!(0, results.count("offset"));
}

#[test]
fn MultiSearchFacetReturnParentOnJoinedFacet() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut attribute_types_schema = parse(
        r#"{
        "name": "AttributeTypes",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "label", "type": "string"},
            {"name": "sort", "type": "int32"}
        ],
        "default_sorting_field": "sort"
    }"#,
    );

    let mut attribute_values_schema = parse(
        r#"{
        "name": "AttributeValues",
        "fields": [
            {"name": "value", "type": "string", "facet": true},
            {"name": "type_id", "type": "string", "reference": "AttributeTypes.id"},
            {"name": "sort", "type": "int32"}
        ],
        "default_sorting_field": "sort"
    }"#,
    );

    let mut attribute_types_op = env.create_collection_json(attribute_types_schema.clone());
    assert!(attribute_types_op.ok(), "{}", attribute_types_op.error());

    let mut attribute_values_op = env.create_collection_json(attribute_values_schema.clone());
    assert!(attribute_values_op.ok(), "{}", attribute_values_op.error());

    let mut attribute_types = attribute_types_op.get();
    let mut attribute_values = attribute_values_op.get();

    assert!(attribute_types.add(r#"{"id":"1","name":"Color","label":"Color","sort":1}"#).ok());
    assert!(attribute_types.add(r#"{"id":"2","name":"Size","label":"Size","sort":2}"#).ok());
    assert!(attribute_values.add(r#"{"id":"1","value":"Red","type_id":"1","sort":1}"#).ok());
    assert!(attribute_values.add(r#"{"id":"2","value":"Large","type_id":"2","sort":2}"#).ok());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    let mut body = json!({});
    body["searches"] = json!(json!([]));
    let mut search = json!({});
    search["collection"] = json!("AttributeTypes");
    search["q"] = json!("*");
    search["filter_by"] = json!("$AttributeValues(id: *)");
    search["facet_by"] = json!("$AttributeValues(value)");
    search["facet_return_parent"] = json!("*");
    body["searches"].push_back(search.clone());
    req.body = body.dump();

    let mut embedded_params = json!({});
    req.embedded_params_vec.push_back(embedded_params.clone());

    post_multi_search(&env, &mut req, &mut res);

    let mut response = parse(&res.body);
    assert_eq!(0, response.count("code"));
    assert_eq!(1 as usize, response["results"].size());
    assert_eq!(1 as usize, response["results"][0]["facet_counts"].size());
    assert_eq!("$AttributeValues(value)", response["results"][0]["facet_counts"][0]["field_name"]);
    assert_eq!(2 as usize, response["results"][0]["facet_counts"][0]["counts"].size());

    let mut parents_by_value: std::collections::BTreeMap<String, Value> = Default::default();
    for count in response["results"][0]["facet_counts"][0]["counts"].iter() {
        parents_by_value.insert((count["value"].s()).to_string(), count["parent"].clone());
    }

    assert_eq!(1, parents_by_value.count("Red"));
    assert_eq!(1, parents_by_value.count("Large"));

    assert_eq!("1", parents_by_value["Red"]["id"]);
    assert_eq!("Red", parents_by_value["Red"]["value"]);
    assert_eq!("1", parents_by_value["Red"]["type_id"]);
    assert_eq!(1, parents_by_value["Red"]["sort"]);

    assert_eq!("2", parents_by_value["Large"]["id"]);
    assert_eq!("Large", parents_by_value["Large"]["value"]);
    assert_eq!("2", parents_by_value["Large"]["type_id"]);
    assert_eq!(2, parents_by_value["Large"]["sort"]);
}

#[test]
fn Union() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "name", "type": "string" },
          {"name": "points", "type": "int32" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    for i in 0..20 {
        let mut doc = json!({});
        doc["name"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);
        coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    }

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    let mut body = json!({});

    body["union"] = json!(true);
    body["searches"] = json!(json!([]));
    let mut search = json!({});
    search["collection"] = json!("coll1");
    search["q"] = json!("title");
    search["query_by"] = json!("name");
    search["sort_by"] = json!("points:desc");
    body["searches"].push_back(search.clone());

    req.body = body.dump();
    let mut embedded_params = json!({});
    req.embedded_params_vec.push_back(embedded_params.clone());

    post_multi_search(&env, &mut req, &mut res);
    let mut response = parse(&res.body);
    assert_eq!(0, response.count("results"));
    assert_eq!(20, response["found"]);
}

#[test]
fn UnionSearchCutoffWithNothingToReturnIsRequestTimeout() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "title", "type": "string" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    for i in 0..10 {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "widget ", (i).to_string()));
        assert!(coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    }

    let mut body = json!({});
    body["union"] = json!(true);
    body["searches"] = json!(json!([]));
    let mut search = json!({});
    search["collection"] = json!("coll1");
    search["q"] = json!("widget");
    search["query_by"] = json!("title");
    body["searches"].push_back(search.clone());

    let make_req = || {
        let mut req = HttpReq::new();
        req.body = body.dump();
        req.embedded_params_vec.push_back(json!({}));
        // The search's budget is spent before it starts, so it is cut off before it finds anything.
        req.set_param("search_cutoff_ms", "0");
        req.set_param("use_cache", "true");
        return req;
    };

    let mut req = make_req();
    let mut res = HttpRes::new();
    // The handler streams its own response, so it has to mark it final.
    res.r#final = false;

    assert!(!post_multi_search(&env, &mut req, &mut res));
    assert_eq!(408, res.status_code);
    assert_eq!("Request Timeout", parse(&res.body)["message"]);
    assert!(res.r#final);

    // The 408 asks the client to retry, so it must not have been cached as the answer to that retry.
    req = make_req();
    res = HttpRes::new();
    res.r#final = false;

    assert!(!post_multi_search(&env, &mut req, &mut res));
    assert_eq!(408, res.status_code);
    assert!(res.r#final);
}

#[test]
fn ExportWithFilter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 2, &fields, "points").get();

    for i in 0..4 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);
        coll1.add(doc.dump());
    }

    let mut done = false;
    let mut res_body = String::new();

    let mut export_state = ExportShim::default();
    let mut filter_result = FilterResult::default();
    coll1.get_filter_ids_with_lock("points:>=0", &mut export_state.filter_result);

    export_state.set_collection(&coll1);

    stateful_export_docs(&env, &mut export_state, 2, &mut done);
    assert!(!done);
    assert_eq!('\n', export_state.res_body.back());

    // should not have trailing newline character for the last line
    stateful_export_docs(&env, &mut export_state, 2, &mut done);
    assert!(done);
    assert_eq!('}', export_state.res_body.back());
}

#[test]
fn ExportWithJoin() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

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

    let mut done = false;
    let mut res_body = String::new();

    let mut export_state = ExportShim::default();
    let mut coll1 = env.get_collection("Products").unwrap();
    coll1.get_filter_ids_with_lock("$Customers(customer_id:customer_a)", &mut export_state.filter_result);
    export_state.set_collection(&coll1);
    export_state.include_fields.insert("product_name".to_string());
    export_state.ref_include_exclude_fields_vec.push(ts_query::params::RefIncludeExcludeFields {
        collection_name: "Customers".into(),
        include_fields: "product_price".into(),
        strategy: ts_query::params::IncludeStrategy::Nest,
        ..Default::default()
    });

    stateful_export_docs(&env, &mut export_state, 1, &mut done);
    assert!(!done);
    assert_eq!('\n', export_state.res_body.back());
    let mut doc = parse(&export_state.res_body);
    assert_eq!("shampoo", doc["product_name"]);
    assert_eq!(143, doc["Customers"]["product_price"]);

    // should not have trailing newline character for the last line
    stateful_export_docs(&env, &mut export_state, 1, &mut done);
    assert!(done);
    assert_eq!('}', export_state.res_body.back());
    doc = parse(&export_state.res_body);
    assert_eq!("soap", doc["product_name"]);
    assert_eq!(73.5, doc["Customers"]["product_price"]);

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "Products");
    req.set_param("q", "*");
    req.set_param("filter_by", "$Customers(customer_id: customer_a)");

    get_export_documents(&env, &mut req, &mut res);

    let mut res_strs: Vec<String> = vec![];
    res_strs.extend(split(&res.body, "\n"));

    doc = parse(&res_strs[0]);
    assert_eq!(6 as usize, doc.size());
    assert_eq!(1, doc.count("product_name"));
    assert_eq!("shampoo", doc["product_name"]);
    assert_eq!(1, doc.count("Customers"));
    assert_eq!(5 as usize, doc["Customers"].size());
    assert_eq!(1, doc["Customers"].count("product_price"));
    assert_eq!(143, doc["Customers"]["product_price"]);

    doc = parse(&res_strs[1]);
    assert_eq!(6 as usize, doc.size());
    assert_eq!(1, doc.count("product_name"));
    assert_eq!("soap", doc["product_name"]);
    assert_eq!(1, doc.count("Customers"));
    assert_eq!(5 as usize, doc["Customers"].size());
    assert_eq!(1, doc["Customers"].count("product_price"));
    assert_eq!(73.5, doc["Customers"]["product_price"]);
    res.body.clear();
    req.set_param("filter_by", "rating: >2 && (id:* || $Customers(id:*))");
    req.set_param("include_fields", "$Customers(*,strategy:nest_array) as Customers");

    get_export_documents(&env, &mut req, &mut res);

    res_strs.clear();
    res_strs.extend(split(&res.body, "\n"));

    doc = parse(&res_strs[0]);
    assert_eq!(6 as usize, doc.size());
    assert_eq!(1, doc.count("product_name"));
    assert_eq!("soap", doc["product_name"]);
    assert_eq!(1, doc.count("Customers"));
    assert_eq!(2 as usize, doc["Customers"].size());
    assert_eq!(5 as usize, doc["Customers"][0].size());
    assert_eq!("customer_a", doc["Customers"][0]["customer_id"]);
    assert_eq!(73.5, doc["Customers"][0]["product_price"]);
    assert_eq!(5 as usize, doc["Customers"][1].size());
    assert_eq!("customer_b", doc["Customers"][1]["customer_id"]);
    assert_eq!(140, doc["Customers"][1]["product_price"]);
}

#[test]
fn ExportWithJoinHavingNoReferences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "redemption_codes",
                "fields": [
                    {"name": "code", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    schema_json = parse(
        r#"{
                "name": "transactions",
                "fields": [
                    {"name": "redemption_code", "type": "string", "reference": "redemption_codes.code", "optional": true},
                    {"name": "amount", "type": "int64"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "redemption_code": "1234",
                "amount": 100
            }"#,
        ),
        parse(
            r#"{
                "amount": 200
            }"#,
        ),
    ];
    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        // The first document is going to fail with the error:
        // Reference document having `code:= `1234`` not found in the collection `redemption_codes`.
        // assert!(add_op.ok(), "{}", add_op.error());
    }
    documents = vec![
        parse(
            r#"{
                "code": "1234"
            }"#,
        ),
        parse(
            r#"{
                "code": "5678"
            }"#,
        ),
    ];
    let mut redemption_codes = env.get_collection("redemption_codes").unwrap();
    for json in documents.iter() {
        let mut add_op = redemption_codes.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }
    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "redemption_codes");
    req.set_param("q", "*");
    req.set_param("filter_by", "id:* || $transactions(id:*)");
    get_export_documents(&env, &mut req, &mut res);
    let mut res_strs: Vec<String> = vec![];
    res_strs.extend(split(&res.body, "\n"));
    let mut doc = parse(&res_strs[0]);
    assert_eq!(2 as usize, doc.size());
    assert_eq!("1234", doc["code"]);
    doc = parse(&res_strs[1]);
    assert_eq!(2 as usize, doc.size());
    assert_eq!("5678", doc["code"]);
    res.body.clear();
}

#[test]
fn ExportIncludeExcludeFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "name", "type": "object" },
          {"name": "points", "type": "int32" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "name": {"first": "John", "last": "Smith"},
        "points": 100,
        "description": "description"
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "coll1");

    // include fields

    req.set_param("include_fields", "name.last");

    assert!(get_export_documents(&env, &mut req, &mut res));

    let mut res_strs: Vec<String> = vec![];
    res_strs.extend(split(&res.body, "\n"));
    let mut doc = parse(&res_strs[0]);
    assert_eq!(1 as usize, doc.size());
    assert_eq!(1, doc.count("name"));
    assert_eq!(1, doc["name"].count("last"));

    // exclude fields
    res.body.clear();
    req.params.remove("include_fields");
    req.set_param("exclude_fields", "name.last");
    assert!(get_export_documents(&env, &mut req, &mut res));

    res_strs.clear();
    res_strs.extend(split(&res.body, "\n"));
    doc = parse(&res_strs[0]);
    assert_eq!(4 as usize, doc.size());
    assert_eq!(1, doc.count("id"));
    assert_eq!(1, doc.count("points"));
    assert_eq!(1, doc.count("name"));
    assert_eq!(1, doc["name"].count("first"));
    assert_eq!(1, doc.count("description")); // field not in schema is exported

    // no include or exclude fields
    res.body.clear();
    req.params.remove("include_fields");
    req.params.remove("exclude_fields");
    assert!(get_export_documents(&env, &mut req, &mut res));

    res_strs.clear();
    res_strs.extend(split(&res.body, "\n"));
    doc = parse(&res_strs[0]);
    assert_eq!(4 as usize, doc.size());
    assert_eq!(1, doc.count("id"));
    assert_eq!(1, doc.count("points"));
    assert_eq!(1, doc.count("name"));
    assert_eq!(1, doc["name"].count("first"));
    assert_eq!(1, doc["name"].count("last"));
    assert_eq!(1, doc.count("description")); // field not in schema is exported

    // no match for filter_by
    res.body.clear();
    req.set_param("filter_by", "foo: val");
    assert!(!get_export_documents(&env, &mut req, &mut res));

    res_strs.clear();
    res_strs.extend(split(&res.body, "\n"));
    let mut error = parse(&res_strs[0]);
    assert_eq!(1 as usize, error.size());
    assert_eq!(1, error.count("message"));
    assert_eq!("Could not find a filter field named `foo` in the schema.", error["message"]);
    res.body.clear();
    req.set_param("filter_by", "foo: val");
    req.set_param("validate_field_names", "false");
    assert!(get_export_documents(&env, &mut req, &mut res));

    res_strs.clear();
    res_strs.extend(split(&res.body, "\n"));
    assert!(res_strs.empty());

    env.drop_collection("coll1");
}

#[test]
fn ExportIncludeExcludeFieldsWithFilter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "name", "type": "object" },
          {"name": "points", "type": "int32" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "name": {"first": "John", "last": "Smith"},
        "points": 100
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "coll1");

    // include fields

    req.set_param("include_fields", "name.last");
    req.set_param("filter_by", "points:>=0");

    get_export_documents(&env, &mut req, &mut res);

    let mut res_strs: Vec<String> = vec![];
    res_strs.extend(split(&res.body, "\n"));
    let mut doc = parse(&res_strs[0]);
    assert_eq!(1 as usize, doc.size());
    assert_eq!(1, doc.count("name"));
    assert_eq!(1, doc["name"].count("last"));

    // exclude fields
    res.body.clear();
    req.params.remove("include_fields");
    req.set_param("exclude_fields", "name.last");
    get_export_documents(&env, &mut req, &mut res);

    res_strs.clear();
    res_strs.extend(split(&res.body, "\n"));
    doc = parse(&res_strs[0]);
    assert_eq!(3 as usize, doc.size());
    assert_eq!(1, doc.count("id"));
    assert_eq!(1, doc.count("points"));
    assert_eq!(1, doc.count("name"));
    assert_eq!(1, doc["name"].count("first"));

    env.drop_collection("coll1");
}

#[test]
fn TestProxy() {
    let env = Env::new();
    setup_collection(&env);
    // DEV: a local server stands for https://typesense.org (the test needs no network).
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();
    rt.spawn(async move {
        let app = axum::Router::new().route("/", axum::routing::get(|| async { "<html>typesense</html>" }));
        axum::serve(listener, app).await.unwrap();
    });
    let url = format!("http://127.0.0.1:{port}/");

    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut direct = agent.get(&url).call().unwrap();
    let expected_status_code = u32::from(direct.status().as_u16());
    let res = direct.body_mut().read_to_string().unwrap();

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();
    let body = json!({"url": url, "method": "GET", "headers": {}});
    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(expected_status_code, resp.status_code);
    assert_eq!(res, resp.body);
}

#[test]
fn TestProxyInvalid() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut body = json!({});

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();

    // test with url as empty string
    body["url"] = json!("");
    body["method"] = json!("GET");
    body["headers"] = json!(json!({}));

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("URL and method must be non-empty strings.", parse(&resp.body)["message"]);

    // test with url as integer
    body["url"] = json!(123);
    body["method"] = json!("GET");

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("URL and method must be non-empty strings.", parse(&resp.body)["message"]);

    // test with no url parameter
    body.erase("url");
    body["method"] = json!("GET");

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Missing required fields.", parse(&resp.body)["message"]);

    // test with invalid method
    body["url"] = json!("https://typesense.org");
    body["method"] = json!("INVALID");

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Parameter `method` must be one of GET, POST, POST_STREAM, PUT, DELETE.", parse(&resp.body)["message"]);

    // test with method as integer
    body["method"] = json!(123);

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("URL and method must be non-empty strings.", parse(&resp.body)["message"]);

    // test with no method parameter
    body.erase("method");

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Missing required fields.", parse(&resp.body)["message"]);

    // test with body as integer
    body["method"] = json!("POST");
    body["body"] = json!(123);

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Body must be a string.", parse(&resp.body)["message"]);

    // test with headers as integer
    body["body"] = json!("");
    body["headers"] = json!(123);

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Headers must be a JSON object.", parse(&resp.body)["message"]);

    // test with ssl_verify as string
    body["headers"] = json!(json!({}));
    body["ssl_verify"] = json!("true");

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("SSL verify must be a boolean.", parse(&resp.body)["message"]);
}

#[test]
fn TestProxyTimeout() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut body = json!({});

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();

    // test with url as empty string
    body["url"] = json!("https://typesense.org/docs/");
    body["method"] = json!("GET");
    body["headers"] = json!(json!({}));
    body["headers"]["timeout_ms"] = json!("1");
    body["headers"]["num_retry"] = json!("1");

    req.body = body.dump();

    post_proxy(&env, &mut req, &mut resp);

    assert_eq!(408, resp.status_code);
    assert_eq!("Server error on remote server. Please try again later.", parse(&resp.body)["message"]);
}

#[test]
fn TestGetConversations() {
    let env = Env::new();
    setup_collection(&env);
    env.set_model_dir(test_models_dir());
    // v31 runs it only with an OpenAI key in `api_key`.
    let Ok(api_key) = std::env::var("api_key") else { return };
    let op = env.create_collection_json(parse(r#"{
        "name": "Products",
        "fields": [
            {"name": "product_name", "type": "string", "infix": true},
            {"name": "category", "type": "string"},
            {"name": "embedding", "type":"float[]", "embed":{"from": ["product_name", "category"], "model_config": {"model_name": "ts/e5-small"}}}
        ]
    }"#));
    assert!(op.ok(), "{}", op.error());
    let coll = op.get();
    for (name, category) in
        [("moisturizer", "beauty"), ("shampoo", "beauty"), ("shirt", "clothing"), ("pants", "clothing")]
    {
        let add_op = coll.add(json!({"product_name": name, "category": category}).dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }
    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.body =
        json!({"model_name": "openai/gpt-3.5-turbo", "api_key": api_key, "history_collection": "conversation_store"})
            .dump();
    assert!(post_conversation_model(&env, &mut req, &mut res), "{}", res.body);
    let model_id = parse(&res.body)["id"].s();

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "Products");
    req.set_param("q", "how many products are there for clothing category?");
    req.set_param("query_by", "embedding");
    req.set_param("conversation", "true");
    req.set_param("conversation_model_id", &model_id);
    assert!(get_search(&env, &mut req, &mut res), "{}", res.body);
    let id = parse(&res.body)["conversation"]["id"].s();

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "conversation_store");
    req.set_param("q", &id);
    req.set_param("query_by", "conversation_id");
    assert!(get_search(&env, &mut req, &mut res), "{}", res.body);
    assert_eq!(2, parse(&res.body)["hits"].as_array().unwrap().len());
}

#[test]
fn SampleGzipIndexTest() {
    let env = Env::new();
    setup_collection(&env);
    let fields = vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];
    // DEV: v31 does not look at the result (a string default sorting field is refused, as here).
    let _ = env.create_collection("coll_hnstories", 4, &fields, "title");

    let body = std::fs::read(fixture("test/resources/hnstories.jsonl.gz")).unwrap();
    let mut z = ts_server::http::GzipStream::default();
    let out = match z.push(&body, true) {
        Ok(out) => out,
        Err((_, e)) => panic!("{e}"),
    };
    let outbuffer = String::from_utf8(out).unwrap();
    let doc_lines: Vec<&str> = outbuffer.lines().collect();

    assert_eq!(14, doc_lines.len());
    assert_eq!(r#"{"points":1,"title":"DuckDuckGo Settings"}"#, doc_lines[0]);
    assert_eq!(r#"{"points":1,"title":"Making Twitter Easier to Use"}"#, doc_lines[1]);
    assert_eq!(r#"{"points":2,"title":"London refers Uber app row to High Court"}"#, doc_lines[2]);
    assert_eq!(
        r#"{"points":1,"title":"Young Global Leaders, who should be nominated? (World Economic Forum)"}"#,
        doc_lines[3]
    );
    assert_eq!(r#"{"points":1,"title":"Blooki.st goes BETA in a few hours"}"#, doc_lines[4]);
    assert_eq!(r#"{"points":1,"title":"Unicode Security Data: Beta Review"}"#, doc_lines[5]);
    assert_eq!(r#"{"points":2,"title":"FileMap: MapReduce on the CLI"}"#, doc_lines[6]);
    assert_eq!(r#"{"points":1,"title":"[Full Video] NBC News Interview with Edward Snowden"}"#, doc_lines[7]);
    assert_eq!(
        r#"{"points":1,"title":"Hybrid App Monetization Example with Mobile Ads and In-App Purchases"}"#,
        doc_lines[8]
    );
    assert_eq!(r#"{"points":1,"title":"We need oppinion from Android Developers"}"#, doc_lines[9]);
    assert_eq!(r#"{"points":1,"title":"\\t Why Mobile Developers Should Care About Deep Linking"}"#, doc_lines[10]);
    assert_eq!(
        r#"{"points":2,"title":"Are we getting too Sassy? Weighing up micro-optimisation vs. maintainability"}"#,
        doc_lines[11]
    );
    assert_eq!(r#"{"points":2,"title":"Google's XSS game"}"#, doc_lines[12]);
    assert_eq!(
        r#"{"points":1,"title":"Telemba Turns Your Old Roomba and Tablet Into a Telepresence Robot"}"#,
        doc_lines[13]
    );
}

#[test]
fn TestConversationModels() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-3.5-turbo",
        "max_bytes": 10000,
        "history_collection": "conversation_store"
    }"#,
    );

    env.set_model_dir(test_models_dir());

    if std::env::var("api_key").is_err() {
        return;
    }

    model_config["api_key"] = json!(std::env::var("api_key").unwrap_or_default());

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();

    req.body = model_config.dump();
    post_conversation_model(&env, &mut req, &mut resp);
    assert_eq!(200, resp.status_code);

    let mut id = parse(&resp.body)["id"].s();
    req.set_param("id", &id);
    get_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(200, resp.status_code);
    assert_eq!(id, parse(&resp.body)["id"].s());

    get_conversation_models(&env, &mut req, &mut resp);
    assert_eq!(200, resp.status_code);
    assert_eq!(1 as usize, parse(&resp.body).size());

    del_conversation_model(&env, &mut req, &mut resp);
    assert_eq!(200, resp.status_code);

    get_conversation_models(&env, &mut req, &mut resp);
    assert_eq!(200, resp.status_code);
    assert_eq!(0 as usize, parse(&resp.body).size());
}

#[test]
fn TestInvalidConversationModels() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    // test with no model_name
    let mut model_config = parse(
        r#"{
        "history_collection": "conversation_store"
    }"#,
    );

    if std::env::var("api_key").is_err() {
        return;
    }

    model_config["api_key"] = json!(std::env::var("api_key").unwrap_or_default());

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();

    req.body = model_config.dump();

    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Property `model_name` is not provided or not a string.", parse(&resp.body)["message"]);

    // test with invalid model_name
    model_config["model_name"] = json!("invalid_model_name");

    req.body = model_config.dump();

    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Model namespace `` is not supported.", parse(&resp.body)["message"]);

    // test with no api_key
    model_config["model_name"] = json!("openai/gpt-3.5-turbo");
    model_config.erase("api_key");

    req.body = model_config.dump();

    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("API key is not provided", parse(&resp.body)["message"]);

    // test with api_key as integer
    model_config["api_key"] = json!(123);

    req.body = model_config.dump();

    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("API key is not a string", parse(&resp.body)["message"]);

    // test with model_name as integer

    model_config["api_key"] = json!(std::env::var("api_key").unwrap_or_default());
    model_config["model_name"] = json!(123);

    req.body = model_config.dump();

    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Property `model_name` is not provided or not a string.", parse(&resp.body)["message"]);

    model_config["model_name"] = json!("openai/gpt-3.5-turbo");

    // test without max_bytes
    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Property `max_bytes` is not provided or not a number.", parse(&resp.body)["message"]);

    // test with max_bytes as string
    model_config["max_bytes"] = json!("10000");

    req.body = model_config.dump();
    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Property `max_bytes` is not provided or not a number.", parse(&resp.body)["message"]);

    // test with max_bytes as negative number
    model_config["max_bytes"] = json!(-10000);

    req.body = model_config.dump();
    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Property `max_bytes` must be a positive number.", parse(&resp.body)["message"]);

    model_config["max_bytes"] = json!(10000);
    model_config["history_collection"] = json!(123);

    // test with history_collection as integer
    req.body = model_config.dump();
    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Property `history_collection` is not provided or not a string.", parse(&resp.body)["message"]);

    // test with history_collection as empty string
    model_config["history_collection"] = json!("");

    req.body = model_config.dump();
    post_conversation_model(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("Collection not found", parse(&resp.body)["message"]);
}

#[test]
fn DeleteNonExistingDoc() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 2, &fields, "points").get();

    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    req.set_param("collection", "coll1");
    req.set_param("id", "9");
    del_remove_document(&env, &mut req, &mut res);
    assert_eq!(200, res.status_code);

    req.set_param("id", "10");
    del_remove_document(&env, &mut req, &mut res);
    assert_eq!(404, res.status_code);

    req.set_param("ignore_not_found", "true");
    del_remove_document(&env, &mut req, &mut res);
    assert_eq!(200, res.status_code);
}

#[test]
fn CollectionsPagination() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    //remove all collections first
    let mut collections = env.get_collections().get();
    for collection in collections.iter() {
        env.drop_collection(collection.get_name());
    }

    //create few collections
    for i in 0..5 {
        let mut coll_json = parse(
            r#"{
                "name": "cp",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
        );
        coll_json["name"] = json!(coll_json["name"].s() + &(i + 1).to_string());
        let mut coll_op = env.create_collection_json(coll_json.clone());
        assert!(coll_op.ok(), "{}", coll_op.error());
    }

    // DEV: the first page holds cp1 (name order; v31's hash map order puts cp2 first).
    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();

    req.set_param("offset", "0");
    req.set_param("limit", "1");

    let mut expected_meta_json = parse(
        r#"
        {
          "created_at":1663234047,
          "default_sorting_field":"",
          "enable_nested_fields":false,
          "fields":[
            {
              "facet":false,
              "index":true,
              "infix":false,
              "locale":"",
              "name":"title",
              "optional":false,
              "track_missing_values":false,
              "sort":false,
              "stem":false,
              "store": true,
              "type":"string",
              "stem_dictionary": "",
              "truncate_len": 100
            }
          ],
          "name":"cp1",
          "num_documents":0,
          "symbols_to_index":[],
          "synonym_sets":[],
          "curation_sets": [],
          "token_separators":[]
        }
    "#,
    );

    get_collections(&env, &mut req, &mut resp);

    let mut actual_json = parse(&resp.body);
    expected_meta_json["created_at"] = json!(actual_json[0]["created_at"]);

    assert_eq!(expected_meta_json.dump(), actual_json[0].dump());

    //invalid offset string
    req.set_param("offset", "0a");
    get_collections(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("{\"message\":\"Offset param should be unsigned integer.\"}", resp.body);

    //invalid limit string
    req.set_param("offset", "0");
    req.set_param("limit", "-1");
    get_collections(&env, &mut req, &mut resp);
    assert_eq!(400, resp.status_code);
    assert_eq!("{\"message\":\"Limit param should be unsigned integer.\"}", resp.body);
}

#[test]
fn OverridesPagination() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let ov_manager = env.curation_manager();
    ov_manager.init_store(store);
    ov_manager.add_curation_index("index", env.curation_index("index"));

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll2 = env.create_collection("coll2", 1, &fields, "points").get();

    for i in 0..5 {
        let mut curation_json = json!({"id": "curation", "rule": {"query": "not-found", "match": curation_t::MATCH_EXACT}, "metadata": {"foo": "bar"}});

        curation_json["id"] = json!(curation_json["id"].s() + &(i + 1).to_string());
        let mut curation = curation_t::default();
        curation_t::parse(&curation_json, "", &mut curation);

        ov_manager.upsert_curation_item("index", &curation_json);
    }

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();

    req.set_param("name", "index");
    req.set_param("offset", "0");
    req.set_param("limit", "1");

    get_curation_set_items(&env, &mut req, &mut resp);
    let mut expected_json = parse(
        r#"[
                    {
                        "excludes":[],
                        "filter_curated_hits":false,
                        "id":"curation1",
                        "includes":[],
                        "metadata":{"foo":"bar"},
                        "remove_matched_tokens":false,
                        "rule":{
                                "match":"exact",
                                "query":"not-found",
                                "stem":false,
                                "synonyms":false
                        },
                        "stop_processing":true
                    }]"#,
    );

    assert_eq!(expected_json.dump(), resp.body);

    //invalid offset string
    req.set_param("offset", "0a");
    get_collections(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("{\"message\":\"Offset param should be unsigned integer.\"}", resp.body);

    //invalid limit string
    req.set_param("offset", "0");
    req.set_param("limit", "-1");
    get_collections(&env, &mut req, &mut resp);
    assert_eq!(400, resp.status_code);
    assert_eq!("{\"message\":\"Limit param should be unsigned integer.\"}", resp.body);
}

#[test]
fn PutCurationSetItemReturnsNormalizedRuleFlags() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let ov_manager = env.curation_manager();
    ov_manager.init_store(store);
    assert!(ov_manager.add_curation_index("index", env.curation_index("index")).ok());

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();

    req.set_param("name", "index");
    req.set_param("id", "curation1");
    req.body = r#"{
        "rule": {
            "query": "not-found",
            "match": "exact"
        },
        "metadata": {
            "foo": "bar"
        }
    }"#
    .to_string();

    put_curation_set_item(&env, &mut req, &mut resp);

    assert_eq!(200, resp.status_code);
    let mut body = parse(&resp.body);
    assert_eq!("curation1", body["id"].s());
    assert!(!body["rule"]["synonyms"].b());
    assert!(!body["rule"]["stem"].b());
    assert_eq!("exact", body["rule"]["match"].s());
    assert_eq!("not-found", body["rule"]["query"].s());
}

#[test]
fn SynonymsPagination() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let synonym_index_manager = env.synonym_manager();
    synonym_index_manager.init_store(store);
    synonym_index_manager.add_empty_synonym_index("test");

    for i in 0..5 {
        let mut synonym_json = parse(
            r#"
                {
                    "id": "foobar",
                    "synonyms": ["blazer", "suit"]
                }"#,
        );

        synonym_json["id"] = json!(synonym_json["id"].s() + &(i + 1).to_string());

        synonym_index_manager.upsert_synonym_item("test", synonym_json);
    }

    let mut req = HttpReq::new();
    let mut resp = HttpRes::new();

    req.set_param("name", "test");
    req.set_param("offset", "0");
    req.set_param("limit", "1");

    get_synonym_set_items(&env, &mut req, &mut resp);

    let mut expected_json = parse(
        r#"[
                    {
                        "id":"foobar1",
                        "root":"",
                        "synonyms":["blazer","suit"]
                    }
    ]"#,
    );

    assert_eq!(expected_json.dump(), resp.body);

    //invalid offset string
    req.set_param("offset", "0a");
    get_collections(&env, &mut req, &mut resp);

    assert_eq!(400, resp.status_code);
    assert_eq!("{\"message\":\"Offset param should be unsigned integer.\"}", resp.body);

    //invalid limit string
    req.set_param("offset", "0");
    req.set_param("limit", "-1");
    get_collections(&env, &mut req, &mut resp);
    assert_eq!(400, resp.status_code);
    assert_eq!("{\"message\":\"Limit param should be unsigned integer.\"}", resp.body);
}

#[test]
fn CollectionMetadataUpdate() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "collection_meta",
        "enable_nested_fields": true,
        "fields": [
          {"name": "value.color", "type": "string", "optional": false, "facet": true },
          {"name": "value.r", "type": "int32", "optional": false, "facet": true },
          {"name": "value.g", "type": "int32", "optional": false, "facet": true },
          {"name": "value.b", "type": "int32", "optional": false, "facet": true }
        ],
        "metadata": {
            "batch_job":"",
            "indexed_from":"2023-04-20T00:00:00.000Z",
            "total_docs": 0
        }
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut collection_meta_json = String::new();
    let mut collection_meta = json!({});
    let mut next_seq_id = String::new();
    let mut next_collection_id = String::new();

    env.store_get(Collection::get_meta_key("collection_meta"), &mut collection_meta_json);

    let mut expected_meta_json = parse(
        r#"
        {
            "created_at":1705482381,
            "default_sorting_field":"",
            "enable_nested_fields":true,
            "fallback_field_type":"",
            "fields":[
                {
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.color",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":false,
                    "store":true,
                    "type":"string",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },
                {
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.r",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },{
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.g",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },{
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.b",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                }
            ],
            "id":1,
            "metadata":{
                "batch_job":"",
                "indexed_from":"2023-04-20T00:00:00.000Z",
                "total_docs":0
            },
            "name":"collection_meta",
            "num_memory_shards":4,
            "symbols_to_index":[],
            "synonym_sets":[],
            "curation_sets": [],
            "token_separators":[]
    }"#,
    );

    let mut actual_json = parse(&collection_meta_json);
    expected_meta_json["created_at"] = json!(actual_json["created_at"]);

    assert_eq!(expected_meta_json.dump(), actual_json.dump());

    //try setting empty metadata
    let mut metadata = parse(
        r#"{
        "metadata": {}
    }"#,
    );

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    req.set_param("collection", "collection_meta");
    req.body = metadata.dump();
    patch_update_collection(&env, &mut req, &mut res);

    expected_meta_json = parse(
        r#"
        {
            "created_at":1705482381,
            "default_sorting_field":"",
            "enable_nested_fields":true,
            "fallback_field_type":"",
            "fields":[
                {
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.color",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":false,
                    "store":true,
                    "type":"string",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },
                {
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.r",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },{
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.g",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },{
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.b",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                }
            ],
            "id":1,
            "metadata":{
            },
            "name":"collection_meta",
            "num_memory_shards":4,
            "symbols_to_index":[],
            "synonym_sets":[],
            "curation_sets": [],
            "token_separators":[]
    }"#,
    );

    env.store_get(Collection::get_meta_key("collection_meta"), &mut collection_meta_json);
    actual_json = parse(&collection_meta_json);
    expected_meta_json["created_at"] = json!(actual_json["created_at"]);
    assert_eq!(expected_meta_json.dump(), actual_json.dump());
}

#[test]
fn CollectionUpdateValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "collection_meta",
        "enable_nested_fields": true,
        "fields": [
          {"name": "value.color", "type": "string", "optional": false, "facet": true },
          {"name": "value.r", "type": "int32", "optional": false, "facet": true },
          {"name": "value.g", "type": "int32", "optional": false, "facet": true },
          {"name": "value.b", "type": "int32", "optional": false, "facet": true }
        ],
        "metadata": {
            "batch_job":"",
            "indexed_from":"2023-04-20T00:00:00.000Z",
            "total_docs": 0
        }
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut alter_schema = parse(
        r#"{
        "metadata": {},
        "fields":[
            {"name": "value.color", "drop": true },
           {"name": "value.color", "type": "string", "facet": true }
        ]
    }"#,
    );

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    req.set_param("collection", "collection_meta");
    req.body = alter_schema.dump();

    assert!(patch_update_collection(&env, &mut req, &mut res));

    alter_schema = parse(
        r#"{
        "metadata": {},
        "symbols_to_index":[]
    }"#,
    );

    req.body = alter_schema.dump();
    assert!(!patch_update_collection(&env, &mut req, &mut res));
    assert_eq!(
        "{\"message\":\"Only `fields`, `metadata` and `synonym_sets` can be updated at the moment.\"}",
        res.body
    );

    alter_schema = parse(
        r#"{
        "symbols_to_index":[]
    }"#,
    );

    req.body = alter_schema.dump();
    assert!(!patch_update_collection(&env, &mut req, &mut res));
    assert_eq!(
        "{\"message\":\"Only `fields`, `metadata` and `synonym_sets` can be updated at the moment.\"}",
        res.body
    );

    alter_schema = parse(
        r#"{
        "name": "collection_meta2",
        "metadata": {},
        "fields":[
            {"name": "value.hue", "type": "int32", "optional": false, "facet": true }
        ]
    }"#,
    );

    req.body = alter_schema.dump();
    assert!(!patch_update_collection(&env, &mut req, &mut res));
    assert_eq!(
        "{\"message\":\"Only `fields`, `metadata` and `synonym_sets` can be updated at the moment.\"}",
        res.body
    );

    alter_schema = parse(
        r#"{
    }"#,
    );

    req.body = alter_schema.dump();
    assert!(!patch_update_collection(&env, &mut req, &mut res));
    assert_eq!("{\"message\":\"Alter payload is empty.\"}", res.body);
}

#[test]
fn DocumentGetIncludeExcludeFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("brand", field_types::STRING, true, true),
        field!("size", field_types::INT32, true, false),
        field!("colors", field_types::STRING_ARRAY, true, false),
        field!("rating", field_types::FLOAT, true, false),
    ];

    let coll1 = env.create_collection("coll1", 4, &fields, "rating").get();

    let mut doc = json!({});
    doc["id"] = json!("1");
    doc["title"] = json!("Denim jeans");
    doc["brand"] = json!("Spykar");
    doc["size"] = json!(40);
    doc["colors"] = json!(json!(["blue", "black", "grey"]));
    doc["rating"] = json!(4.5);
    coll1.add(doc.dump());

    doc["id"] = json!("2");
    doc["title"] = json!("Denim jeans");
    doc["brand"] = json!("Levis");
    doc["size"] = json!(42);
    doc["colors"] = json!(json!(["blue", "black"]));
    doc["rating"] = json!(4.4);
    coll1.add(doc.dump());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    req.set_param("collection", "coll1");
    req.set_param("id", "1");

    //normal doc fetch
    assert!(get_fetch_document(&env, &mut req, &mut res));
    let mut resp = parse(&res.body);
    assert_eq!(6 as usize, resp.size());
    assert!(resp.contains("brand"));
    assert!(resp.contains("size"));
    assert!(resp.contains("colors"));
    assert!(resp.contains("rating"));
    assert!(resp.contains("id"));
    assert!(resp.contains("title"));

    //include fields
    req.set_param("include_fields", "brand,size,colors");

    assert!(get_fetch_document(&env, &mut req, &mut res));
    resp = parse(&res.body);
    assert_eq!(3 as usize, resp.size());
    assert!(resp.contains("brand"));
    assert!(resp.contains("size"));
    assert!(resp.contains("colors"));
    assert!(!resp.contains("rating"));

    //exclude fields
    req.params.remove("include_fields");
    req.set_param("exclude_fields", "brand,size,colors");
    assert!(get_fetch_document(&env, &mut req, &mut res));
    resp = parse(&res.body);
    assert_eq!(3 as usize, resp.size());
    assert!(resp.contains("id"));
    assert!(resp.contains("title"));
    assert!(resp.contains("rating"));
    assert!(!resp.contains("brand"));

    //both include and exclude fields
    req.set_param("include_fields", "title,rating");
    req.set_param("exclude_fields", "brand,size,colors");
    assert!(get_fetch_document(&env, &mut req, &mut res));
    resp = parse(&res.body);
    assert_eq!(2 as usize, resp.size());
    assert!(resp.contains("title"));
    assert!(resp.contains("rating"));
    assert!(!resp.contains("id"));
}

#[test]
fn DocumentGetIncludeExcludeReferenceFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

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

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    req.set_param("collection", "books");
    req.set_param("id", "1");
    req.set_param("include_fields", "id, $authors(id)");

    assert!(get_fetch_document(&env, &mut req, &mut res));
    let mut resp = parse(&res.body);
    assert_eq!(2 as usize, resp.size());
    assert!(resp.contains("id"));
    assert!(resp.contains("authors"));
    assert!(resp["authors"].contains("id"));

    req.set_param("include_fields", "id, $authors(*)");
    req.set_param("exclude_fields", "$authors(first_name, last_name)");
    assert!(get_fetch_document(&env, &mut req, &mut res));
    resp = parse(&res.body);
    assert_eq!(2 as usize, resp.size());
    assert!(resp.contains("id"));
    assert!(resp.contains("authors"));
    assert!(resp["authors"].contains("id"));
}

#[test]
fn JoinPolicyAppliesToExportAndDocumentGet() {
    let env = Env::new();
    setup_collection(&env);
    let create_op = env.create_collection_json(parse(
        r#"{"name": "endpoint_policy_authors", "fields": [
        {"name": "name", "type": "string"}, {"name": "private_notes", "type": "string"}]}"#,
    ));
    assert!(create_op.ok());
    assert!(create_op.get().add(r#"{"id":"author-1","name":"Alice","private_notes":"secret"}"#).ok());
    let create_op = env.create_collection_json(parse(r#"{"name": "endpoint_policy_books", "fields": [
        {"name": "title", "type": "string"}, {"name": "author_id", "type": "string", "reference": "endpoint_policy_authors.id"}]}"#));
    assert!(create_op.ok());
    assert!(create_op.get().add(r#"{"id":"book-1","title":"One","author_id":"author-1"}"#).ok());

    let st = env.server();
    let key = |value: &str, description: &str, joins: Value| {
        let mut k = ts_auth::ApiKey::new(
            value,
            description,
            vec!["documents:get".into(), "documents:export".into()],
            vec!["endpoint_policy_books".into()],
            ts_auth::FAR_FUTURE_TIMESTAMP,
        );
        k.joins = joins;
        k
    };
    let no_joins_key = key("NoEndpointJoinsKey", "no endpoint joins", json!({}));
    assert!(st.auth.create_key(no_joins_key.clone()).is_ok());
    let attach_auth_context = |req: &mut HttpReq, action: &str, key: &str| -> bool {
        let presets = st.manager.presets();
        match st.auth.authenticate(action, &[ts_auth::CollectionKey::new("endpoint_policy_books", key)], &*presets) {
            Some(embedded) => {
                req.embedded_params_vec = embedded.into_iter().map(Value::Object).collect();
                true
            }
            None => false,
        }
    };
    let request = |pairs: &[(&str, &str)]| {
        let mut req = HttpReq::new();
        for (k, v) in pairs {
            req.set_param(k, v);
        }
        req
    };

    let mut req = request(&[
        ("collection", "endpoint_policy_books"),
        ("id", "book-1"),
        ("include_fields", "title,$endpoint_policy_authors(name)"),
    ]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:get", &no_joins_key.value));
    assert!(!get_fetch_document(&env, &mut req, &mut res));
    assert_eq!(403, res.status_code);
    assert_eq!(
        "Joining collection `endpoint_policy_authors` is not allowed by this API key.",
        parse(&res.body)["message"]
    );

    let mut req = request(&[
        ("collection", "endpoint_policy_books"),
        ("filter_by", "$endpoint_policy_authors(name:=Alice)"),
        ("include_fields", "title,$endpoint_policy_authors(name)"),
    ]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:export", &no_joins_key.value));
    assert!(!get_export_documents(&env, &mut req, &mut res));
    assert_eq!(403, res.status_code);
    assert_eq!(
        "Joining collection `endpoint_policy_authors` is not allowed by this API key.",
        parse(&res.body)["message"]
    );

    let policy = json!({"endpoint_policy_authors": {"allowed_fields": ["name"], "denied_fields": ["private_notes"]}});
    let restricted_key = key("RestrictedEndpointJoinsKey", "restricted endpoint joins", policy);
    assert!(st.auth.create_key(restricted_key.clone()).is_ok());

    let mut req = request(&[
        ("collection", "endpoint_policy_books"),
        ("id", "book-1"),
        ("include_fields", "title,$endpoint_policy_authors(name)"),
    ]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:get", &restricted_key.value));
    assert!(get_fetch_document(&env, &mut req, &mut res));
    let response = parse(&res.body);
    assert_eq!("Alice", response["endpoint_policy_authors"]["name"]);
    assert_eq!(0, response["endpoint_policy_authors"].count("private_notes"));

    let mut req = request(&[
        ("collection", "endpoint_policy_books"),
        ("id", "book-1"),
        ("include_fields", "$endpoint_policy_authors(private_notes)"),
    ]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:get", &restricted_key.value));
    assert!(!get_fetch_document(&env, &mut req, &mut res));
    assert_eq!(403, res.status_code);

    let mut req = request(&[
        ("collection", "endpoint_policy_books"),
        ("filter_by", "$endpoint_policy_authors(name:=Alice)"),
        ("include_fields", "title,$endpoint_policy_authors(name)"),
    ]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:export", &restricted_key.value));
    assert!(get_export_documents(&env, &mut req, &mut res));
    let response = parse(&res.body);
    assert_eq!("Alice", response["endpoint_policy_authors"]["name"]);
    assert_eq!(0, response["endpoint_policy_authors"].count("private_notes"));

    let mut req = request(&[
        ("collection", "endpoint_policy_books"),
        ("filter_by", "$endpoint_policy_authors(private_notes:=secret)"),
    ]);
    let mut res = HttpRes::new();
    assert!(attach_auth_context(&mut req, "documents:export", &restricted_key.value));
    assert!(!get_export_documents(&env, &mut req, &mut res));
    assert_eq!(403, res.status_code);
}

#[test]
fn CollectionSchemaResponseWithStoreValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
            "name": "collection3",
            "enable_nested_fields": true,
            "fields": [
                {"name": "title", "type": "string", "locale": "en", "store":false},
                {"name": "points", "type": "int32"}
            ],
            "default_sorting_field": "points"
        }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    req.set_param("collection", "collection3");
    assert!(get_collection_summary(&env, &mut req, &mut res));

    let mut res_json = parse(&res.body);

    let mut expected_json = parse(
        r#"{
        "default_sorting_field":"points",
        "enable_nested_fields":true,
        "fields":[
                {
                    "facet":false,
                    "index":true,
                    "infix":false,
                    "locale":"en",
                    "name":"title",
                    "optional":false,
                    "track_missing_values":false,
                    "sort":false,
                    "stem":false,
                    "store":false,
                    "type":"string",
                    "stem_dictionary": "",
                    "truncate_len":100
                },
                {
                    "facet":false,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"points",
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "stem":false,
                    "store":true,
                    "type":"int32",
                    "stem_dictionary": "",
                    "truncate_len":100
                }],
                "name":"collection3",
                "num_documents":0,
                "symbols_to_index":[],
                "synonym_sets":[],
                "curation_sets": [],
                "token_separators":[]
    }"#,
    );

    expected_json["created_at"] = json!(res_json["created_at"]);
    assert_eq!(expected_json, res_json);
}

#[test]
fn TruncateFieldValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    // `truncate_len` must be an integer
    let mut schema = parse(
        r#"{
        "name": "truncate_validation",
        "fields": [
            {"name": "title", "type": "string", "truncate_len": "false"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!("The `truncate_len` property of the field `title` should be a non-negative integer.", op.error());
}

#[test]
fn TruncateFieldValidationNegative() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "truncate_validation_negative",
        "fields": [
            {"name": "title", "type": "string", "truncate_len": -1}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!("The `truncate_len` property of the field `title` should be a non-negative integer.", op.error());
}

#[test]
fn StatefulRemoveDocsWithReturnValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 2, &fields, "points").get();

    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    let mut done = false;
    let mut deletion_state = DeletionShim::default();
    deletion_state.set_collection(&coll1);
    deletion_state.num_removed = 0;
    deletion_state.return_doc = true;
    deletion_state.return_id = true;

    // Single document match with return values
    let mut filter_results = FilterResult::default();
    coll1.get_filter_ids_with_lock("points: 5", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 5, &mut done);
    assert_eq!(1, deletion_state.num_removed);
    assert!(done);
    assert_eq!(1 as usize, deletion_state.removed_docs.size());
    assert_eq!(1 as usize, deletion_state.removed_ids.size());

    assert_eq!("5", deletion_state.removed_docs[0]["id"]);
    assert_eq!("Title 5", deletion_state.removed_docs[0]["title"]);
    assert_eq!(5, deletion_state.removed_docs[0]["points"]);
    assert_eq!("5", deletion_state.removed_ids[0]);

    // Multiple document match with return values

    deletion_state.index_ids.clear();
    deletion_state.offsets.clear();
    deletion_state.num_removed = 0;
    deletion_state.removed_docs.clear();
    deletion_state.removed_ids.clear();

    coll1.get_filter_ids_with_lock("points:>= 6", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 2, &mut done);
    assert_eq!(2, deletion_state.num_removed);
    assert!(!done);
    assert_eq!(2 as usize, deletion_state.removed_docs.size());
    assert_eq!(2 as usize, deletion_state.removed_ids.size());

    stateful_remove_docs(&env, &mut deletion_state, 10, &mut done);
    assert_eq!(4, deletion_state.num_removed);
    assert!(done);
    assert_eq!(4 as usize, deletion_state.removed_docs.size());
    assert_eq!(4 as usize, deletion_state.removed_ids.size());

    // Check return_doc=true, return_id=false

    deletion_state.index_ids.clear();
    deletion_state.offsets.clear();
    deletion_state.num_removed = 0;
    deletion_state.removed_docs.clear();
    deletion_state.removed_ids.clear();
    deletion_state.return_doc = true;
    deletion_state.return_id = false;

    // Add documents back
    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    coll1.get_filter_ids_with_lock("points: 3", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 5, &mut done);
    assert_eq!(1, deletion_state.num_removed);
    assert!(done);
    assert_eq!(1 as usize, deletion_state.removed_docs.size());
    assert_eq!(0 as usize, deletion_state.removed_ids.size());
    assert_eq!("3", deletion_state.removed_docs[0]["id"]);

    // Check return_doc=false, return_id=true

    deletion_state.index_ids.clear();
    deletion_state.offsets.clear();
    deletion_state.num_removed = 0;
    deletion_state.removed_docs.clear();
    deletion_state.removed_ids.clear();
    deletion_state.return_doc = false;
    deletion_state.return_id = true;

    // Add documents back
    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    coll1.get_filter_ids_with_lock("points: 4", &mut filter_results);
    deletion_state.index_ids.push(filter_results.docs.clone());
    for i in 0..deletion_state.index_ids.size() {
        deletion_state.offsets.push(0);
    }

    stateful_remove_docs(&env, &mut deletion_state, 5, &mut done);
    assert_eq!(1, deletion_state.num_removed);
    assert!(done);
    assert_eq!(0 as usize, deletion_state.removed_docs.size());
    assert_eq!(1 as usize, deletion_state.removed_ids.size());
    assert_eq!("4", deletion_state.removed_ids[0]);

    env.drop_collection("coll1");
}

#[test]
fn RemoveIfFoundManyBasicBehavior() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 2, &fields, "points").get();

    for i in 0..10 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut seq_1_op = coll1.doc_id_to_seq_id("1");
    let mut seq_2_op = coll1.doc_id_to_seq_id("2");
    assert!(seq_1_op.ok(), "{}", seq_1_op.error());
    assert!(seq_2_op.ok(), "{}", seq_2_op.error());

    let mut seq_ids: Vec<u32> = vec![seq_1_op.get(), seq_2_op.get(), (seq_2_op.get() + 10000)];

    let mut removed_docs: Vec<Value> = vec![];
    let mut remove_op = coll1.remove_if_found_many_into(&seq_ids, true, &mut removed_docs);
    assert!(remove_op.ok(), "{}", remove_op.error());
    assert_eq!(2, remove_op.get());
    assert_eq!(2 as usize, removed_docs.size());
    assert_eq!(8, coll1.get_num_documents());

    let mut found_1 = false;
    let mut found_2 = false;
    for removed_doc in removed_docs.iter() {
        if removed_doc["id"] == "1" {
            found_1 = true.clone();
        }

        if removed_doc["id"] == "2" {
            found_2 = true.clone();
        }
    }
    assert!(found_1);
    assert!(found_2);

    let mut get_1_op = coll1.get("1");
    let mut get_2_op = coll1.get("2");
    let mut get_3_op = coll1.get("3");
    assert!(!get_1_op.ok());
    assert!(!get_2_op.ok());
    assert_eq!(404, get_1_op.code());
    assert_eq!(404, get_2_op.code());
    assert!(get_3_op.ok(), "{}", get_3_op.error());

    env.drop_collection("coll1");
}

#[test]
fn RemoveIfFoundManyWithCascadeReference() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut products_schema = parse(
        r#"{
        "name": "Products",
        "fields": [
            {"name": "product_id", "type": "string"},
            {"name": "name", "type": "string"}
        ]
    }"#,
    );

    let mut orders_schema = parse(
        r#"{
        "name": "Orders",
        "fields": [
            {"name": "order_id", "type": "string"},
            {"name": "product_id", "type": "string", "reference": "Products.product_id"}
        ]
    }"#,
    );

    let mut products_op = env.create_collection_json(products_schema.clone());
    assert!(products_op.ok(), "{}", products_op.error());

    let mut orders_op = env.create_collection_json(orders_schema.clone());
    assert!(orders_op.ok(), "{}", orders_op.error());

    let mut products = products_op.get();
    let mut orders = orders_op.get();

    assert!(products.add(r#"{"id":"p1","product_id":"p1","name":"shampoo"}"#).ok());
    assert!(orders.add(r#"{"id":"o1","order_id":"o1","product_id":"p1"}"#).ok());

    let mut product_seq_op = products.doc_id_to_seq_id("p1");
    assert!(product_seq_op.ok(), "{}", product_seq_op.error());

    let mut remove_op = products.remove_if_found_many(&[product_seq_op.get()], true);
    assert!(remove_op.ok(), "{}", remove_op.error());
    assert_eq!(1, remove_op.get());

    let mut product_get_op = products.get("p1");
    let mut order_get_op = orders.get("o1");
    assert!(!product_get_op.ok());
    assert!(!order_get_op.ok());
    assert_eq!(404, product_get_op.code());
    assert_eq!(404, order_get_op.code());

    env.drop_collection("Orders");
    env.drop_collection("Products");
}

#[test]
fn StatefulRemoveDocsUsesBoundedInternalBatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 2, &fields, "points").get();

    for i in 0..1205 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut deletion_state = DeletionShim::default();
    deletion_state.set_collection(&coll1);
    deletion_state.num_removed = 0;

    let mut filter_results = FilterResult::default();
    let mut filter_op = coll1.get_filter_ids_with_lock("points:>= 0", &mut filter_results);
    assert!(filter_op.ok(), "{}", filter_op.error());
    deletion_state.index_ids.push(filter_results.docs.clone());
    deletion_state.offsets.push(0);

    let mut done = false;
    let mut remove_op = stateful_remove_docs(&env, &mut deletion_state, 1000000000, &mut done);
    assert!(remove_op.ok(), "{}", remove_op.error());
    assert_eq!(1000, deletion_state.num_removed);
    assert!(!done);

    remove_op = stateful_remove_docs(&env, &mut deletion_state, 1000000000, &mut done);
    assert!(remove_op.ok(), "{}", remove_op.error());
    assert_eq!(1205, deletion_state.num_removed);
    assert!(done);
    assert_eq!(0, coll1.get_num_documents());

    env.drop_collection("coll1");
}

#[test]
fn RemoveDocumentsWithReturnValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 2, &fields, "points").get();

    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    // Test with both return_doc and return_id
    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    req.set_param("collection", "coll1");
    req.set_param("filter_by", "points: 5");
    req.set_param("return_doc", "true");
    req.set_param("return_id", "true");

    del_remove_documents(&env, &mut req, &mut res);

    let mut res_json = parse(&res.body);
    assert_eq!(1, res_json["num_deleted"].i());
    assert!(res_json.contains("documents"));
    assert!(res_json.contains("ids"));
    assert_eq!(1 as usize, res_json["documents"].size());
    assert_eq!(1 as usize, res_json["ids"].size());
    assert_eq!("5", res_json["documents"][0]["id"]);
    assert_eq!("5", res_json["ids"][0]);

    // Test with only return_doc
    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    req = HttpReq::new();
    res = HttpRes::new();

    req.set_param("collection", "coll1");
    req.set_param("filter_by", "points: 4");
    req.set_param("return_doc", "true");

    del_remove_documents(&env, &mut req, &mut res);

    res_json = parse(&res.body);
    assert_eq!(1, res_json["num_deleted"].i());
    assert!(res_json.contains("documents"));
    assert!(!res_json.contains("ids"));
    assert_eq!(1 as usize, res_json["documents"].size());
    assert_eq!("4", res_json["documents"][0]["id"]);

    // Test with only return_id
    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    req = HttpReq::new();
    res = HttpRes::new();

    req.set_param("collection", "coll1");
    req.set_param("filter_by", "points: 3");
    req.set_param("return_id", "true");

    del_remove_documents(&env, &mut req, &mut res);

    res_json = parse(&res.body);
    assert_eq!(1, res_json["num_deleted"].i());
    assert!(!res_json.contains("documents"));
    assert!(res_json.contains("ids"));
    assert_eq!(1 as usize, res_json["ids"].size());
    assert_eq!("3", res_json["ids"][0]);

    // Test with multiple documents
    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    req = HttpReq::new();
    res = HttpRes::new();

    req.set_param("collection", "coll1");
    req.set_param("filter_by", "points:>= 7");
    req.set_param("return_doc", "true");
    req.set_param("return_id", "true");

    del_remove_documents(&env, &mut req, &mut res);

    res_json = parse(&res.body);
    assert_eq!(3, res_json["num_deleted"].i());
    assert!(res_json.contains("documents"));
    assert!(res_json.contains("ids"));
    assert_eq!(3 as usize, res_json["documents"].size());
    assert_eq!(3 as usize, res_json["ids"].size());

    // Test without return parameters
    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    req = HttpReq::new();
    res = HttpRes::new();

    req.set_param("collection", "coll1");
    req.set_param("filter_by", "points: 2");

    del_remove_documents(&env, &mut req, &mut res);

    res_json = parse(&res.body);
    assert_eq!(1, res_json["num_deleted"].i());
    assert!(!res_json.contains("documents"));
    assert!(!res_json.contains("ids"));

    env.drop_collection("coll1");
}

#[test]
fn UnionRemoveDuplicates() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    setup_collection(&env);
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

    let mut searches = parse(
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

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    let mut body = json!({});

    body["union"] = json!(true);
    body["remove_duplicates"] = json!(true);
    body["searches"] = json!(searches);

    req.body = body.dump();
    let mut embedded_params = json!({});
    req.embedded_params_vec = vec![embedded_params.clone(); 4];

    post_multi_search(&env, &mut req, &mut res);
    let mut response = parse(&res.body);
    assert_eq!(2, response["found"]);
    assert_eq!(2 as usize, response["hits"].size());
    assert_eq!("1", response["hits"][0]["document"]["id"]);
    assert_eq!("0", response["hits"][1]["document"]["id"]);

    //check setting remove_duplicates to false
    req.params.clear();
    body.clear();
    body["searches"] = json!(searches);
    body["union"] = json!(true);
    body["remove_duplicates"] = json!(false);
    req.body = body.dump();

    post_multi_search(&env, &mut req, &mut res);
    response = parse(&res.body);
    assert_eq!(5, response["found"].i());
    assert_eq!(5 as usize, response["hits"].size());
    assert_eq!("1", response["hits"][0]["document"]["id"]);
    assert_eq!("0", response["hits"][1]["document"]["id"]);
    assert_eq!("0", response["hits"][2]["document"]["id"]);
    assert_eq!("1", response["hits"][3]["document"]["id"]);
    assert_eq!("1", response["hits"][4]["document"]["id"]);
}

#[test]
fn MaxQueryLengthTruncatesSingleMultiAndUnionWithCache() {
    let env = Env::new();
    setup_collection(&env);
    let st = env.server();
    st.cache.clear();
    env.set_max_query_len(4);
    for kind in ["single", "multi", "union"] {
        let name = format!("query_limit_{kind}");
        let created =
            env.create_collection_json(json!({"name": name, "fields": [{"name": "title", "type": "string"}]}));
        assert!(created.ok(), "{}", created.error());
        let collection = created.get();
        assert!(collection.add(r#"{"id":"1","title":"café"}"#).ok());
        let invoke = |query: &str, cache: bool| -> Value {
            let common = [("use_cache", if cache { "true" } else { "false" }), ("cache_ttl", "600")];
            let (status, res) = if kind == "single" {
                let mut p: Vec<(&str, &str)> = common.to_vec();
                p.extend([
                    ("q", query),
                    ("query_by", "title"),
                    ("num_typos", "0"),
                    ("prefix", "false"),
                    ("drop_tokens_threshold", "0"),
                ]);
                pipeline(
                    &env,
                    "GET",
                    &format!("/collections/{name}/documents/search?{}", query_string(&p)),
                    "",
                    "auth_key",
                )
            } else {
                let search = json!({"collection": name, "q": query, "query_by": "title", "num_typos": 0, "prefix": false, "drop_tokens_threshold": 0});
                let mut body = json!({"searches": [search.clone(), search]});
                if kind == "union" {
                    body["union"] = json!(true);
                }
                pipeline(&env, "POST", &format!("/multi_search?{}", query_string(&common)), &body.dump(), "auth_key")
            };
            assert_eq!(200, status, "{res}");
            parse(&res)
        };
        let members = |response: &Value| -> Vec<Value> {
            if kind == "multi" { response["results"].as_array().unwrap().clone() } else { vec![response.clone()] }
        };
        let prefix = members(&invoke("café", false));
        let first_response = invoke("cafézzzzzz", true);
        let first = members(&first_response);
        assert_eq!(prefix.len(), first.len());
        for i in 0..first.len() {
            assert_eq!(prefix[i]["hits"], first[i]["hits"]);
            assert_eq!(prefix[i]["found"], first[i]["found"]);
            if kind == "union" {
                for params in first[i]["union_request_params"].as_array().unwrap() {
                    assert_eq!("café", params["q"]);
                }
            } else {
                assert_eq!("café", first[i]["request_params"]["q"]);
            }
        }
        // Mutating the corpus independently proves the next response is cached.
        assert!(collection.add(r#"{"id":"2","title":"café"}"#).ok());
        assert_eq!(first_response, invoke("cafézzzzzz", true));
        let fresh = members(&invoke("cafézzzzzz", false));
        for i in 0..fresh.len() {
            assert!(fresh[i]["found"].as_u64().unwrap() > first[i]["found"].as_u64().unwrap());
        }
        st.cache.clear();
        env.set_max_query_len(0);
        for member in members(&invoke("cafézzzzzz", false)) {
            assert_eq!(0, member["found"]);
        }
        env.set_max_query_len(4);
    }
    st.cache.clear();
}
