//! The 102 routes in v31's registration order (src/main/typesense_server.cpp) and their handlers.

use crate::http::{JSON, Req, TEXT, api_error, json, message, respond};
use crate::state::AppState;
use axum::body::Body;
use axum::http::Response;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use ts_engine::manager::SnapshotError;
use ts_engine::rule_sets::RuleSet as _;
use ts_engine::{ImportOptions, IndexOperation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum H {
    GetAnalyticsRules,
    GetAnalyticsRule,
    PostAnalyticsRules,
    PutAnalyticsRule,
    DeleteAnalyticsRule,
    PostAnalyticsEvent,
    PostAggregateEvents,
    GetConversationModels,
    GetConversationModel,
    PostConversationModel,
    PutConversationModel,
    DeleteConversationModel,
    PostPersonalizationModel,
    GetPersonalizationModels,
    GetPersonalizationModel,
    DeletePersonalizationModel,
    PutPersonalizationModel,
    GetNlModels,
    GetNlModel,
    PostNlModel,
    PutNlModel,
    DeleteNlModel,
    GetAnalyticsEvents,
    PostAnalyticsFlush,
    GetAnalyticsStatus,
    Proxy,
    ProxySse,
    ImportStemmingDictionary,
    GetStemmingDictionaries,
    GetStemmingDictionary,
    DeleteStemmingDictionary,
    GetRateLimits,
    GetActiveThrottles,
    GetLimitExceeds,
    GetRateLimit,
    PostRateLimit,
    PutRateLimit,
    DeleteRateLimit,
    DeleteThrottle,
    DeleteExceed,
    Search,
    MultiSearch,
    AddDocument,
    DeleteDocuments,
    ImportDocuments,
    ExportDocuments,
    FetchDocument,
    UpdateDocument,
    UpdateDocuments,
    DeleteDocument,
    CreateCollection,
    UpdateCollection,
    GetCollections,
    DropCollection,
    GetCollection,
    Debug,
    Metrics,
    Stats,
    HealthRusage,
    Status,
    Vote,
    ResetPeers,
    CompactDb,
    SchemaChanges,
    Config,
    GetAliases,
    GetAlias,
    UpsertAlias,
    DeleteAlias,
    GetPresets,
    GetPreset,
    UpsertPreset,
    DeletePreset,
    GetCurationSets,
    GetCurationSet,
    PutCurationSet,
    DeleteCurationSet,
    GetCurationItems,
    GetCurationItem,
    PutCurationItem,
    DeleteCurationItem,
    GetSynonymSets,
    GetSynonymSet,
    PutSynonymSet,
    DeleteSynonymSet,
    GetSynonymItems,
    GetSynonymItem,
    PutSynonymItem,
    DeleteSynonymItem,
    GetStopwords,
    GetStopword,
    UpsertStopword,
    DeleteStopword,
    ClearCache,
    Snapshot,
    Health,
    PostHealth,
    GetKeys,
    GetKey,
    CreateKey,
    DeleteKey,
    PatchKey,
}

pub struct Route {
    pub method: &'static str,
    pub parts: Vec<&'static str>,
    pub handler: H,
}

fn r(method: &'static str, path: &'static str, handler: H) -> Route {
    Route { method, parts: path.split('/').filter(|p| !p.is_empty()).collect(), handler }
}

/// The routes in priority order, indexed by (method, number of parts, first part): `find` compared every route in
/// turn (152 of them), twice a request.
pub struct RouteTable {
    routes: Vec<Route>,
    by_first: HashMap<(u8, usize), HashMap<&'static str, Vec<usize>>>,
    /// Routes whose first part is a parameter, by (method, number of parts).
    param_first: HashMap<(u8, usize), Vec<usize>>,
}

impl std::ops::Deref for RouteTable {
    type Target = [Route];
    fn deref(&self) -> &[Route] {
        &self.routes
    }
}

fn method_id(m: &str) -> u8 {
    match m {
        "GET" => 1,
        "POST" => 2,
        "PUT" => 3,
        "PATCH" => 4,
        "DELETE" => 5,
        _ => 0,
    }
}

impl RouteTable {
    fn new(routes: Vec<Route>) -> Self {
        let mut by_first: HashMap<(u8, usize), HashMap<&'static str, Vec<usize>>> = HashMap::new();
        let mut param_first: HashMap<(u8, usize), Vec<usize>> = HashMap::new();
        for (i, r) in routes.iter().enumerate() {
            let key = (method_id(r.method), r.parts.len());
            match r.parts.first() {
                Some(p) if p.starts_with(':') => param_first.entry(key).or_default().push(i),
                first => by_first.entry(key).or_default().entry(first.copied().unwrap_or("")).or_default().push(i),
            }
        }
        RouteTable { routes, by_first, param_first }
    }
}

pub fn table() -> RouteTable {
    use H::*;
    RouteTable::new(vec![
        r("GET", "/collections/:collection/documents/search", Search),
        r("POST", "/multi_search", MultiSearch),
        r("POST", "/collections/:collection/documents", AddDocument),
        r("DELETE", "/collections/:collection/documents", DeleteDocuments),
        r("POST", "/collections/:collection/documents/import", ImportDocuments),
        r("GET", "/collections/:collection/documents/export", ExportDocuments),
        r("GET", "/collections/:collection/documents/:id", FetchDocument),
        r("PATCH", "/collections/:collection/documents/:id", UpdateDocument),
        r("PATCH", "/collections/:collection/documents", UpdateDocuments),
        r("DELETE", "/collections/:collection/documents/:id", DeleteDocument),
        r("POST", "/collections", CreateCollection),
        r("PATCH", "/collections/:collection", UpdateCollection),
        r("GET", "/collections", GetCollections),
        r("DELETE", "/collections/:collection", DropCollection),
        r("GET", "/collections/:collection", GetCollection),
        r("GET", "/aliases", GetAliases),
        r("GET", "/aliases/:alias", GetAlias),
        r("PUT", "/aliases/:alias", UpsertAlias),
        r("DELETE", "/aliases/:alias", DeleteAlias),
        r("GET", "/keys", GetKeys),
        r("GET", "/keys/:id", GetKey),
        r("POST", "/keys", CreateKey),
        r("DELETE", "/keys/:id", DeleteKey),
        r("PATCH", "/keys/:id", PatchKey),
        r("GET", "/presets", GetPresets),
        r("GET", "/presets/:name", GetPreset),
        r("PUT", "/presets/:name", UpsertPreset),
        r("DELETE", "/presets/:name", DeletePreset),
        r("GET", "/stopwords", GetStopwords),
        r("GET", "/stopwords/:name", GetStopword),
        r("PUT", "/stopwords/:name", UpsertStopword),
        r("DELETE", "/stopwords/:name", DeleteStopword),
        r("GET", "/synonym_sets", GetSynonymSets),
        r("GET", "/synonym_sets/:name", GetSynonymSet),
        r("PUT", "/synonym_sets/:name", PutSynonymSet),
        r("DELETE", "/synonym_sets/:name", DeleteSynonymSet),
        r("GET", "/synonym_sets/:name/items", GetSynonymItems),
        r("GET", "/synonym_sets/:name/items/:id", GetSynonymItem),
        r("PUT", "/synonym_sets/:name/items/:id", PutSynonymItem),
        r("DELETE", "/synonym_sets/:name/items/:id", DeleteSynonymItem),
        r("GET", "/curation_sets", GetCurationSets),
        r("GET", "/curation_sets/:name", GetCurationSet),
        r("PUT", "/curation_sets/:name", PutCurationSet),
        r("DELETE", "/curation_sets/:name", DeleteCurationSet),
        r("GET", "/curation_sets/:name/items", GetCurationItems),
        r("GET", "/curation_sets/:name/items/:id", GetCurationItem),
        r("PUT", "/curation_sets/:name/items/:id", PutCurationItem),
        r("DELETE", "/curation_sets/:name/items/:id", DeleteCurationItem),
        r("GET", "/analytics/rules", GetAnalyticsRules),
        r("GET", "/analytics/rules/:name", GetAnalyticsRule),
        r("POST", "/analytics/rules", PostAnalyticsRules),
        r("PUT", "/analytics/rules/:name", PutAnalyticsRule),
        r("DELETE", "/analytics/rules/:name", DeleteAnalyticsRule),
        r("POST", "/analytics/events", PostAnalyticsEvent),
        r("POST", "/analytics/aggregate_events", PostAggregateEvents),
        r("GET", "/analytics/events", GetAnalyticsEvents),
        r("POST", "/analytics/flush", PostAnalyticsFlush),
        r("GET", "/analytics/status", GetAnalyticsStatus),
        r("POST", "/stemming/dictionaries/import", ImportStemmingDictionary),
        r("GET", "/stemming/dictionaries", GetStemmingDictionaries),
        r("GET", "/stemming/dictionaries/:id", GetStemmingDictionary),
        r("DELETE", "/stemming/dictionaries/:id", DeleteStemmingDictionary),
        r("GET", "/metrics.json", Metrics),
        r("GET", "/stats.json", Stats),
        r("GET", "/debug", Debug),
        r("GET", "/health", Health),
        r("GET", "/health_with_rusage", HealthRusage),
        r("POST", "/health", PostHealth),
        r("GET", "/status", Status),
        r("POST", "/operations/snapshot", Snapshot),
        r("POST", "/operations/vote", Vote),
        r("POST", "/operations/cache/clear", ClearCache),
        r("POST", "/operations/db/compact", CompactDb),
        r("POST", "/operations/reset_peers", ResetPeers),
        r("GET", "/operations/schema_changes", SchemaChanges),
        r("POST", "/conversations/models", PostConversationModel),
        r("GET", "/conversations/models", GetConversationModels),
        r("GET", "/conversations/models/:id", GetConversationModel),
        r("PUT", "/conversations/models/:id", PutConversationModel),
        r("DELETE", "/conversations/models/:id", DeleteConversationModel),
        r("POST", "/personalization/models", PostPersonalizationModel),
        r("GET", "/personalization/models", GetPersonalizationModels),
        r("GET", "/personalization/models/:id", GetPersonalizationModel),
        r("DELETE", "/personalization/models/:id", DeletePersonalizationModel),
        r("PUT", "/personalization/models/:id", PutPersonalizationModel),
        r("GET", "/limits", GetRateLimits),
        r("GET", "/limits/active", GetActiveThrottles),
        r("GET", "/limits/exceeds", GetLimitExceeds),
        r("GET", "/limits/:id", GetRateLimit),
        r("POST", "/limits", PostRateLimit),
        r("PUT", "/limits/:id", PutRateLimit),
        r("DELETE", "/limits/:id", DeleteRateLimit),
        r("DELETE", "/limits/active/:id", DeleteThrottle),
        r("DELETE", "/limits/exceeds/:id", DeleteExceed),
        r("POST", "/config", Config),
        r("POST", "/proxy", Proxy),
        r("POST", "/proxy_sse", ProxySse),
        r("POST", "/nl_search_models", PostNlModel),
        r("GET", "/nl_search_models", GetNlModels),
        r("GET", "/nl_search_models/:id", GetNlModel),
        r("PUT", "/nl_search_models/:id", PutNlModel),
        r("DELETE", "/nl_search_models/:id", DeleteNlModel),
    ])
}

/// v31 `HttpServer::find_route`: the first route, in registration order, with the same method and number of
/// parts whose literal parts match.
pub fn find<'a>(routes: &'a RouteTable, method: &str, parts: &[String]) -> Option<&'a Route> {
    let matches = |r: &Route| {
        r.method == method
            && r.parts.len() == parts.len()
            && r.parts.iter().zip(parts).all(|(rp, gp)| rp.starts_with(':') || *rp == gp.as_str())
    };
    let key = (method_id(method), parts.len());
    if key.0 == 0 {
        return routes.routes.iter().find(|r| matches(r));
    }
    let first = parts.first().map_or("", String::as_str);
    let a: &[usize] = routes.by_first.get(&key).and_then(|m| m.get(first)).map_or(&[], Vec::as_slice);
    let b: &[usize] = routes.param_first.get(&key).map_or(&[], Vec::as_slice);
    // Both lists ascend: merged, the first match in the table's order.
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let k = if j == b.len() || (i < a.len() && a[i] < b[j]) {
            i += 1;
            a[i - 1]
        } else {
            j += 1;
            b[j - 1]
        };
        if matches(&routes.routes[k]) {
            return Some(&routes.routes[k]);
        }
    }
    None
}

fn collection(st: &AppState, req: &Req) -> Option<Arc<ts_engine::Collection>> {
    st.manager.get(req.param("collection").unwrap_or(""))
}

fn collection_not_found() -> Response<Body> {
    message(404, "Collection not found")
}

/// The `/limits` routes (v31 core_api.cpp:2870-3013). A bad id is "Invalid ID" (v31 sends that message
/// JSON-encoded inside `message`, a deviation).
fn rate_limits(st: &AppState, h: H, req: &Req) -> Response<Body> {
    let limits = &st.ratelimits;
    let id = || -> Option<u32> {
        let v = req.param("id").unwrap_or("");
        ts_engine::cnum::is_uint32(v).then(|| ts_engine::cnum::atoll(v) as u32)
    };
    let invalid_id = || message(400, "Invalid ID");
    match h {
        H::GetRateLimits => json(200, &limits.get_all_rules_json()),
        H::GetActiveThrottles => json(200, &limits.get_throttled_entities_json()),
        H::GetLimitExceeds => json(200, &limits.get_exceeded_entities_json()),
        H::GetRateLimit => match id() {
            None => invalid_id(),
            Some(id) => reply(200, limits.find_rule_by_id(id)),
        },
        H::PostRateLimit => match ts_json::nl::parse(&req.body) {
            Err(_) => message(400, "Bad JSON."),
            Ok(v) => reply(200, limits.add_rule(&v)),
        },
        H::PutRateLimit => {
            let Some(id) = id() else { return invalid_id() };
            match ts_json::nl::parse(&req.body) {
                Err(_) => message(400, "Invalid JSON"),
                Ok(v) => reply(200, limits.edit_rule(id, &v)),
            }
        }
        H::DeleteRateLimit => {
            let Some(id) = id() else { return invalid_id() };
            if let Err(e) = limits.find_rule_by_id(id) {
                return api_error(&e);
            }
            limits.delete_rule_by_id(id);
            json(200, &json!({"id": id}))
        }
        H::DeleteThrottle | H::DeleteExceed => {
            let Some(id) = id() else { return invalid_id() };
            let deleted =
                if h == H::DeleteThrottle { limits.delete_ban_by_id(id) } else { limits.delete_throttle_by_id(id) };
            if deleted { json(200, &json!({"id": id})) } else { invalid_id() }
        }
        _ => message(500, "Internal error."),
    }
}

/// The `/analytics` routes (v31 core_api.cpp:3762-3953).
fn analytics(st: &AppState, h: H, req: &Req) -> Response<Body> {
    let am = st.manager.analytics();
    let exists = |name: &str| st.manager.get(name).is_some();
    let name = || req.param("name").filter(|n| !n.is_empty());
    let body = || ts_json::nl::parse(&req.body);
    match h {
        H::GetAnalyticsRules => json(200, &am.list_rules(req.param("rule_tag").unwrap_or(""))),
        H::GetAnalyticsRule => match name() {
            None => message(400, "Missing required parameter 'name'."),
            Some(n) => reply(200, am.get_rule(n)),
        },
        H::PostAnalyticsRules => match body() {
            Err(_) => message(400, "Bad JSON."),
            Ok(mut v) => reply(200, am.process_create_rule_request(&mut v, Some(&exists))),
        },
        H::PutAnalyticsRule => {
            let Some(n) = name() else { return message(400, "Missing required parameter 'name'.") };
            let Ok(mut v) = body() else { return message(400, "Bad JSON.") };
            let Some(o) = v.as_object_mut() else { return message(400, "Bad JSON.") };
            o.insert("name".into(), json!(n));
            match am.create_rule(&mut v, true, true, Some(&exists)) {
                Ok(r) => json(200, &r),
                Err(e) => message(400, &e.message),
            }
        }
        H::DeleteAnalyticsRule => match name() {
            None => message(400, "Missing required parameter 'name'."),
            Some(n) => reply(200, am.remove_rule(n)),
        },
        H::PostAnalyticsEvent => match body() {
            Err(_) => message(400, "Bad JSON."),
            Ok(v) => match am.add_external_event(&req.client_ip, &v) {
                Ok(()) => json(200, &json!({"ok": true})),
                Err(e) => api_error(&e),
            },
        },
        // v31 answers a failed write with `{"ok": false}` JSON-encoded inside `message` (a deviation).
        H::PostAggregateEvents => match body() {
            Err(_) => message(400, "Bad JSON."),
            Ok(v) if am.write_to_db(&v) => respond(200, JSON, r#"{"ok": true}"#),
            Ok(_) => respond(500, JSON, r#"{"ok": false}"#),
        },
        H::GetAnalyticsEvents => reply(200, am.events_request(req.param("user_id"), req.param("name"), req.param("n"))),
        H::PostAnalyticsFlush => {
            am.trigger_flush();
            respond(200, JSON, r#"{"ok": true}"#)
        }
        H::GetAnalyticsStatus => json(200, &am.status()),
        _ => message(500, "Internal error."),
    }
}

/// v31 `post_proxy` / `post_proxy_sse` (core_api.cpp:3187, 3508): the request checked, the ACL (400 "Bad
/// request."), then the upstream's answer as it is (status and body), or, for SSE, its body streamed.
fn proxy(st: &AppState, h: H, req: &Req) -> Response<Body> {
    let r = match ts_engine::http_proxy::parse_request(&req.body) {
        Ok(r) => r,
        Err(m) => return message(400, m),
    };
    if !st.proxy.is_allowed(&req.client_ip, &r.url) {
        return message(400, "Bad request.");
    }
    if h == H::Proxy {
        let res = st.proxy.send(r);
        return respond(res.status, JSON, res.body);
    }
    if r.method != "POST" {
        return respond(400, JSON, r#"{"message": "SSE only supports POST method."}"#);
    }
    match st.proxy.open_sse(&r, ts_engine::http_proxy::sse_timeout_ms()) {
        Err(res) => respond(res.status, JSON, res.body),
        Ok(upstream) => {
            let status = upstream.status().as_u16();
            let content_type =
                upstream.headers().get("content-type").and_then(|c| c.to_str().ok()).unwrap_or("").to_string();
            let (tx, rx) = tokio::sync::mpsc::channel::<Result<Vec<u8>, std::io::Error>>(16);
            std::thread::spawn(move || {
                use std::io::Read;
                let mut reader = upstream.into_body().into_with_config().limit(u64::MAX).reader();
                let mut buf = vec![0u8; 16 * 1024];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if tx.blocking_send(Ok(buf[..n].to_vec())).is_err() {
                                break;
                            }
                        }
                    }
                }
            });
            respond(status, &content_type, Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx)))
        }
    }
}

/// The stemming dictionary routes (v31 core_api.cpp:3064-3185).
fn stemming_dictionaries(st: &AppState, h: H, req: &Req) -> Response<Body> {
    let dicts = st.manager.stemming();
    let id = req.param("id").unwrap_or("").to_string();
    match h {
        H::ImportStemmingDictionary => {
            if req.param("id").is_none() {
                return message(400, "Parameter `id` must be provided while importing dictionary words.");
            }
            if let Some(b) = req.param("batch_size")
                && !ts_engine::cnum::is_uint32(b)
            {
                return message(400, "Parameter `batch_size` must be a positive integer.");
            }
            // v31 `StringUtils::split(body, lines, "\n")`: empty lines dropped, lines kept as sent.
            let body = req.body_str();
            let lines: Vec<String> = body.split('\n').filter(|l| !l.is_empty()).map(str::to_string).collect();
            match dicts.upsert(&id, &lines) {
                Ok(()) => respond(200, TEXT, lines.join("\n")),
                Err(e) => api_error(&e),
            }
        }
        H::GetStemmingDictionaries => json(200, &dicts.list()),
        H::GetStemmingDictionary => match dicts.get(&id) {
            Some(d) => respond(200, JSON, d),
            None => message(404, "Collection not found"),
        },
        H::DeleteStemmingDictionary => {
            // v31 answers 200 with the id whatever the delete did.
            let _ = dicts.delete(&id);
            json(200, &json!({"id": id}))
        }
        _ => message(500, "Internal error."),
    }
}

/// v31 `get_conversation_models`, `get_conversation_model`, `post_conversation_model`, `put_conversation_model`,
/// `del_conversation_model` (core_api.cpp): the model answered with its `api_key` masked. A new model's id is the
/// body's `id` when it is a string, else a UUID (http_server.cpp:626).
fn conversation_models(st: &AppState, h: H, req: &Req) -> Response<Body> {
    let cm = st.manager.conversations();
    let id = req.param("id").unwrap_or("");
    let masked = |status: u16, r: ts_schema::ApiResult<Value>| match r {
        Ok(mut m) => {
            ts_schema::collection::hide_credential(&mut m, "api_key");
            json(status, &m)
        }
        Err(e) => api_error(&e),
    };
    let body = || ts_json::nl::parse(&req.body).ok().filter(Value::is_object);
    match h {
        H::GetConversationModels => {
            let mut models = cm.get_all_models();
            for m in models.as_array_mut().into_iter().flatten() {
                ts_schema::collection::hide_credential(m, "api_key");
            }
            json(200, &models)
        }
        H::GetConversationModel => masked(200, cm.get_model(id)),
        H::PostConversationModel => {
            let Some(mut model) = body() else { return message(400, "Bad JSON.") };
            let new_id = match model.get("id").and_then(Value::as_str) {
                Some(id) => id.to_string(),
                None if !req.metadata.is_empty() => req.metadata.clone(),
                None => ts_engine::conversation::uuid4(),
            };
            masked(201, cm.add_model(&st.manager, &mut model, &new_id, true).map(|()| model))
        }
        H::PutConversationModel => match body() {
            None => message(400, "Bad JSON."),
            Some(patch) => masked(200, cm.update_model(&st.manager, id, &patch)),
        },
        H::DeleteConversationModel => masked(200, cm.delete_model(id)),
        _ => message(500, "Internal error."),
    }
}

/// v31 `hide_credential` over a natural-language search model's secrets (core_api.cpp:3604).
fn hide_nl_model_credentials(model: &mut Value) {
    for k in ["api_key", "access_token", "refresh_token", "client_id", "client_secret", "project_id"] {
        ts_schema::collection::hide_credential(model, k);
    }
    if let Some(sa) = model.get_mut("service_account").filter(|s| s.is_object()) {
        ts_schema::collection::hide_credential(sa, "private_key");
        ts_schema::collection::hide_credential(sa, "client_email");
    }
}

/// v31 (http_server.cpp:619): what the node receiving a write decides for it before it is replicated, so
/// every node stores the same: a new key's value, a new conversation or NL search model's id (the body's `id`
/// when it is a string, else a UUID).
pub fn write_metadata(h: H, body: &[u8]) -> String {
    match h {
        H::CreateKey => ts_auth::handlers::generate_key_value(),
        H::PostConversationModel | H::PostNlModel => match ts_json::nl::parse(body) {
            Ok(Value::Object(o)) => match o.get("id") {
                Some(Value::String(id)) => id.clone(),
                _ => ts_engine::conversation::uuid4(),
            },
            _ => ts_engine::conversation::uuid4(),
        },
        _ => String::new(),
    }
}

/// v31 `get_nl_search_models`, `get_nl_search_model`, `post_nl_search_model`, `put_nl_search_model`,
/// `delete_nl_search_model` (core_api.cpp:3595-3760): the model answered with its secrets masked. A new model's
/// id is the body's `id` when it is a string, else a UUID (http_server.cpp:637).
fn nl_models(st: &AppState, h: H, req: &Req) -> Response<Body> {
    let nl = st.manager.nl_search();
    let id = req.param("id").unwrap_or("");
    let masked = |status: u16, r: ts_schema::ApiResult<Value>| match r {
        Ok(mut m) => {
            hide_nl_model_credentials(&mut m);
            json(status, &m)
        }
        Err(e) => api_error(&e),
    };
    let body = || ts_json::nl::parse(&req.body).ok().filter(Value::is_object);
    match h {
        H::GetNlModels => {
            let mut models = nl.get_all_models();
            for m in models.as_array_mut().into_iter().flatten() {
                hide_nl_model_credentials(m);
            }
            json(200, &models)
        }
        H::GetNlModel => masked(200, nl.get_model(id)),
        H::PostNlModel => {
            let Some(mut model) = body() else { return message(400, "Bad JSON.") };
            let new_id = match model.get("id").and_then(Value::as_str) {
                Some(id) => id.to_string(),
                None => req.metadata.clone(),
            };
            masked(201, nl.add_model(&mut model, &new_id, true, false).map(|()| model))
        }
        H::PutNlModel => match body() {
            None => message(400, "Bad JSON."),
            Some(patch) => masked(200, nl.update_model(id, &patch)),
        },
        H::DeleteNlModel => masked(200, nl.delete_model(id)),
        _ => message(500, "Internal error."),
    }
}

/// v31 `post_personalization_model` … `put_personalization_model` (core_api.cpp:3386): the model's archive
/// is the request body (sent as `application/octet-stream`, as any binary write body must be), the rest are
/// query parameters; `model_path` is never answered.
fn personalization_models(st: &AppState, h: H, req: &Req) -> Response<Body> {
    let m = &st.manager;
    let id = req.param("id").unwrap_or("");
    let answer = |status: u16, r: ts_schema::ApiResult<Value>| match r {
        Ok(mut v) => {
            if let Some(o) = v.as_object_mut() {
                o.remove("model_path");
            }
            json(status, &v)
        }
        Err(e) => api_error(&e),
    };
    match h {
        H::PostPersonalizationModel => {
            let (Some(name), Some(type_)) = (req.param("name"), req.param("type")) else {
                return message(400, "Missing required parameters 'name' and 'type'.");
            };
            let mut model = json!({"name": name, "type": type_});
            if req.param("id").is_some() {
                model["id"] = json!(id);
            }
            answer(201, m.add_personalization_model(&mut model, id, true, &req.body))
        }
        H::GetPersonalizationModels => {
            let mut models = m.personalization().get_all_models();
            for v in models.as_array_mut().into_iter().flatten() {
                if let Some(o) = v.as_object_mut() {
                    o.remove("model_path");
                }
            }
            json(200, &models)
        }
        H::GetPersonalizationModel => answer(200, m.personalization().get_model(id)),
        H::DeletePersonalizationModel => answer(200, m.delete_personalization_model(id)),
        H::PutPersonalizationModel => {
            let mut patch = serde_json::Map::new();
            for k in ["name", "collection", "type"] {
                if let Some(v) = req.param(k).filter(|v| !v.is_empty()) {
                    patch.insert(k.into(), json!(v));
                }
            }
            if req.param("id").is_none() {
                return message(400, "Missing required parameter 'id'.");
            }
            answer(200, m.update_personalization_model(id, &Value::Object(patch), &req.body))
        }
        _ => message(500, "Internal error."),
    }
}

thread_local! {
    /// When set (by the ported v31 tests), the params a search leaves behind: v31's handlers change
    /// `req->params` in place (embedded params and presets applied; a multi_search's last search).
    pub static PARAMS_OUT: std::cell::RefCell<Option<std::collections::BTreeMap<String, String>>> = const { std::cell::RefCell::new(None) };
}

fn record_params(p: &std::collections::BTreeMap<String, String>) {
    PARAMS_OUT.with(|c| {
        if let Some(slot) = c.borrow_mut().as_mut() {
            slot.clone_from(p);
        }
    });
}

/// The handlers that read only memory under short locks (no store, no search, no call out): answered on the
/// connection's own thread instead of the blocking pool, whose hand-off was most of such a request's time.
/// `clustered`: a cluster's `/status` asks the raft node, which can wait.
pub fn runs_inline(h: H, clustered: bool) -> bool {
    matches!(
        h,
        H::Health
            | H::PostHealth
            | H::HealthRusage
            | H::Debug
            | H::Stats
            | H::Config
            | H::ClearCache
            | H::GetAliases
            | H::GetAlias
            | H::GetPresets
            | H::GetPreset
            | H::GetStopwords
            | H::GetStopword
            | H::GetKeys
            | H::GetKey
            | H::GetRateLimits
            | H::GetRateLimit
            | H::GetActiveThrottles
            | H::GetLimitExceeds
            | H::GetAnalyticsRules
            | H::GetAnalyticsRule
            | H::GetAnalyticsStatus
            | H::GetSynonymSets
            | H::GetSynonymSet
            | H::GetSynonymItems
            | H::GetSynonymItem
            | H::GetCurationSets
            | H::GetCurationSet
            | H::GetCurationItems
            | H::GetCurationItem
            | H::GetConversationModels
            | H::GetConversationModel
            | H::GetNlModels
            | H::GetNlModel
            | H::GetPersonalizationModels
            | H::GetPersonalizationModel
            | H::GetStemmingDictionaries
            | H::GetCollections
            | H::GetCollection
    ) || (h == H::Status && !clustered)
}

pub fn handle(st: &AppState, h: H, req: Req) -> Response<Body> {
    match h {
        H::GetAnalyticsRules
        | H::GetAnalyticsRule
        | H::PostAnalyticsRules
        | H::PutAnalyticsRule
        | H::DeleteAnalyticsRule
        | H::PostAnalyticsEvent
        | H::PostAggregateEvents
        | H::GetAnalyticsEvents
        | H::PostAnalyticsFlush
        | H::GetAnalyticsStatus => analytics(st, h, &req),
        H::Proxy | H::ProxySse => proxy(st, h, &req),
        H::GetNlModels | H::GetNlModel | H::PostNlModel | H::PutNlModel | H::DeleteNlModel => nl_models(st, h, &req),
        H::PostPersonalizationModel
        | H::GetPersonalizationModels
        | H::GetPersonalizationModel
        | H::DeletePersonalizationModel
        | H::PutPersonalizationModel => personalization_models(st, h, &req),
        H::GetConversationModels
        | H::GetConversationModel
        | H::PostConversationModel
        | H::PutConversationModel
        | H::DeleteConversationModel => conversation_models(st, h, &req),
        H::ImportStemmingDictionary
        | H::GetStemmingDictionaries
        | H::GetStemmingDictionary
        | H::DeleteStemmingDictionary => stemming_dictionaries(st, h, &req),
        H::GetRateLimits
        | H::GetActiveThrottles
        | H::GetLimitExceeds
        | H::GetRateLimit
        | H::PostRateLimit
        | H::PutRateLimit
        | H::DeleteRateLimit
        | H::DeleteThrottle
        | H::DeleteExceed => rate_limits(st, h, &req),
        // v31 `get_health` / `post_health`: 503 while loading or after SIGHUP; GET also names a resource past its limit.
        H::Health | H::PostHealth => {
            let alive = st.is_alive();
            let mut body = json!({"ok": alive});
            if h == H::Health
                && let Some(r) = st.resource_error()
            {
                body["resource_error"] = json!(r);
            }
            respond(if alive { 200 } else { 503 }, JSON, ts_json::to_string(&body))
        }
        // v31 `get_debug`: braft's state number (a node alone is its own leader).
        H::Debug => {
            let state = st.cluster.get().map_or_else(|| u64::from(!st.clustered), |c| c.node_state());
            json(200, &json!({"state": state, "version": st.version}))
        }
        H::ClearCache => {
            // v31 `post_clear_cache`.
            st.cache.clear();
            json(200, &json!({"success": true}))
        }
        H::Snapshot => {
            // v31 `post_snapshot`: an empty `snapshot_path` is none. In a cluster the raft snapshot comes first;
            // with a path, the snapshot goes there as braft lays it out (`crate::snapshot::external`).
            if let Some(c) = st.cluster.get()
                && let Err(e) = tokio::runtime::Handle::current().block_on(c.snapshot_now())
            {
                return json(500, &json!({"success": false, "error": e}));
            }
            let target = req.param("snapshot_path").filter(|p| !p.is_empty()).map(std::path::Path::new);
            let r = match target {
                Some(path) => crate::snapshot::external(st, path),
                None => st.manager.snapshot_on_demand(None),
            };
            match r {
                Ok(()) => json(201, &json!({"success": true})),
                Err(SnapshotError::InProgress) => message(409, "Another snapshot is in progress."),
                Err(SnapshotError::BadPath(m)) => message(400, &m),
                Err(SnapshotError::Failed(e)) => json(500, &json!({"success": false, "error": e})),
            }
        }
        // v31 `get_stats_json` (core_api.cpp:588).
        H::Stats => {
            let mut r = st.stats.get();
            r.insert(
                "pending_write_batches".into(),
                json!(st.queued_writes.load(std::sync::atomic::Ordering::Relaxed).max(0)),
            );
            respond(200, JSON, ts_json::to_string_pretty(&Value::Object(r), 2))
        }
        // v31 `get_status` (raft_server.cpp:1235) on one node, always its own leader. Deviation: no raft log,
        // so the indexes count the write requests applied since the start.
        H::Status if st.clustered => match st.cluster.get() {
            Some(c) => json(200, &c.status()),
            None => json(200, &json!({"state": "NOT_READY", "committed_index": 0, "queued_writes": 0})),
        },
        H::Status => {
            use std::sync::atomic::Ordering::Relaxed;
            let queued = st.queued_writes.load(Relaxed).max(0);
            let body = if st.ready.load(std::sync::atomic::Ordering::Acquire) {
                let n = st.applied_writes.load(Relaxed);
                json!({"state": "LEADER", "last_index": n, "committed_index": n, "known_applied_index": n, "applying_index": 0, "queued_writes": queued})
            } else {
                json!({"state": "NOT_READY", "committed_index": 0, "queued_writes": 0})
            };
            json(200, &body)
        }
        // v31 `get_health_with_resource_usage` (core_api.cpp:497).
        H::HealthRusage => {
            let mut alive = st.is_alive();
            let mut body = json!({});
            if let Some(r) = st.resource_error() {
                body["resource_error"] = json!(r);
            }
            if let Some(t) = req.param("cpu_threshold").and_then(|v| v.parse::<f32>().ok())
                && let Some(cpu) = crate::metrics::cpu_active_now()
            {
                alive = alive && cpu < t;
            }
            if let Some(t) = req.param("pending_write_batches_threshold").and_then(|v| v.parse::<u32>().ok()) {
                alive = alive && st.queued_writes.load(std::sync::atomic::Ordering::Relaxed) <= i64::from(t);
            }
            body["ok"] = json!(alive);
            respond(if alive { 200 } else { 503 }, JSON, ts_json::to_string(&body))
        }
        // v31 `post_vote` / `post_reset_peers`. A node alone is its own leader (braft refuses a vote from a
        // leader) and its peers are itself.
        H::Vote => {
            let ok = st.cluster.get().is_some_and(ts_cluster::Cluster::trigger_vote);
            json(200, &json!({"success": ok}))
        }
        H::ResetPeers => {
            let ok = match st.cluster.get() {
                Some(c) => tokio::runtime::Handle::current().block_on(c.reset_peers()),
                None => !st.clustered,
            };
            json(200, &json!({"success": ok}))
        }
        // v31 `post_compact_db` (core_api.cpp:2625).
        H::CompactDb => {
            st.manager.store().compact_all();
            json(200, &json!({"success": true}))
        }
        // v31 `get_schema_changes`. Deviation: with no collection v31 answers 200 `null` (it sets the error,
        // then overwrites it with the empty result); here the 400 it meant.
        H::SchemaChanges => reply(200, st.manager.alter_status()),
        H::Config => post_config(st, &req),
        // v31 `get_curation_sets` … `del_curation_set_item` (core_api.cpp:4144).
        H::GetCurationSets => json(200, &st.manager.curation_sets().all_json()),
        H::GetCurationSet => match st.manager.curation_sets().get(req.param("name").unwrap_or("")) {
            Ok(s) => crate::http::respond(200, crate::http::JSON, s.view_text().to_string()),
            Err(e) => api_error(&e),
        },
        H::DeleteCurationSet => {
            let name = req.param("name").unwrap_or("");
            match st.manager.curation_sets().remove_index(name) {
                Ok(()) => json(200, &json!({ "name": name })),
                Err(e) => api_error(&e),
            }
        }
        H::PutCurationSet => {
            let Some(mut body) = json_object(&req.body) else { return message(400, "Bad JSON.") };
            let name = req.param("name").unwrap_or("").to_string();
            if name.is_empty() {
                return message(400, "Name parameter is required.");
            }
            body["name"] = json!(name);
            if let Err(e) = ts_engine::curation::CurationSets::validate(&body) {
                return api_error(&e);
            }
            match st.manager.curation_sets().upsert_set(&name, &body["items"]) {
                Ok(v) => json(200, &v),
                Err(e) => api_error(&e),
            }
        }
        H::GetCurationItems => {
            let (offset, limit) = match offset_limit(&req) {
                Ok(v) => v,
                Err(m) => return message(400, &m),
            };
            match st.manager.curation_sets().list_items(req.param("name").unwrap_or(""), limit, offset) {
                Ok(v) => json(200, &v),
                Err(e) => api_error(&e),
            }
        }
        H::GetCurationItem => {
            match st.manager.curation_sets().get_item(req.param("name").unwrap_or(""), req.param("id").unwrap_or("")) {
                Ok(v) => json(200, &v),
                Err(e) => api_error(&e),
            }
        }
        H::PutCurationItem => {
            let Some(mut body) = json_object(&req.body) else { return message(400, "Bad JSON.") };
            let (name, id) = (req.param("name").unwrap_or(""), req.param("id").unwrap_or(""));
            body["id"] = json!(id);
            if let Err(e) = st.manager.curation_sets().upsert_item(name, &body) {
                return api_error(&e);
            }
            match st.manager.curation_sets().get_item(name, id) {
                Ok(v) => json(200, &v),
                Err(e) => api_error(&e),
            }
        }
        H::DeleteCurationItem => {
            let id = req.param("id").unwrap_or("");
            match st.manager.curation_sets().delete_item(req.param("name").unwrap_or(""), id) {
                Ok(()) => json(200, &json!({ "id": id })),
                Err(e) => api_error(&e),
            }
        }
        // v31 `get_synonym_sets` … `del_synonym_set_item` (core_api.cpp:3955).
        H::GetSynonymSets => json(200, &st.manager.synonym_sets().all_json()),
        H::GetSynonymSet => match st.manager.synonym_sets().get(req.param("name").unwrap_or("")) {
            Ok(s) => json(200, &s.to_view_json()),
            Err(e) => api_error(&e),
        },
        H::DeleteSynonymSet => {
            let name = req.param("name").unwrap_or("");
            match st.manager.synonym_sets().remove_index(name) {
                Ok(()) => json(200, &json!({ "name": name })),
                Err(e) => api_error(&e),
            }
        }
        H::PutSynonymSet => {
            let Some(mut body) = json_object(&req.body) else { return message(400, "Bad JSON.") };
            let name = req.param("name").unwrap_or("").to_string();
            if name.is_empty() {
                return message(400, "Name parameter is required.");
            }
            body["name"] = json!(name);
            if let Err(e) = ts_engine::synonyms::SynonymSets::validate(&body) {
                return api_error(&e);
            }
            match st.manager.synonym_sets().upsert_set(&name, &body["items"]) {
                Ok(v) => json(200, &v),
                Err(e) => api_error(&e),
            }
        }
        H::GetSynonymItems => {
            let (offset, limit) = match offset_limit(&req) {
                Ok(v) => v,
                Err(m) => return message(400, &m),
            };
            match st.manager.synonym_sets().list_items(req.param("name").unwrap_or(""), limit, offset) {
                Ok(v) => json(200, &v),
                Err(e) => api_error(&e),
            }
        }
        H::GetSynonymItem => {
            match st.manager.synonym_sets().get_item(req.param("name").unwrap_or(""), req.param("id").unwrap_or("")) {
                Ok(v) => json(200, &v),
                Err(e) => api_error(&e),
            }
        }
        H::PutSynonymItem => {
            let Some(mut body) = json_object(&req.body) else { return message(400, "Bad JSON.") };
            body["id"] = json!(req.param("id").unwrap_or(""));
            match st.manager.synonym_sets().upsert_item(req.param("name").unwrap_or(""), &body) {
                Ok(()) => json(200, &body),
                Err(e) => api_error(&e),
            }
        }
        H::DeleteSynonymItem => {
            let id = req.param("id").unwrap_or("");
            match st.manager.synonym_sets().delete_item(req.param("name").unwrap_or(""), id) {
                Ok(()) => json(200, &json!({ "id": id })),
                Err(e) => api_error(&e),
            }
        }
        // v31 `get_stopwords` … `del_stopword` (core_api.cpp:2791).
        H::GetStopwords => {
            let sets: Vec<Value> =
                st.manager.stopword_sets().iter().map(ts_engine::stopwords::StopwordSet::to_json).collect();
            json(200, &json!({ "stopwords": sets }))
        }
        H::GetStopword => match st.manager.stopword_set(req.param("name").unwrap_or("")) {
            Ok(s) => json(200, &json!({ "stopwords": s.to_json() })),
            Err(e) => api_error(&e),
        },
        H::UpsertStopword => {
            let Ok(mut body) = ts_json::nl::parse(&req.body) else {
                return message(400, "Bad JSON.");
            };
            let name = req.param("name").unwrap_or("").to_string();
            match st.manager.upsert_stopword_set(&name, &body) {
                Ok(()) => {
                    body["id"] = json!(name);
                    json(200, &body)
                }
                Err(e) => api_error(&e),
            }
        }
        H::DeleteStopword => {
            let name = req.param("name").unwrap_or("");
            match st.manager.delete_stopword_set(name) {
                Ok(()) => json(200, &json!({ "id": name })),
                Err(e) => api_error(&e),
            }
        }
        // v31 `get_aliases` … `del_alias` (core_api.cpp:2265).
        H::GetAliases => {
            let aliases: Vec<Value> =
                st.manager.symlinks().into_iter().map(|(n, c)| json!({"name": n, "collection_name": c})).collect();
            json(200, &json!({ "aliases": aliases }))
        }
        H::GetAlias => {
            let name = req.param("alias").unwrap_or("");
            match st.manager.resolve_symlink(name) {
                Some(c) => json(200, &json!({"name": name, "collection_name": c})),
                None => message(404, "Collection not found"),
            }
        }
        H::UpsertAlias => {
            let Ok(mut body) = ts_json::nl::parse(&req.body) else {
                return message(400, "Bad JSON.");
            };
            let Some(target) = body.get("collection_name") else {
                return message(400, "Parameter `collection_name` is required.");
            };
            // Deviation: v31 throws on a non-string value (nlohmann type error) instead of answering.
            let Some(target) = target.as_str().map(str::to_string) else {
                return message(400, "Parameter `collection_name` must be a string.");
            };
            let name = req.param("alias").unwrap_or("").to_string();
            match st.manager.upsert_symlink(&name, &target) {
                Ok(()) => {
                    body["name"] = json!(name);
                    json(200, &body)
                }
                // v31 `put_upsert_alias` (core_api.cpp:2321): every failure is a 500.
                Err(e) => message(500, &e.message),
            }
        }
        H::DeleteAlias => {
            let name = req.param("alias").unwrap_or("");
            match st.manager.delete_symlink(name) {
                Ok(c) => json(200, &json!({"name": name, "collection_name": c})),
                Err(e) => api_error(&e),
            }
        }
        // v31 `get_presets` … `del_preset` (core_api.cpp:2696).
        H::GetPresets => {
            let presets: Vec<Value> =
                st.manager.presets().iter().map(|(n, v)| json!({"name": n, "value": v})).collect();
            json(200, &json!({ "presets": presets }))
        }
        H::GetPreset => {
            let name = req.param("name").unwrap_or("");
            match st.manager.presets().get(name) {
                Some(v) => json(200, &json!({"name": name, "value": v})),
                None => message(404, "Not found."),
            }
        }
        H::UpsertPreset => {
            let Ok(mut body) = ts_json::nl::parse(&req.body) else {
                return message(400, "Bad JSON.");
            };
            let Some(value) = body.get("value").cloned() else {
                return message(400, "Parameter `value` is required.");
            };
            let name = req.param("name").unwrap_or("").to_string();
            match st.manager.upsert_preset(&name, value) {
                Ok(()) => {
                    body["name"] = json!(name);
                    json(200, &body)
                }
                Err(e) => api_error(&e),
            }
        }
        H::DeletePreset => {
            let name = req.param("name").unwrap_or("");
            match st.manager.delete_preset(name) {
                Ok(v) => json(200, &json!({"name": name, "value": v})),
                Err(e) => api_error(&e),
            }
        }
        H::Metrics => respond(200, JSON, crate::metrics::to_pretty_json(&crate::metrics::collect(&st.state_dir))),
        H::GetCollections => get_collections(st, &req),
        H::CreateCollection => {
            let Ok(v) = ts_json::nl::parse(&req.body) else {
                return message(400, "Bad JSON.");
            };
            // v31 `post_create_collection` (core_api.cpp:331): `src_name` clones a collection.
            let r = match req.param("src_name") {
                Some(src) => st.manager.clone_collection(src, &v, req.params.contains_key("copy_documents")),
                None => st.manager.create(v),
            };
            match r {
                Ok(c) => json(201, &c.summary_json()),
                Err(e) => api_error(&e),
            }
        }
        H::GetCollection => match collection(st, &req) {
            Some(c) => json(200, &c.summary_json()),
            None => collection_not_found(),
        },
        H::DropCollection => {
            // v31 `del_drop_collection` drops the collection's cached schema prompts first (core_api.cpp:461).
            let name = req.param("collection").unwrap_or("");
            st.manager.nl_search().clear_schema_prompt(name);
            match st.manager.drop_collection(name) {
                Ok(v) => json(200, &v),
                Err(e) => api_error(&e),
            }
        }
        H::ImportDocuments => import_documents(st, &req),
        H::AddDocument => add_document(st, &req),
        H::FetchDocument => fetch_document(st, &req),
        H::DeleteDocument => delete_document(st, &req),
        H::UpdateDocument => update_document(st, &req),
        H::ExportDocuments => unreachable!("export streams; handled in main"),
        H::DeleteDocuments => delete_documents(st, &req),
        H::GetKeys => reply(200, ts_auth::handlers::get_keys(&st.auth)),
        H::GetKey => reply(200, ts_auth::handlers::get_key(&st.auth, req.param("id").unwrap_or(""))),
        H::CreateKey => {
            let generated =
                if req.metadata.is_empty() { ts_auth::handlers::generate_key_value() } else { req.metadata.clone() };
            reply(201, ts_auth::handlers::post_create_key(&st.auth, &req.body, &generated))
        }
        H::DeleteKey => reply(200, ts_auth::handlers::del_key(&st.auth, req.param("id").unwrap_or(""))),
        H::PatchKey => reply(200, ts_auth::handlers::patch_key(&st.auth, req.param("id").unwrap_or(""), &req.body)),
        H::Search => {
            // v31 `get_search` reads `req->params["q"]`, which inserts an empty `q` (core_api.cpp:687).
            let mut p = req.params.clone();
            p.entry("q".to_string()).or_default();
            let embedded = req.embedded_params.first().cloned().unwrap_or_default();
            let raw_query = p.get("q").cloned().unwrap_or_default();
            // v31 (core_api.cpp:684): a conversation's model and, continuing one, the standalone question.
            let ask = match crate::conversation::prepare(&st.manager, &mut p) {
                Ok(a) => a,
                Err(e) => return api_error(&e),
            };
            // v31 (core_api.cpp:755): a natural-language query becomes the model's params first.
            let ttl = nl_prompt_ttl(&p);
            let nl_ms =
                st.manager.nl_search().process_nl_query_and_augment_params(&st.manager, &mut p, ttl).unwrap_or(0);
            // Only written: a big facet or a hit's document may come as JSON text (`SearchArgs::written_only`); a conversation reads it.
            if ask.is_none() {
                p.insert(ts_query::params::WRITTEN_ONLY.to_string(), "true".to_string());
            }
            let r = run_search(st, &mut p, &embedded);
            p.remove(ts_query::params::WRITTEN_ONLY);
            record_params(&p);
            match r {
                Ok(v) if ask.is_some() => {
                    crate::conversation::answer_search(&st.manager, ask.expect("checked"), p, raw_query, v, nl_ms)
                }
                Ok(mut v) => {
                    ts_engine::nl_search::NlSearch::add_nl_query_data_to_results(&mut v, &p, nl_ms, false);
                    crate::http::json_owned(200, v)
                }
                Err(e) => {
                    let mut body = json!({});
                    ts_engine::nl_search::NlSearch::add_nl_query_data_to_results(&mut body, &p, nl_ms, true);
                    if body.as_object().is_some_and(serde_json::Map::is_empty) {
                        return api_error(&e);
                    }
                    body["message"] = json!(e.message);
                    json(e.code, &body)
                }
            }
        }
        H::MultiSearch => multi_search(st, &req),
        H::UpdateDocuments => update_documents(st, &req),
        // v31 `patch_update_collection` (core_api.cpp:357).
        H::UpdateCollection => {
            let Ok(mut body) = ts_json::nl::parse(&req.body) else {
                return message(400, "Bad JSON.");
            };
            let empty = match &body {
                Value::Null => true,
                Value::Object(o) => o.is_empty(),
                Value::Array(a) => a.is_empty(),
                _ => false,
            };
            if empty {
                return message(400, "Alter payload is empty.");
            }
            const ALLOWED: [&str; 4] = ["metadata", "fields", "synonym_sets", "curation_sets"];
            let only_allowed = body.as_object().is_some_and(|o| o.keys().all(|k| ALLOWED.contains(&k.as_str())));
            if !only_allowed {
                return message(400, "Only `fields`, `metadata` and `synonym_sets` can be updated at the moment.");
            }
            let Some(c) = collection(st, &req) else {
                return collection_not_found();
            };
            let name = c.name();
            if let Some(metadata) = body.get("metadata").cloned() {
                if !metadata.is_object() {
                    return message(400, "The `metadata` value should be an object.");
                }
                if let Err(e) = st.manager.update_collection_metadata(&name, metadata) {
                    return api_error(&e);
                }
            }
            for (key, what) in [("synonym_sets", "synonym"), ("curation_sets", "curation")] {
                let Some(v) = body.get(key) else { continue };
                let Some(list) = v.as_array() else {
                    return message(400, &format!("The `{key}` value should be an array."));
                };
                let sets: Vec<String> = list.iter().filter_map(Value::as_str).map(str::to_string).collect();
                let r = if what == "synonym" {
                    st.manager.update_collection_synonym_sets(&name, sets, true)
                } else {
                    st.manager.update_collection_curation_sets(&name, sets, true)
                };
                if let Err(e) = r {
                    return api_error(&e);
                }
            }
            if let Some(fields) = body.get("fields").cloned() {
                let mut payload = json!({"fields": fields});
                if let Err(e) = st.manager.alter_collection(&name, &mut payload) {
                    return api_error(&e);
                }
                body["fields"] = payload["fields"].take();
                st.manager.nl_search().clear_schema_prompt(&name);
            }
            json(200, &body)
        }
    }
}

/// `nl_query_prompt_cache_ttl` (core_api.cpp:755): seconds as a `uint64`, else a day.
fn nl_prompt_ttl(p: &std::collections::BTreeMap<String, String>) -> u64 {
    p.get("nl_query_prompt_cache_ttl")
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|v| v.parse().ok())
        .unwrap_or(ts_engine::nl_search::DEFAULT_SCHEMA_PROMPT_TTL_SEC)
}

/// v31 `CollectionManager::do_search`, timed for `/stats.json`. The params are left as the search saw them (the
/// scoped key's and the preset's applied), as v31's `req_params` are.
fn run_search(
    st: &AppState,
    p: &mut std::collections::BTreeMap<String, String>,
    embedded: &serde_json::Map<String, Value>,
) -> ts_schema::ApiResult<Value> {
    let started = std::time::Instant::now();
    let r = st.manager.do_search_in_place(p, embedded);
    // v31 `update_app_metrics` (collection_manager.cpp:3353): every search, failed ones included.
    if r.as_ref().is_ok() || r.as_ref().is_err_and(|e| e.code != 404 || e.message != "Collection not found") {
        st.stats.search(started.elapsed().as_millis() as u64);
    }
    r
}

/// v31 `post_multi_search` (core_api.cpp:934), conversations aside.
/// One search's result into a multi-search's `results` (v31 core_api.cpp:1177): the result with its
/// natural-language query data, and the conversation's common query as its `q`; a failed search as its `code` and
/// `error`, except a 408, which ends the whole multi-search (the error comes back).
fn push_search_result(
    results: &mut Vec<Value>,
    r: ts_schema::ApiResult<Value>,
    p: &std::collections::BTreeMap<String, String>,
    nl_ms: u64,
    common_query: Option<&str>,
) -> ts_schema::ApiResult<()> {
    match r {
        Ok(mut v) => {
            if let Some(q) = common_query {
                v["request_params"]["q"] = json!(q);
            }
            ts_engine::nl_search::NlSearch::add_nl_query_data_to_results(&mut v, p, nl_ms, false);
            results.push(v);
        }
        Err(e) if e.code == 408 => return Err(e),
        Err(e) => {
            let mut r = json!({"code": e.code, "error": e.message});
            ts_engine::nl_search::NlSearch::add_nl_query_data_to_results(&mut r, p, nl_ms, true);
            results.push(r);
        }
    }
    Ok(())
}

fn multi_search(st: &AppState, req: &Req) -> Response<Body> {
    use ts_query::params::{check_multi_search_request, merge_multi_search_params};
    let preset = req.param("preset").and_then(|n| st.manager.presets().get(n).cloned());
    let body: Value = match preset {
        Some(preset) => preset,
        None => match ts_json::nl::parse(&req.body) {
            Ok(v) => v,
            Err(_) => return message(400, "Bad JSON."),
        },
    };
    let empty = serde_json::Map::new();
    let first = req.embedded_params.first().unwrap_or(&empty);
    let searches = match check_multi_search_request(&req.params, first, &body) {
        Ok(s) => s.clone(),
        Err(e) => return api_error(&e),
    };
    // v31 checks the rate limits once more per search, before running any (core_api.cpp:1056).
    for _ in &searches {
        if st.ratelimits.is_rate_limited(&req.api_key, &req.client_ip) {
            return message(429, "Rate limit exceeded or blocked");
        }
    }
    // v31 (core_api.cpp:1080): with `conversation`, a common `q`, the model, the conversation so far.
    let mut url_params = req.params.clone();
    let conversation = match crate::conversation::prepare_multi(&st.manager, &mut url_params) {
        Ok(c) => c,
        Err(e) => return api_error(&e),
    };
    // v31 reads `union` and `remove_duplicates` only when they are booleans (core_api.cpp:1066).
    if body.get("union").and_then(Value::as_bool) == Some(true) {
        let remove_duplicates = body.get("remove_duplicates").and_then(Value::as_bool).unwrap_or(true);
        let started = std::time::Instant::now();
        let r = ts_engine::union::do_union(
            &st.manager,
            &mut url_params.clone(),
            &req.embedded_params,
            &searches,
            remove_duplicates,
        );
        // v31 `update_app_metrics` once for the union (collection_manager.cpp:3672) when its searches ran.
        if r.as_ref().is_err() || r.as_ref().is_ok_and(|(_, ran)| *ran) {
            st.stats.search(started.elapsed().as_millis() as u64);
        }
        return match (r, conversation) {
            (Ok((v, _)), Some((ask, common_query))) => {
                crate::conversation::answer_multi(&st.manager, ask, common_query, url_params, v, true)
            }
            (r, _) => reply(200, r.map(|(v, _)| v)),
        };
    }
    let mut results = Vec::with_capacity(searches.len());
    // Several searches without a conversation, every one's parameters valid: they run side by side (each prepared
    // first, in order, its natural-language query included), and their results are taken in order as one at a time
    // gives them (the first timeout answers the request). 20 searches took 20 times one on one core. A
    // search whose parameters fail keeps v31's order (the searches before it run, then the error answers).
    let merged: Option<Vec<std::collections::BTreeMap<String, String>>> =
        searches.iter().map(|s| merge_multi_search_params(&url_params, s, false).ok()).collect();
    if let (Some(merged), None, true) = (merged, &conversation, searches.len() > 1) {
        use rayon::prelude::*;
        let prepared: Vec<(std::collections::BTreeMap<String, String>, u64)> = merged
            .into_iter()
            .map(|mut p| {
                let ttl = nl_prompt_ttl(&p);
                let nl_ms =
                    st.manager.nl_search().process_nl_query_and_augment_params(&st.manager, &mut p, ttl).unwrap_or(0);
                (p, nl_ms)
            })
            .collect();
        let ran: Vec<(std::collections::BTreeMap<String, String>, u64, ts_schema::ApiResult<Value>)> = prepared
            .into_par_iter()
            .enumerate()
            .map(|(i, (mut p, nl_ms))| {
                let embedded = req.embedded_params.get(i).unwrap_or(&empty);
                // Only written: a big facet or a hit's document may come as JSON text (`SearchArgs::written_only`).
                p.insert(ts_query::params::WRITTEN_ONLY.to_string(), "true".to_string());
                let r = run_search(st, &mut p, embedded);
                p.remove(ts_query::params::WRITTEN_ONLY);
                (p, nl_ms, r)
            })
            .collect();
        for (p, nl_ms, r) in ran {
            record_params(&p);
            if let Err(e) = push_search_result(&mut results, r, &p, nl_ms, None) {
                return api_error(&e);
            }
        }
        let response = Value::Object(serde_json::Map::from_iter([("results".to_string(), Value::Array(results))]));
        return crate::http::json_owned(200, response);
    }
    for (i, search) in searches.iter().enumerate() {
        let mut p = match merge_multi_search_params(&url_params, search, false) {
            Ok(p) => p,
            Err(e) => return api_error(&e),
        };
        let embedded = req.embedded_params.get(i).unwrap_or(&empty);
        // v31 (core_api.cpp:1177): each search's natural-language query, before it runs.
        let ttl = nl_prompt_ttl(&p);
        let nl_ms = st.manager.nl_search().process_nl_query_and_augment_params(&st.manager, &mut p, ttl).unwrap_or(0);
        // Only written: a big facet or a hit's document may come as JSON text (`SearchArgs::written_only`); a conversation reads it.
        if conversation.is_none() {
            p.insert(ts_query::params::WRITTEN_ONLY.to_string(), "true".to_string());
        }
        let r = run_search(st, &mut p, embedded);
        p.remove(ts_query::params::WRITTEN_ONLY);
        record_params(&p);
        if let Err(e) = push_search_result(&mut results, r, &p, nl_ms, conversation.as_ref().map(|(_, q)| q.as_str())) {
            return api_error(&e);
        }
    }
    // The results moved in: `json!` with a variable serializes it into a new tree, a whole copy of every result.
    let response = Value::Object(serde_json::Map::from_iter([("results".to_string(), Value::Array(results))]));
    match conversation {
        Some((ask, common_query)) => {
            crate::conversation::answer_multi(&st.manager, ask, common_query, url_params, response, false)
        }
        None => crate::http::json_owned(200, response),
    }
}

/// v31 `post_config` + `Config::update_config` (tsconfig.cpp:11): the settings that can change while the
/// server runs. 201 `{"success":true}`, also when no known setting is in the body.
fn post_config(st: &AppState, req: &Req) -> Response<Body> {
    use std::sync::atomic::Ordering::Relaxed;
    let Ok(v) = ts_json::nl::parse(&req.body) else {
        return message(400, "Bad JSON.");
    };
    if let Err(e) = crate::config::Config::check_update(&v) {
        return message(400, &e);
    }
    let int = |k: &str| v.get(k).map(|x| x.as_i64().filter(|_| x.is_i64() || x.is_u64()));
    let boolean = |k: &str| v.get(k).map(Value::as_bool);
    if let Some(Some(n)) = int("log-slow-requests-time-ms") {
        st.slow_requests_ms.store(n, Relaxed);
    }
    if let Some(Some(n)) = int("log-slow-searches-time-ms") {
        st.slow_searches_ms.store(n, Relaxed);
    }
    if let Some(Some(b)) = boolean("skip-writes") {
        st.skip_writes.store(b, Relaxed);
    }
    if let Some(Some(b)) = boolean("enable-search-logging") {
        st.search_logging.store(b, Relaxed);
    }
    if let Some(Some(n)) = int("cache-num-entries") {
        st.cache.set_capacity(n as usize);
    }
    if let Some(Some(n)) = int("embedding-cache-num-entries") {
        ts_embed::set_query_cache_entries(n as usize);
    }
    json(201, &json!({"success": true}))
}

fn reply(status: u16, r: ts_schema::ApiResult<Value>) -> Response<Body> {
    match r {
        Ok(v) => json(status, &v),
        Err(e) => api_error(&e),
    }
}

/// A listing's `offset` and `limit` (0 when absent), or v31's message (a 400) for one that is not an unsigned 32-bit
/// integer.
fn offset_limit(req: &Req) -> Result<(u32, u32), String> {
    let num = |key: &str, what: &str| match req.param(key) {
        None => Ok(0),
        Some(v) if ts_engine::cnum::is_uint32(v) => Ok(ts_engine::cnum::atoll(v) as u32),
        Some(_) => Err(format!("{what} param should be unsigned integer.")),
    };
    Ok((num("offset", "Offset")?, num("limit", "Limit")?))
}

/// A request body that is a JSON object (`None`: v31 answers `Bad JSON.`).
fn json_object(body: &[u8]) -> Option<Value> {
    ts_json::nl::parse(body).ok().filter(Value::is_object)
}

fn get_collections(st: &AppState, req: &Req) -> Response<Body> {
    let (offset, limit) = match offset_limit(req) {
        Ok((o, l)) => (o as usize, l as usize),
        Err(m) => return message(400, &m),
    };
    let exclude: Vec<String> = req.param("exclude_fields").map_or_default(|s| ts_schema::split_trimmed(s, ','));
    let allowed = st.auth.api_key_collections(&req.api_key);
    match st.manager.get_collection_summaries(limit, offset, &exclude, &allowed) {
        Ok(v) => json(200, &v),
        Err(e) => message(e.code, &e.message),
    }
}

fn import_documents(st: &AppState, req: &Req) -> Response<Body> {
    let p = |k: &str, d: &str| req.param(k).unwrap_or(d).to_string();
    let batch_size = p("batch_size", "40");
    let action = p("action", "create");
    let return_doc = p("return_doc", "false");
    let return_id = p("return_id", "false");
    if !ts_engine::cnum::is_uint32(&batch_size) {
        return message(400, "Parameter `batch_size` must be a positive integer.");
    }
    if !matches!(action.as_str(), "create" | "update" | "upsert" | "emplace") {
        return message(400, "Parameter `action` must be a create|update|upsert.");
    }
    if return_doc != "true" && return_doc != "false" {
        return message(400, "Parameter `return_doc` must be a true|false.");
    }
    if return_id != "true" && return_id != "false" {
        return message(400, "Parameter `return_id` must be a true|false.");
    }
    if ts_engine::cnum::atoll(&batch_size) == 0 {
        return message(400, "Parameter `batch_size` must be a positive integer.");
    }
    for (k, d) in [
        ("remote_embedding_batch_size", "200"),
        ("remote_embedding_timeout_ms", "60000"),
        ("remote_embedding_num_tries", "2"),
    ] {
        if ts_engine::cnum::atoll(&p(k, d)) == 0 {
            return message(400, &format!("Parameter `{k}` must be a positive integer."));
        }
    }
    let Some(c) = collection(st, req) else { return collection_not_found() };
    // v31 splits on '\n' and drops empty pieces (keep_empty false, no trimming).
    let body = req.body_str();
    let mut lines: Vec<String> = body.split('\n').filter(|l| !l.is_empty()).map(str::to_string).collect();
    let opts = ImportOptions {
        operation: IndexOperation::parse(&action),
        dirty_values: p("dirty_values", ""),
        return_doc: return_doc == "true",
        return_id: return_id == "true",
        remote: ts_engine::remote_embed::RemoteOpts {
            batch_size: usize::try_from(ts_engine::cnum::atoll(&p("remote_embedding_batch_size", "200")))
                .unwrap_or(200),
            timeout_ms: u64::try_from(ts_engine::cnum::atoll(&p("remote_embedding_timeout_ms", "60000")))
                .unwrap_or(60_000),
            num_tries: u64::try_from(ts_engine::cnum::atoll(&p("remote_embedding_num_tries", "2"))).unwrap_or(2),
        },
    };
    if !lines.is_empty() {
        c.add_many(&mut lines, "", &opts, &*st.manager);
    }
    respond(200, TEXT, lines.join("\n"))
}

fn add_document(st: &AppState, req: &Req) -> Response<Body> {
    let action = req.param("action").unwrap_or("create").to_string();
    if !matches!(action.as_str(), "create" | "update" | "upsert" | "emplace") {
        return message(400, "Parameter `action` must be a create|update|upsert.");
    }
    let Some(c) = collection(st, req) else { return collection_not_found() };
    let opts = ImportOptions {
        operation: IndexOperation::parse(&action),
        dirty_values: req.param("dirty_values").unwrap_or("").to_string(),
        return_doc: false,
        return_id: false,
        remote: Default::default(),
    };
    let mut lines = vec![req.body_str()];
    let (n, doc) = c.add_many(&mut lines, "", &opts, &*st.manager);
    if n == 0 {
        let Ok(Value::Object(mut res)) = serde_json::from_str::<Value>(&lines[0]) else {
            return message(400, "Bad JSON.");
        };
        let code = res.get("code").and_then(Value::as_u64).unwrap_or(400) as u16;
        res.retain(|k, _| k == "error" || k == "embedding_error");
        if let Some(Value::String(e)) = res.get("error").cloned()
            && !e.is_empty()
        {
            res.remove("error");
            res.insert("message".into(), Value::String(e));
        }
        return json(code, &Value::Object(res));
    }
    json(201, &Value::Object(doc.unwrap_or_default()))
}

fn update_document(st: &AppState, req: &Req) -> Response<Body> {
    let Some(c) = collection(st, req) else { return collection_not_found() };
    let opts = ImportOptions {
        operation: IndexOperation::Update,
        dirty_values: req.param("dirty_values").unwrap_or("").to_string(),
        return_doc: false,
        return_id: false,
        remote: Default::default(),
    };
    let id = req.param("id").unwrap_or("").to_string();
    let mut lines = vec![req.body_str()];
    let (n, doc) = c.add_many(&mut lines, &id, &opts, &*st.manager);
    if n == 0 {
        // v31 `Collection::add`: the error of the result line, or "Bad JSON: ..." when it does not parse.
        return match serde_json::from_str::<Value>(&lines[0]) {
            Ok(v) => message(
                v.get("code").and_then(Value::as_u64).unwrap_or(400) as u16,
                v.get("error").and_then(Value::as_str).unwrap_or(""),
            ),
            Err(e) => message(400, &format!("Bad JSON: {e}")),
        };
    }
    json(200, &Value::Object(doc.unwrap_or_default()))
}

fn fetch_document(st: &AppState, req: &Req) -> Response<Body> {
    let Some(c) = collection(st, req) else { return collection_not_found() };
    match c.get(req.param("id").unwrap_or("")) {
        Ok(mut doc) => {
            let (inc, exc, specs) = match include_exclude(&c, req, "", &*st.manager) {
                Ok(x) => x,
                Err(e) => return api_error(&e),
            };
            let original = doc.clone();
            ts_engine::prune::prune_doc(&mut doc, &inc, &exc, "");
            if let Ok(Some(seq_id)) = c.doc_id_to_seq_id(req.param("id").unwrap_or(""))
                && let Err(e) =
                    ts_engine::include::include_for_document(&*st.manager, &c, &mut doc, seq_id, &original, &specs)
            {
                return api_error(&e);
            }
            json(200, &Value::Object(doc))
        }
        Err(e) => api_error(&e),
    }
}

fn delete_document(st: &AppState, req: &Req) -> Response<Body> {
    let Some(c) = collection(st, req) else { return collection_not_found() };
    let id = req.param("id").unwrap_or("").to_string();
    let ignore_not_found = req.param("ignore_not_found") == Some("true");
    let doc = match c.get(&id) {
        Ok(d) => d,
        Err(e) if ignore_not_found && e.code == 404 => return json(200, &json!({"id": id})),
        Err(e) => return api_error(&e),
    };
    match c.remove(&id, &*st.manager) {
        Ok(_) => json(200, &Value::Object(doc)),
        Err(e) if ignore_not_found && e.code == 404 => json(200, &json!({"id": id})),
        Err(e) => api_error(&e),
    }
}

/// The `include_fields` and `exclude_fields` of a document answer, and the `$Coll(...)` includes.
pub type IncExc = (
    std::collections::BTreeSet<String>,
    std::collections::BTreeSet<String>,
    Vec<ts_query::params::RefIncludeExcludeFields>,
);

/// `include_fields` / `exclude_fields` of a request, expanded against the collection's schema.
/// v31 `populate_include_exclude` (core_api.cpp:1428): the fields split (`$Coll(...)` entries kept whole), the
/// reference includes taken out (with those `filter_query` joins), the API key's join policy applied to them
/// and to the filter, the rest expanded against the schema.
pub fn include_exclude(
    c: &ts_engine::Collection,
    req: &Req,
    filter_query: &str,
    peers: &dyn ts_engine::Peers,
) -> ts_schema::ApiResult<IncExc> {
    let mut inc = ts_query::params::split_include_exclude_fields(req.param("include_fields").unwrap_or(""))?;
    let mut exc = ts_query::params::split_include_exclude_fields(req.param("exclude_fields").unwrap_or(""))?;
    let mut specs = ts_query::params::initialize_ref_include_exclude_fields_vec(filter_query, &mut inc, &mut exc)?;
    if let Some(embedded) = req.embedded_params.first() {
        ts_engine::join_policy::enforce_join_policy(embedded, c, filter_query, &mut specs, peers)?;
    }
    let state = c.state();
    let nested = state.schema.enable_nested_fields;
    Ok((
        ts_engine::prune::expand(&inc, &state.search_fields, nested, false),
        ts_engine::prune::expand(&exc, &state.search_fields, nested, true),
        specs,
    ))
}

/// v31 `del_remove_documents` (core_api.cpp:2076): delete by `filter_by`, in batches of at most 1000.
/// v31 `patch_update_documents` (core_api.cpp:1942): update by filter.
fn update_documents(st: &AppState, req: &Req) -> Response<Body> {
    let Some(filter) = req.param("filter_by") else {
        return message(400, "Parameter `filter_by` must be provided.");
    };
    let Some(c) = collection(st, req) else { return collection_not_found() };
    let dirty_values = req.param("dirty_values").unwrap_or("");
    let validate = req.param("validate_field_names") != Some("false");
    match c.update_matching_filter(filter, &req.body_str(), dirty_values, validate, 1000, &*st.manager) {
        Ok(v) => json(200, &v),
        Err(e) => api_error(&e),
    }
}

fn delete_documents(st: &AppState, req: &Req) -> Response<Body> {
    let Some(c) = collection(st, req) else { return collection_not_found() };
    let as_json = |status: u16, v: &Value| respond(status, "application/json", ts_json::to_string(v));
    let as_msg = |status: u16, m: &str| as_json(status, &json!({"message": m}));
    // v31 `del_remove_documents` (core_api.cpp:2101): `field:k`, then `{"ok": true}`; a failure is a 500.
    if let Some(top_k_by) = req.param("top_k_by") {
        let parts: Vec<&str> = top_k_by.split(':').filter(|p| !p.is_empty()).collect();
        if parts.len() != 2 || !ts_engine::cnum::is_uint32(parts[1]) {
            return as_msg(400, "The `top_k_by` parameter is not valid.");
        }
        return match c.truncate_after_top_k(parts[0], ts_engine::cnum::atoll(parts[1]) as usize, &*st.manager) {
            Ok(()) => as_json(200, &json!({"ok": true})),
            Err(e) => as_msg(500, &e.message),
        };
    }
    if req.param("truncate") == Some("true") {
        return as_json(200, &json!({"num_deleted": c.remove_all_docs(&*st.manager)}));
    }
    let Some(filter) = req.param("filter_by") else {
        return as_msg(400, "Parameter `filter_by` must be provided.");
    };
    let batch_size = req.param("batch_size").unwrap_or("1000000000");
    if !ts_engine::cnum::is_uint32(batch_size) || ts_engine::cnum::atoll(batch_size) == 0 {
        return as_msg(400, "Parameter `batch_size` must be a positive integer.");
    }
    let validate = req.param("validate_field_names") != Some("false");
    let ids = match c.filter_ids(filter, &*st.manager, validate) {
        Ok(ids) => ids,
        Err(e) => return as_msg(e.code, &e.message),
    };
    // v31 (core_api.cpp:2186): `stateful_remove_docs` batch after batch, each under the write lock on its own
    // (v31 hands the request back to the queue between batches).
    let mut state = ts_engine::deletion::DeletionState::new(&ids);
    state.return_doc = req.param("return_doc") == Some("true");
    state.return_id = req.param("return_id") == Some("true");
    let batch_size = ts_engine::cnum::atoll(batch_size) as usize;
    loop {
        match ts_engine::deletion::stateful_remove_docs(&c, &mut state, batch_size, &*st.manager) {
            Ok(true) => break,
            Ok(false) => {}
            Err(e) => return as_msg(e.code, &e.message),
        }
    }
    let mut res = serde_json::Map::new();
    res.insert("num_deleted".into(), json!(state.num_removed));
    if state.return_doc && !state.removed_docs.is_empty() {
        res.insert("documents".into(), Value::Array(state.removed_docs));
    }
    if state.return_id && !state.removed_ids.is_empty() {
        res.insert("ids".into(), Value::Array(state.removed_ids));
    }
    as_json(200, &Value::Object(res))
}

/// Where an export reads its documents from: the whole store, or a filter's results (with the references its joins
/// matched, for the `$Coll(...)` includes); and its batch size.
pub enum ExportSource {
    All(usize),
    Filtered(ts_engine::collection::FilterResult, usize),
}

/// v31 `get_export_documents` (core_api.cpp:1505): the whole collection, or the documents of `filter_by` (checked
/// against the schema unless `validate_field_names=false`), in batches of `batch_size` (100 unless it is a uint32,
/// core_api_utils.h:33), each batch one chunk of the response. Deviation: a `batch_size` of 0 exports one document at
/// a time (v31 never finishes).
pub fn export_source(
    c: &ts_engine::Collection,
    req: &Req,
    peers: &dyn ts_engine::Peers,
) -> ts_schema::ApiResult<ExportSource> {
    let batch_size = req
        .param("batch_size")
        .filter(|b| ts_engine::cnum::is_uint32(b))
        .map_or(100, |b| ts_engine::cnum::atoll(b) as usize)
        .max(1);
    let Some(f) = req.param("filter_by").filter(|f| !f.is_empty()) else {
        return Ok(ExportSource::All(batch_size));
    };
    let validate = req.param("validate_field_names") != Some("false");
    let filter = c.filter(f, peers, validate)?.unwrap_or_default();
    Ok(ExportSource::Filtered(filter, batch_size))
}

/// The export body (core_api.cpp:1476 and `stateful_export_docs`, core_api_utils.cpp:70): documents, each followed by
/// a newline when another follows, flat and reference helper fields removed, pruned by include/exclude; sent into
/// `tx` a batch at a time, as v31 sends each batch as a chunk.
pub fn export_documents(
    mgr: &ts_engine::CollectionManager,
    c: &ts_engine::Collection,
    source: ExportSource,
    inc_exc: IncExc,
    tx: tokio::sync::mpsc::Sender<Result<Vec<u8>, std::io::Error>>,
) {
    let (inc, exc, specs) = inc_exc;
    let send = |chunk: Vec<u8>| chunk.is_empty() || tx.blocking_send(Ok(chunk)).is_ok();
    match source {
        // v31 (core_api.cpp:1553): the store walked in order, `batch_size` documents a batch.
        ExportSource::All(batch_size) => {
            // Nothing added to the documents and each top-level key kept or dropped whole: written straight from the
            // stored JSON (`ts_engine::rawdoc`; a document that does not parse is `{}`, as through the `Value` path),
            // on every core when enough documents are read at once to be worth waking them (`PARALLEL_FROM`: small
            // batches are read that many ahead, then sent one after another).
            if specs.is_empty()
                && let Some(keep) = ts_engine::rawdoc::Keep::plan(&inc, &exc)
            {
                use rayon::prelude::*;
                let line = |raw: &[u8]| {
                    let mut line = String::new();
                    if !ts_engine::rawdoc::write_document(raw, keep, &mut line) {
                        line = "{}".to_string();
                    }
                    line
                };
                let span = batch_size.saturating_mul(ts_engine::export::batches_ahead(batch_size, usize::MAX));
                let mut docs = c.scan_stored_raw().peekable();
                while docs.peek().is_some() {
                    let read: Vec<Box<[u8]>> = docs.by_ref().take(span).collect();
                    let lines: Vec<String> = if read.len() >= ts_engine::export::PARALLEL_FROM {
                        read.par_iter().map(|r| line(r)).collect()
                    } else {
                        read.iter().map(|r| line(r)).collect()
                    };
                    let more = docs.peek().is_some();
                    for (b, batch) in lines.chunks(batch_size).enumerate() {
                        let mut chunk = Vec::with_capacity(batch.iter().map(|l| l.len() + 1).sum());
                        for (i, l) in batch.iter().enumerate() {
                            chunk.extend_from_slice(l.as_bytes());
                            if more || b * batch_size + i + 1 < lines.len() {
                                chunk.push(b'\n');
                            }
                        }
                        if !send(chunk) {
                            return;
                        }
                    }
                }
                return;
            }
            // v31 `Collection::prune_doc` per exported document: the fields, then its `$Coll(...)` includes.
            let prune = !inc.is_empty() || !exc.is_empty();
            let render = |seq_id: u32, original: serde_json::Map<String, Value>| -> String {
                let mut doc = original.clone();
                ts_engine::flatten::remove_flat_fields(&mut doc);
                ts_engine::flatten::remove_reference_helper_fields(&mut doc);
                if prune {
                    ts_engine::prune::prune_doc(&mut doc, &inc, &exc, "");
                }
                if let Err(e) = ts_engine::include::include_for_document(mgr, c, &mut doc, seq_id, &original, &specs) {
                    eprintln!("Error while including references in an export: {}", e.message);
                }
                ts_json::to_string(&Value::Object(doc))
            };
            let mut docs = c.scan_documents_with_seq().peekable();
            while docs.peek().is_some() {
                let mut chunk = Vec::new();
                for _ in 0..batch_size {
                    let Some((seq_id, doc)) = docs.next() else { break };
                    chunk.extend_from_slice(render(seq_id, doc).as_bytes());
                    if docs.peek().is_some() {
                        chunk.push(b'\n');
                    }
                }
                if !send(chunk) {
                    return;
                }
            }
        }
        // v31 `stateful_export_docs` batch after batch (core_api.cpp:1602).
        ExportSource::Filtered(filter, batch_size) => {
            let mut st = ts_engine::export::ExportState::new(filter);
            st.include_fields = inc;
            st.exclude_fields = exc;
            st.ref_include_exclude_fields_vec = specs;
            loop {
                let done = ts_engine::export::stateful_export_docs(mgr, c, &mut st, batch_size);
                if !send(std::mem::take(&mut st.res_body).into_bytes()) || done {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod route_table_tests {
    use super::*;

    /// The index finds, for every route's path (parameters filled in, and each part also tried as another route's
    /// literal), the route a scan of the table in order finds.
    #[test]
    fn the_index_finds_what_a_scan_in_order_finds() {
        let t = table();
        let scan = |method: &str, parts: &[String]| {
            t.routes.iter().position(|r| {
                r.method == method
                    && r.parts.len() == parts.len()
                    && r.parts.iter().zip(parts).all(|(rp, gp)| rp.starts_with(':') || *rp == gp.as_str())
            })
        };
        let literals: Vec<&str> =
            t.routes.iter().flat_map(|r| r.parts.iter().copied()).filter(|p| !p.starts_with(':')).collect();
        for r in &t.routes {
            for fill in std::iter::once(&"v").chain(literals.iter()) {
                let parts: Vec<String> =
                    r.parts.iter().map(|p| if p.starts_with(':') { fill.to_string() } else { p.to_string() }).collect();
                for method in ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"] {
                    let found = find(&t, method, &parts)
                        .map(|f| t.routes.iter().position(|x| std::ptr::eq(x, f)).expect("in the table"));
                    assert_eq!(found, scan(method, &parts), "{method} {parts:?}");
                }
            }
        }
        assert!(find(&t, "GET", &[]).is_none() || scan("GET", &[]).is_some());
    }
}
