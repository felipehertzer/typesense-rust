//! typesense-server as a library: the routes, the request pipeline (authentication, rate limits, the response
//! cache, CORS, metrics) and the server state, so the ported v31 tests can drive the HTTP handlers.

pub mod cache;
pub mod cluster;
pub mod config;
pub mod conversation;
pub mod http;
pub mod import;
pub mod inflight;
pub mod metrics;
pub mod routes;
pub mod snapshot;
pub mod state;
pub mod stats;
pub mod tls;
pub use ts_engine::http_proxy as proxy;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::Response;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// 413 for a body over `max-request-body-size`, naming the limit (Elasticsearch answers 413 for its
/// `http.max_content_length`).
fn body_too_large(limit: usize) -> Response<Body> {
    http::respond(
        413,
        http::JSON,
        format!(r#"{{ "message": "Request body is larger than the limit of {limit} bytes (max-request-body-size)."}}"#),
    )
}

/// A request body read whole, up to `limit` (`max-request-body-size`). Every buffered read of a request body goes
/// through here, so none holds more than the limit: a Content-Length over it is a 413 before anything is read, a
/// chunked body is a 413 as soon as it passes it, and a body that breaks off is a 400, never an empty body.
async fn read_body(
    headers: &axum::http::HeaderMap,
    body: Body,
    limit: usize,
) -> Result<bytes::Bytes, Box<Response<Body>>> {
    let declared = headers
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > limit as u64) {
        return Err(Box::new(body_too_large(limit)));
    }
    match axum::body::to_bytes(body, limit).await {
        Ok(bytes) => Ok(bytes),
        Err(e) if is_length_limit(&e) => Err(Box::new(body_too_large(limit))),
        Err(_) => Err(Box::new(http::respond(400, http::JSON, r#"{ "message": "Bad request."}"#))),
    }
}

/// Whether reading a body stopped at its length limit (`to_bytes`' `LengthLimitError`), not on a broken connection.
fn is_length_limit(e: &axum::Error) -> bool {
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(err) = source {
        if err.is::<http_body_util::LengthLimitError>() {
            return true;
        }
        source = err.source();
    }
    false
}

/// v31 `is_write_request` (http_server.cpp:672): the requests that go through the write path (an analytics
/// event is not one).
pub fn is_write_request(method: &str, root: &str, handler: routes::H) -> bool {
    matches!(method, "POST" | "PUT" | "DELETE" | "PATCH")
        && handler != routes::H::PostAnalyticsEvent
        && !matches!(root, "multi_search" | "proxy" | "operations" | "config" | "proxy_sse")
}

/// Every request: its metrics (v31 `AppMetrics`, counted per `METHOD /path`), the queued-writes count and
/// the slow-request log, around `with_cors`.
pub async fn dispatch(State(st): State<Arc<state::AppState>>, mut req: Request) -> Response<Body> {
    let started = std::time::Instant::now();
    // Over TLS the client's address comes as `ClientAddr`.
    if let Some(axum::extract::ConnectInfo(tls::ClientAddr(a))) =
        req.extensions().get::<axum::extract::ConnectInfo<tls::ClientAddr>>().copied()
    {
        req.extensions_mut().insert(axum::extract::ConnectInfo(a));
    }
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let metric = format!("{method} {path}");
    st.stats.count(&metric, 1);
    let parts = http::path_parts(&path);
    let handler = routes::find(&st.routes, &method, &parts).map(|r| r.handler);
    let write_label = match handler {
        Some(routes::H::ImportDocuments) => Some(stats::IMPORT),
        Some(routes::H::AddDocument | routes::H::UpdateDocument) => Some(stats::DOC_WRITE),
        Some(routes::H::DeleteDocument | routes::H::DeleteDocuments) => Some(stats::DOC_DELETE),
        _ => None,
    };
    let is_write = handler.is_some_and(|h| is_write_request(&method, parts.first().map_or("", String::as_str), h));
    if is_write {
        st.queued_writes.fetch_add(1, Ordering::Relaxed);
    }
    let res = logged(st.clone(), req, &method, &path, started).await;
    let ms = started.elapsed().as_millis() as u64;
    if is_write {
        st.queued_writes.fetch_sub(1, Ordering::Relaxed);
        if res.status().is_success() {
            st.applied_writes.fetch_add(1, Ordering::Relaxed);
        }
    }
    st.stats.duration(&metric, ms);
    if let Some(label) = write_label {
        st.stats.count(label, 1);
        st.stats.duration(label, ms);
    }
    res
}

/// The slow-request log (v31 `~http_req`, include/http_data.h:369) around `with_cors`.
pub async fn logged(
    st: Arc<state::AppState>,
    req: Request,
    method: &str,
    path: &str,
    started: std::time::Instant,
) -> Response<Body> {
    let slow_requests = st.slow_requests_ms.load(Ordering::Relaxed);
    let slow_searches = st.slow_searches_ms.load(Ordering::Relaxed);
    if slow_requests < 0 && slow_searches < 0 {
        return with_cors(st, req).await;
    }
    let query = req.uri().query().unwrap_or("").to_string();
    let client_ip =
        req.extensions().get::<axum::extract::ConnectInfo<SocketAddr>>().map_or_default(|c| c.0.ip().to_string());
    // v31 logs the body of a multi_search only.
    let (req, body) = if path == "/multi_search" {
        let (parts, body) = req.into_parts();
        let bytes = match read_body(&parts.headers, body, st.max_body).await {
            Ok(bytes) => bytes,
            Err(res) => return *res,
        };
        (Request::from_parts(parts, Body::from(bytes.clone())), Some(bytes))
    } else {
        (req, None)
    };
    let res = with_cors(st, req).await;
    let ms = started.elapsed().as_millis() as i64;
    let is_search = path == "/multi_search" || path.ends_with("/documents/search");
    if (slow_searches >= 0 && ms >= slow_searches && is_search) || (slow_requests >= 0 && ms >= slow_requests) {
        // v31 `~http_req` (include/http_data.h:369): the parameters in key order, the API key left out.
        let mut params = BTreeMap::new();
        http::parse_query_string(&query, &mut params);
        let mut endpoint = format!("{method} {path}?");
        for (k, v) in params.iter().filter(|(k, _)| k.as_str() != "x-typesense-api-key") {
            let _ = write!(endpoint, "{k}={v}&");
        }
        let body = body.map_or_default(|b| String::from_utf8_lossy(&b).replace('\n', ""));
        eprintln!("event=slow_request, time={ms} ms, client_ip={client_ip}, endpoint={endpoint}, body={body}");
    }
    res
}

/// CORS around `route_request`: the allowed origin on every response, and preflights.
pub async fn with_cors(st: Arc<state::AppState>, req: Request) -> Response<Body> {
    let Some(cors) = &st.cors else {
        return route_request(st, req).await;
    };
    let origin = req.headers().get(axum::http::header::ORIGIN).and_then(|v| v.to_str().ok());
    let allow = cors.allow_origin(origin).and_then(|o| axum::http::HeaderValue::from_str(&o).ok());
    let preflight =
        req.headers().get("access-control-request-headers").filter(|_| req.method() == axum::http::Method::OPTIONS);
    let mut res = match preflight {
        Some(h) => http::Cors::preflight(h),
        None => route_request(st.clone(), req).await,
    };
    if let Some(o) = allow {
        res.headers_mut().insert(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, o);
    }
    res
}

pub async fn route_request(st: Arc<state::AppState>, req: Request) -> Response<Body> {
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let path_and_query = req.uri().path_and_query().map_or_else(|| path.clone(), |p| p.as_str().to_string());
    let query = req.uri().query().unwrap_or("").to_string();
    let header_key =
        req.headers().get("x-typesense-api-key").map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned());
    let parts = http::path_parts(&path);
    let route = routes::find(&st.routes, &method, &parts);
    let root = parts.first().map_or("", String::as_str);
    let is_write = route.is_some_and(|r| is_write_request(&method, root, r.handler));
    // A write's parameters lose ill-formed UTF-8 (v31 replicates them as JSON); a read keeps it (`url_decode_read`).
    let decode = if is_write { http::url_decode } else { http::url_decode_read };
    let mut params = BTreeMap::new();
    if is_write {
        http::parse_query_string(&query, &mut params);
    } else {
        http::parse_query_string_read(&query, &mut params);
    }
    // The cache key and TTL read every parameter as sent (v31 hashes `cache_ttl` too).
    let cache_req = cache::wanted(&params).then(|| (params.clone(), cache::ttl(&params)));
    params.remove("cache_ttl");

    // v31 answers GET searches with an over-long query string before routing (http_server.cpp:468).
    // Deviation: v31 measures from `query_at`, which includes the `?`, so it refuses exactly 4000
    // characters; the limit is on the query string, so 4000 is allowed here.
    if query.len() > 4000 && method == "GET" && parts.last().is_some_and(|p| p == "search") {
        return http::message(
            400,
            "Query string exceeds max allowed length of 4000. Use the /multi_search end-point for larger payloads.",
        );
    }
    // v31 `catch_all_handler` (http_server.cpp:405): every request but a multi_search goes to the access log
    // with its key's prefix (a multi_search once authenticated, with every key it used).
    if let Some(log) = &st.access_log
        && path != "/multi_search"
    {
        let key = header_key.clone().or_else(|| params.get("x-typesense-api-key").cloned()).unwrap_or_default();
        let ip = req
            .extensions()
            .get::<axum::extract::ConnectInfo<SocketAddr>>()
            .map_or_else(|| "0.0.0.0".to_string(), |c| c.0.ip().to_string());
        log.write(&ip, &format!("{method} {path}"), &st.auth.api_key_prefix(&key));
    }
    let Some(route) = route else {
        return http::respond(404, http::JSON, r#"{ "message": "Not Found"}"#);
    };
    // v31 `catch_all_handler` (http_server.cpp:497): while the collections load, the routes that need them
    // answer 503.
    let needs_ready = root == "collections"
        || !matches!(
            root,
            "health"
                | "debug"
                | "proxy"
                | "stats.json"
                | "metrics.json"
                | "sequence"
                | "operations"
                | "config"
                | "status"
                | "proxy_sse"
        );
    if needs_ready && !st.caught_up(is_write) {
        return http::respond(503, http::JSON, r#"{ "message": "Not Ready or Lagging"}"#);
    }
    for (i, rp) in route.parts.iter().enumerate() {
        if let Some(name) = rp.strip_prefix(':') {
            params.entry(name.to_string()).or_insert_with(|| decode(&parts[i]));
        }
    }
    let key = header_key.or_else(|| params.get("x-typesense-api-key").cloned()).unwrap_or_default();
    let client_ip = req
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map_or_else(|| "0.0.0.0".to_string(), |c| c.0.ip().to_string());
    // v31 http_server.cpp:474: the user of a request is its `x-typesense-user-id` header, else that parameter,
    // else the client's address (analytics groups the searches by it).
    match req.headers().get("x-typesense-user-id") {
        Some(user) => {
            params.insert("x-typesense-user-id".into(), String::from_utf8_lossy(user.as_bytes()).into_owned());
        }
        None => {
            params.entry("x-typesense-user-id".into()).or_insert_with(|| client_ip.clone());
        }
    }
    // v31 http_server.cpp:532: every routed request counts against the rate limits, before authentication.
    if st.ratelimits.is_rate_limited(&key, &client_ip) {
        return http::respond(429, http::JSON, r#"{ "message": "Rate limit exceeded or blocked"}"#);
    }
    let binary_body = req
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes() == b"application/octet-stream");
    // What a write sent to the leader carries along (v31 `write_to_leader` sends the request as it came).
    let forward_headers: Vec<(String, String)> = if is_write && st.clustered {
        ["content-type", "x-typesense-api-key", "x-typesense-user-id"]
            .iter()
            .filter_map(|h| req.headers().get(*h).and_then(|v| v.to_str().ok()).map(|v| (h.to_string(), v.to_string())))
            .collect()
    } else {
        Vec::new()
    };
    // An import's body streams (`import`); every other request's is read whole, up to `max-request-body-size`.
    let (import_body, mut body) = if route.handler == routes::H::ImportDocuments {
        (Some(req.into_body()), Vec::new())
    } else {
        let (parts, body) = req.into_parts();
        match read_body(&parts.headers, body, st.max_body).await {
            Ok(bytes) => (None, bytes.to_vec()),
            Err(res) => return *res,
        }
    };
    // v31 `enable-search-logging` (http_server.cpp:539): a search's endpoint with its parameters (the API key
    // left out) and, for a multi_search, its body; before authentication, as v31.
    if st.search_logging.load(Ordering::Relaxed) && (path == "/multi_search" || path.ends_with("/documents/search")) {
        let mut endpoint = format!("{method} {path}?");
        for (k, v) in params.iter().filter(|(k, _)| k.as_str() != "x-typesense-api-key") {
            let _ = write!(endpoint, "{}={}&", k, ts_engine::manager::url_encode(v));
        }
        let body_text =
            if path == "/multi_search" { String::from_utf8_lossy(&body).replace('\n', "") } else { String::new() };
        eprintln!("event=search_request, client_ip={client_ip}, endpoint={endpoint}, body={body_text}");
    }
    // v31 `handle_authentication` (core_api.cpp:93); multi_search authenticates per search, same rules.
    let outcome = st.auth.handle_authentication(
        &ts_auth::AuthRequest { method: &method, route: &route.parts, params: &params, body: &body, api_key: &key },
        &*st.manager.presets(),
    );
    if let Some(log) = &st.access_log
        && path == "/multi_search"
    {
        log.write(&client_ip, &format!("{method} {path}"), &outcome.api_key_prefix);
    }
    if !outcome.authenticated {
        return http::respond(
            401,
            http::JSON,
            r#"{"message": "Forbidden - a valid `x-typesense-api-key` header must be sent."}"#,
        );
    }
    // The leader a follower streams an import to (`import::Sink::Forward`).
    let mut to_leader = None;
    // v31 `ReplicationState::write` (raft_server.cpp:335): a write is refused when the disk or memory is past
    // its limit (deletes, `/health` and `/config` are not checked), or while `skip-writes` is on.
    if is_write {
        if method != "DELETE"
            && path != "/health"
            && path != "/config"
            && let Some(resource) = st.resource_error()
        {
            return http::message(422, &format!("Rejecting write: running out of resource type: {resource}"));
        }
        if st.skip_writes.load(Ordering::Relaxed) && path != "/config" {
            return http::message(422, "Skipping writes.");
        }
        // v31 (raft_server.cpp:356): an alter while another alter of the collection runs is refused, rather than
        // queued behind it.
        if route.handler == routes::H::UpdateCollection
            && st
                .manager
                .get(params.get("collection").map_or("", String::as_str))
                .is_some_and(|c| c.alter_in_progress())
        {
            return http::message(422, "Another collection update operation is in progress.");
        }
        // v31 `write_to_leader`: a follower sends the write to the leader as it came.
        if st.clustered {
            let Some(cl) = st.cluster.get() else {
                return http::respond(503, http::JSON, r#"{ "message": "Not Ready or Lagging"}"#);
            };
            if !cl.is_leader() {
                let Some(leader) = cl.leader() else {
                    eprintln!("Rejecting write: could not find a leader.");
                    return http::message(500, "Could not find a leader.");
                };
                if import_body.is_none() {
                    return cluster::forward(&leader, &method, &path_and_query, forward_headers, body).await;
                }
                // An import goes to the leader streamed, below.
                to_leader = Some(leader);
            }
        }
    }
    // v31 `ReplicationState::write` (raft_server.cpp:385): a write whose body starts with gzip's magic bytes is
    // decompressed first (an import sent gzipped).
    if is_write && body.len() > 2 && body[0] == 0x1f && body[1] == 0x8b {
        match http::gunzip(&body) {
            Ok(b) => body = b,
            Err(m) => return http::message(422, &m),
        }
    }
    let handler = route.handler;
    if let Some(b) = import_body {
        let sink = match (to_leader, st.cluster.get()) {
            (Some(leader), _) => import::Sink::Forward(leader),
            (None, Some(cl)) => import::Sink::Leader(cl.clone()),
            (None, None) => import::Sink::Local,
        };
        let imp = import::Import {
            st: st.clone(),
            method,
            path,
            path_and_query,
            params,
            api_key: key,
            embedded_params: outcome.embedded_params,
            client_ip,
            forward_headers,
            binary: binary_body,
        };
        return import::streamed(imp, sink, b).await;
    }
    // v31 `in_flight_req_guard_t` (core_api.cpp:644, 939): a search is logged while it runs.
    let start_us =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
    let _inflight = matches!(handler, routes::H::Search | routes::H::MultiSearch)
        .then(|| st.inflight.add(start_us, &params, &String::from_utf8_lossy(&body)));
    let cache_key = match (&cache_req, handler) {
        (Some((sent, _)), routes::H::Search | routes::H::MultiSearch) => {
            let mut sent = sent.clone();
            for (k, v) in &params {
                sent.entry(k.clone()).or_insert_with(|| v.clone());
            }
            Some(cache::key(&method, &route.parts, &body, &sent, &outcome.embedded_params))
        }
        _ => None,
    };
    if let Some(k) = cache_key {
        match st.cache.get(k) {
            Some((content_type, cached)) => {
                // v31 counts a cache hit as one search (core_api.cpp:664).
                st.stats.count(stats::CACHE_HIT, 1);
                st.stats.count(stats::SEARCH, 1);
                return http::respond(200, &content_type, cached);
            }
            None => st.stats.count(stats::CACHE_MISS, 1),
        }
    }
    // v31 queues every write as `http_req::to_json()` (include/http_data.h:460), dumped with
    // `error_handler_t::ignore`: past authentication, a write's body has no ill-formed UTF-8 (unless sent as
    // `application/octet-stream`, which goes base64). Deviation: v31 cleans each received chunk on its own,
    // so a character split across two chunks is lost as well; here the whole body is cleaned at once.
    if is_write
        && !binary_body
        && let std::borrow::Cow::Owned(clean) = ts_json::nl::drop_invalid_utf8(&body)
    {
        body = clean.into_bytes();
    }
    let metadata = if is_write { routes::write_metadata(handler, &body) } else { String::new() };
    let r = http::Req { params, body, api_key: key, embedded_params: outcome.embedded_params, client_ip, metadata };
    // The leader: the write through the raft log, answered once applied here.
    if is_write && let Some(cl) = st.cluster.get() {
        let start_ts =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
        let w = ts_cluster::WriteRequest {
            method: method.clone(),
            path: path.clone(),
            params: r.params,
            body: r.body.into(),
            api_key: r.api_key,
            embedded_params: r.embedded_params,
            client_ip: r.client_ip,
            metadata: r.metadata,
            start_ts,
        };
        return match cl.write(w).await {
            Ok(res) => http::respond(res.status, &res.content_type, res.body),
            // Leadership moved before the write went into the log: not applied.
            Err(ts_cluster::WriteError::NotLeader(_) | ts_cluster::WriteError::NoLeader) => {
                http::message(500, "Could not find a leader.")
            }
            Err(ts_cluster::WriteError::ShuttingDown) => http::message(503, "Shutting down."),
            Err(ts_cluster::WriteError::Failed(e)) => http::message(500, &e),
        };
    }

    if handler == routes::H::ExportDocuments {
        let Some(c) = st.manager.get(r.param("collection").unwrap_or("")) else {
            return http::message(404, "Collection not found");
        };
        let st3 = st.clone();
        let prep = tokio::task::spawn_blocking(move || {
            let inc_exc = routes::include_exclude(&c, &r, r.param("filter_by").unwrap_or(""), &*st3.manager)?;
            let source = routes::export_source(&c, &r, &*st3.manager)?;
            Ok::<_, ts_schema::ApiError>((c, source, inc_exc))
        })
        .await;
        let (c, source, inc_exc) = match prep {
            Ok(Ok(x)) => x,
            Ok(Err(e)) => return http::api_error(&e),
            Err(_) => return http::message(500, "Internal error."),
        };
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        let mgr = st.manager.clone();
        tokio::task::spawn_blocking(move || routes::export_documents(&mgr, &c, source, inc_exc, tx));
        let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
        return http::respond(200, http::TEXT, Body::from_stream(stream));
    }
    // A handler that may block (the store, a search, a call out) runs on this thread too, the runtime told so
    // (`block_in_place`: the thread's other connections move to another): handing it to the blocking pool and the
    // answer back cost two thread wake-ups, 0.2 ms a request, as much as a whole small request.
    // (A runtime of one thread, as some tests drive the routes with, cannot hand its thread over: the pool there.)
    let res = if routes::runs_inline(handler, st.clustered) {
        routes::handle(&st, handler, r)
    } else if tokio::runtime::Handle::current().runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread {
        tokio::task::block_in_place(|| routes::handle(&st, handler, r))
    } else {
        let st2 = st.clone();
        tokio::task::spawn_blocking(move || routes::handle(&st2, handler, r))
            .await
            .unwrap_or_else(|_| http::message(500, "Internal error."))
    };
    match (cache_key, &cache_req) {
        // v31 caches only successful responses.
        // A streamed conversation answer is not cached (v31: `use_cache && !conversation_stream`).
        (Some(k), Some((_, ttl)))
            if res.status() == 200
                && !res
                    .headers()
                    .get(axum::http::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|c| c.contains("event-stream")) =>
        {
            let content_type = res
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or(http::JSON)
                .to_string();
            let body = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap_or_default();
            st.cache.put(k, *ttl, &content_type, body.clone());
            http::respond(200, &content_type, body)
        }
        _ => res,
    }
}
