//! v31 `test/core_api_utils_test.cpp`, ported (see `src/lib.rs`): v31's `core_api` handlers are the Rust
//! server's routes (`ts_server::routes::handle`), driven with an `http_req` / `http_res` of the test's own.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use std::collections::BTreeMap;
use ts_server::routes::H;
use ts_v31_tests::*;
use ts_v31_tests::http_api::*;
use ts_v31_tests::handlers;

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
        let inc_exc = ts_server::routes::include_exclude(&c, &r, r.params.get("filter_by").map(String::as_str).unwrap_or(""), &*st.manager)?;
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
    let (method, parts) = req.route.clone().unwrap_or_else(|| ("GET".into(), vec!["collections".into(), ":collection".into(), "documents".into(), "search".into()]));
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let embedded: Vec<serde_json::Map<String, Value>> = req.embedded_params_vec.iter().map(|e| e.as_object().cloned().unwrap_or_default()).collect();
    ts_server::cache::key(&method, &parts, req.body.as_bytes(), &req.params, &embedded)
}

/// v31 `use_response_cache(params)`: the server's check.
fn use_response_cache(params: &BTreeMap<String, String>) -> bool {
    ts_server::cache::wanted(params)
}

/// The fixture's `setupCollection`: the `conversation_store` collection.
fn setup_collection(env: &Env) {
    let schema = parse(r#"{"name": "conversation_store", "fields": [
        {"name": "conversation_id", "type": "string"}, {"name": "role", "type": "string", "index": false},
        {"name": "message", "type": "string", "index": false}, {"name": "timestamp", "type": "int32", "sort": true}]}"#);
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
fn route_path<F: 'static, P: AsRef<[S]>, S: AsRef<str>>(method: &str, parts: P, handler: F, _async_req: bool, _async_res: bool) -> RoutePath {
    if let Some(h) = handler_route(&handler)
        && let Some(r) = ts_server::routes::table().into_iter().find(|r| r.handler == h)
    {
        return RoutePath { method: r.method.to_string(), parts: r.parts.iter().map(|p| p.to_string()).collect() };
    }
    RoutePath { method: method.to_string(), parts: parts.as_ref().iter().map(|p| p.as_ref().to_string()).collect() }
}

/// v31 `handle_authentication(params, embedded_params_vec, body, route, api_key)`: the server's check; the
/// embedded params (one per search) replace `embedded`.
fn handle_authentication(env: &Env, params: &mut BTreeMap<String, String>, embedded: &mut Vec<Value>, body: &str, route: &RoutePath, api_key: impl AsRef<str>) -> bool {
    let st = env.server();
    let parts: Vec<&str> = route.parts.iter().map(String::as_str).collect();
    let presets = st.manager.presets();
    let out = st.auth.handle_authentication(
        &ts_auth::AuthRequest { method: &route.method, route: &parts, params, body: body.as_bytes(), api_key: api_key.as_ref() },
        &*presets,
    );
    *embedded = out.embedded_params.into_iter().map(Value::Object).collect();
    out.authenticated
}

/// `handle_authentication(…, &api_key_prefix)`: also the key prefixes the access log shows.
fn handle_authentication_with_prefix(env: &Env, params: &mut BTreeMap<String, String>, embedded: &mut Vec<Value>, body: &str, route: &RoutePath, api_key: impl AsRef<str>, prefix: &mut String) -> bool {
    let st = env.server();
    let parts: Vec<&str> = route.parts.iter().map(String::as_str).collect();
    let presets = st.manager.presets();
    let out = st.auth.handle_authentication(
        &ts_auth::AuthRequest { method: &route.method, route: &parts, params, body: body.as_bytes(), api_key: api_key.as_ref() },
        &*presets,
    );
    *embedded = out.embedded_params.into_iter().map(Value::Object).collect();
    *prefix = out.api_key_prefix;
    out.authenticated
}

/// v31 `get_collections_for_auth`: the (collection, key) pairs, and an empty embedded object for each.
fn get_collections_for_auth(env: &Env, params: &BTreeMap<String, String>, body: impl AsRef<str>, route: &RoutePath, api_key: impl AsRef<str>, collections: &mut Vec<ts_auth::CollectionKey>, embedded: &mut Vec<Value>) {
    let st = env.server();
    let parts: Vec<&str> = route.parts.iter().map(String::as_str).collect();
    let presets = st.manager.presets();
    let found = ts_auth::collections_for_auth(
        &ts_auth::AuthRequest { method: &route.method, route: &parts, params, body: body.as_ref().as_bytes(), api_key: api_key.as_ref() },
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
    (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (b'a' + (x % 26) as u8) as char }).collect()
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
    params.iter().map(|(k, v)| format!("{}={}", ts_engine::manager::url_encode(k), ts_engine::manager::url_encode(v))).collect::<Vec<_>>().join("&")
}
