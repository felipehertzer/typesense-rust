//! Conversations in `GET …/search` and `POST /multi_search` (v31 `get_search`, `post_multi_search`,
//! core_api.cpp:639-905, 1080-1385): the model checks, a follow-up rewritten with the conversation so far
//! (`conversation_id`), the search, the documents cut to the model's `max_bytes`, the answer (whole, or streamed
//! as server-sent events with the results as the last event), and the question and answer added to the
//! conversation.
//!
//! Deviation from v31: v31 answers several of these failures with the bare error text as the body (not
//! JSON); here they are `{"message": …}` like every other error.

use std::collections::BTreeMap;
use std::io::Read;
use std::time::Duration;

use axum::body::Body;
use axum::response::Response;
use serde_json::{Value, json};
use ts_engine::conversation::model::{self, ConversationModel, Provider, StreamState};
use ts_engine::conversation::{Conversations, get_last_n_messages, result_docs_for_conversation};
use ts_engine::manager::CollectionManager;
use ts_schema::{ApiError, ApiResult};

use crate::http::{json, message, respond};

/// What a conversation needs from the request (`conversation`, `conversation_stream`, `conversation_id`,
/// `conversation_model_id`).
pub struct Ask {
    pub stream: bool,
    /// The question the model answers: `q`, or the standalone question when continuing a conversation.
    pub query: String,
    pub conversation_id: Option<String>,
    pub model: Value,
}

fn bad(m: impl Into<String>) -> ApiError {
    ApiError::new(400, m)
}

/// `exclude_fields` names `conversation_history`.
fn excludes_history(params: &BTreeMap<String, String>) -> bool {
    params.get("exclude_fields").is_some_and(|f| f.split(',').map(str::trim).any(|f| f == "conversation_history"))
}

/// The documents for the model, cut from the end until `dump(0)` fits `max_bytes` less the prompt's.
fn fit_docs(docs: &mut Vec<Value>, model: &Value, query: &str) -> ApiResult<()> {
    let min = model::minimum_required_bytes(model)?;
    let max_bytes = model.get("max_bytes").and_then(Value::as_u64).unwrap_or(0) as usize;
    if max_bytes < min + query.len() {
        return Err(bad(format!(
            "`max_bytes` of the conversation model is less than the minimum required bytes({min})."
        )));
    }
    let room = max_bytes - min - query.len();
    while !docs.is_empty() && model::dump0(&Value::Array(docs.clone())).len() > room {
        docs.pop();
    }
    Ok(())
}

/// v31 `get_search` before the search: the model of `conversation_model_id`, and with a `conversation_id` the
/// conversation so far and the follow-up rewritten as a standalone question (which becomes `q`).
pub fn prepare(mgr: &CollectionManager, params: &mut BTreeMap<String, String>) -> Result<Option<Ask>, ApiError> {
    let conversation = params.get("conversation").is_some_and(|c| c == "true");
    let stream = conversation && params.get("conversation_stream").is_some_and(|c| c == "true");
    let conversation_id = params.get("conversation_id").cloned();
    let model_id = params.get("conversation_model_id").cloned().unwrap_or_default();
    let cm = mgr.conversations();
    let mut model = Value::Null;
    if conversation {
        if model_id.is_empty() {
            return Err(bad("Conversation is enabled but no conversation model ID is provided."));
        }
        model = cm.get_model(&model_id).map_err(|e| bad(e.message))?;
    }
    if let Some(id) = conversation_id.as_ref().filter(|i| !i.is_empty()) {
        if !conversation {
            return Err(bad("Conversation ID provided but conversation is not enabled for this collection."));
        }
        let history = cm.get_conversation(mgr, id, &model).map_err(|e| bad(e.message))?;
        let raw = params.get("q").cloned().unwrap_or_default();
        let proxy = mgr.proxy();
        let standalone = ConversationModel { proxy: &proxy }
            .get_standalone_question(&history, &raw, &model)
            .map_err(|e| bad(e.message))?;
        params.insert("q".into(), standalone);
    }
    let query = params.get("q").cloned().unwrap_or_default();
    Ok(conversation.then_some(Ask { stream, query, conversation_id: conversation_id.filter(|i| !i.is_empty()), model }))
}

/// The question and answer added to the conversation (a new one unless continuing), and the `conversation` part
/// of the results.
/// One question and answer of a conversation.
struct Turn<'a> {
    /// The question as typed (what the conversation keeps).
    raw_query: &'a str,
    /// The question the model answered (`conversation.query`).
    query: &'a str,
    answer: &'a str,
    conversation_id: &'a str,
    /// A streamed answer to a new conversation got its id before the conversation existed.
    created_in_advance: bool,
    exclude_history: bool,
}

fn record(mgr: &CollectionManager, ask: &Ask, t: &Turn) -> ApiResult<Value> {
    let cm: &Conversations = mgr.conversations();
    let mut out = json!({"answer": t.answer, "query": t.query});
    if t.exclude_history {
        out["conversation_id"] = json!(t.conversation_id);
    }
    let history = cm.get_full_conversation(
        mgr,
        t.raw_query,
        t.answer,
        &ask.model,
        if t.created_in_advance { "" } else { t.conversation_id },
    )?;
    let new_messages = get_last_n_messages(&history["conversation"], 2)?;
    let id = cm.add_conversation(mgr, &new_messages, &ask.model, t.conversation_id, !t.created_in_advance)?;
    if !t.exclude_history {
        out["conversation_history"] = history;
    }
    out["conversation_id"] = json!(id);
    Ok(out)
}

/// The documents of a search's results for the model (`preprocess_result_docs_for_conversation`).
fn docs_of(mgr: &CollectionManager, collection: &str, results: &Value) -> Vec<Value> {
    let Some(c) = mgr.get(collection) else { return Vec::new() };
    match results.get("grouped_hits").and_then(Value::as_array) {
        Some(groups) => groups.iter().flat_map(|g| result_docs_for_conversation(&c, &g["hits"])).collect(),
        None => result_docs_for_conversation(&c, &results["hits"]),
    }
}

/// A stream from the model, opened: its status and body.
fn open_stream(
    url: &str,
    body: &str,
    headers: &BTreeMap<String, String>,
) -> Result<ureq::http::Response<ureq::Body>, (u16, String)> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_millis(60_000)))
        .timeout_connect(Some(Duration::from_millis(4_000)))
        .build()
        .into();
    let mut req = agent.post(url);
    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }
    match req.send(body) {
        Ok(mut res) if res.status().as_u16() != 200 => {
            let status = res.status().as_u16();
            Err((status, res.body_mut().with_config().limit(u64::MAX).read_to_string().unwrap_or_default()))
        }
        Ok(res) => Ok(res),
        Err(ureq::Error::Timeout(_)) => Err((408, String::new())),
        Err(_) => Err((500, String::new())),
    }
}

/// The answer streamed to the client: each chunk of the model's stream as v31's write callback turns it into
/// `data: {"conversation_id", "message"}` events, then `finish(answer)`'s results as the last event.
fn stream_response<F>(
    provider: Provider,
    upstream: ureq::http::Response<ureq::Body>,
    conversation_id: String,
    finish: F,
) -> Response<Body>
where
    F: FnOnce(String) -> ApiResult<Value> + Send + 'static,
{
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Vec<u8>, std::io::Error>>(16);
    std::thread::spawn(move || {
        let mut state = StreamState { conversation_id, ..Default::default() };
        let mut reader = upstream.into_body().into_with_config().limit(u64::MAX).reader();
        let mut buf = vec![0u8; 16 * 1024];
        let mut pending: Vec<u8> = Vec::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    pending.extend_from_slice(&buf[..n]);
                    // A chunk boundary inside a UTF-8 character waits for the rest of it.
                    let valid = match std::str::from_utf8(&pending) {
                        Ok(s) => s.len(),
                        Err(e) => e.valid_up_to(),
                    };
                    let chunk = String::from_utf8_lossy(&pending[..valid]).into_owned();
                    pending.drain(..valid);
                    let out = model::write_callback(provider, &mut state, &chunk);
                    if !out.is_empty() && tx.blocking_send(Ok(out.into_bytes())).is_err() {
                        return;
                    }
                    if state.done {
                        break;
                    }
                }
            }
        }
        let last = match finish(state.response) {
            Ok(results) => format!("data: {}\n\n", ts_json::to_string(&results)),
            Err(e) => format!("data: {}\n\n", ts_json::to_string(&json!({"message": e.message}))),
        };
        let _ = tx.blocking_send(Ok(last.into_bytes()));
    });
    respond(200, "text/event-stream", Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx)))
}

/// The answer for a single search (v31 `get_search` after the search): whole, or streamed.
pub fn answer_search(
    mgr: &std::sync::Arc<CollectionManager>,
    ask: Ask,
    params: BTreeMap<String, String>,
    raw_query: String,
    mut results: Value,
    nl_ms: u64,
) -> Response<Body> {
    let query = ask.query.clone();
    let collection = params.get("collection").cloned().unwrap_or_default();
    let mut docs = docs_of(mgr, &collection, &results);
    if let Err(e) = fit_docs(&mut docs, &ask.model, &query) {
        return message(e.code, &e.message);
    }
    let context = model::dump0(&Value::Array(docs));
    let exclude_history = excludes_history(&params);
    let asked = query.clone();
    let finish_results = move |mgr: &CollectionManager,
                               ask: &Ask,
                               answer: &str,
                               conversation_id: &str,
                               created_in_advance: bool,
                               results: &mut Value|
          -> ApiResult<()> {
        let turn =
            Turn { raw_query: &raw_query, query: &asked, answer, conversation_id, created_in_advance, exclude_history };
        let conversation = record(mgr, ask, &turn)?;
        results["conversation"] = conversation;
        results["request_params"]["q"] = json!(raw_query);
        results["request_params"]["first_q"] = json!(raw_query);
        ts_engine::nl_search::NlSearch::add_nl_query_data_to_results(results, &params, nl_ms, false);
        Ok(())
    };
    let proxy = mgr.proxy();
    let cmodel = ConversationModel { proxy: &proxy };
    if !ask.stream {
        let answer = match cmodel.get_answer(&context, &query, &ask.model) {
            Ok(a) => a,
            Err(e) => return message(e.code, &e.message),
        };
        let id = ask.conversation_id.clone().unwrap_or_default();
        return match finish_results(mgr, &ask, &answer, &id, false, &mut results) {
            Ok(()) => json(200, &results),
            Err(e) => message(e.code, &e.message),
        };
    }
    let (id, created_in_advance) = match &ask.conversation_id {
        Some(id) => (id.clone(), false),
        None => (ts_engine::conversation::uuid4(), true),
    };
    let (provider, url, body, headers) = match cmodel.answer_stream_request(&context, &query, &ask.model) {
        Ok(r) => r,
        Err(e) => return message(e.code, &e.message),
    };
    match open_stream(&url, &body, &headers) {
        Err((status, body)) => {
            let e = model::stream_error(provider, status, &body);
            message(e.code, &e.message)
        }
        Ok(upstream) => {
            let mgr = mgr.clone();
            stream_response(provider, upstream, id.clone(), move |answer| {
                let mut results = results;
                finish_results(&mgr, &ask, &answer, &id, created_in_advance, &mut results)?;
                Ok(results)
            })
        }
    }
}

/// v31 `post_multi_search` with `conversation=true` before the searches: `q` common to all, the model, the
/// conversation so far, the standalone question.
pub fn prepare_multi(
    mgr: &CollectionManager,
    params: &mut BTreeMap<String, String>,
) -> Result<Option<(Ask, String)>, ApiError> {
    let conversation = params.get("conversation").is_some_and(|c| c == "true");
    let stream = conversation && params.get("conversation_stream").is_some_and(|c| c == "true");
    let history_id = params.get("conversation_id").cloned();
    if !conversation && history_id.is_some() {
        return Err(bad("`conversation_id` can only be used if `conversation` is enabled."));
    }
    if !conversation {
        return Ok(None);
    }
    let Some(common_query) = params.get("q").cloned() else {
        return Err(bad(
            "`q` parameter has to be common for all searches if conversation is enabled. Please set `q` as a query parameter in the request, instead of inside the POST body",
        ));
    };
    let Some(model_id) = params.get("conversation_model_id").cloned() else {
        return Err(bad("`conversation_model_id` is needed if conversation is enabled."));
    };
    let cm = mgr.conversations();
    let model = cm.get_model(&model_id).map_err(|_| bad("`conversation_model_id` is invalid."))?;
    if let Some(id) = &history_id {
        let history = cm.get_conversation(mgr, id, &model).map_err(|_| bad("`conversation_id` is invalid."))?;
        let proxy = mgr.proxy();
        let standalone = ConversationModel { proxy: &proxy }
            .get_standalone_question(&history, &common_query, &model)
            .map_err(|e| bad(e.message))?;
        params.insert("q".into(), standalone);
    }
    let query = params.get("q").cloned().unwrap_or_default();
    Ok(Some((Ask { stream, query, conversation_id: history_id, model }, common_query)))
}

/// v31 `post_multi_search` after the searches: the documents of each successful search (or of the union), cut
/// to `max_bytes` (the biggest result list first), the answer, the conversation.
pub fn answer_multi(
    mgr: &std::sync::Arc<CollectionManager>,
    ask: Ask,
    common_query: String,
    params: BTreeMap<String, String>,
    mut response: Value,
    is_union: bool,
) -> Response<Body> {
    let mut lists: Vec<Vec<Value>> = Vec::new();
    if is_union {
        let hits = response.get("grouped_hits").and_then(Value::as_array).map_or_else(
            || ts_engine::conversation::union_docs_for_conversation(mgr, &response["hits"]),
            |groups| {
                groups
                    .iter()
                    .flat_map(|g| ts_engine::conversation::union_docs_for_conversation(mgr, &g["hits"]))
                    .collect()
            },
        );
        if response.get("hits").is_some_and(Value::is_array)
            || response.get("grouped_hits").is_some_and(Value::is_array)
        {
            lists.push(hits);
        }
    } else {
        for r in response.get("results").and_then(Value::as_array).into_iter().flatten() {
            if r.get("code").is_some() {
                continue;
            }
            let Some(name) = r.pointer("/request_params/collection_name").and_then(Value::as_str) else { continue };
            if mgr.get(name).is_none() {
                continue;
            }
            lists.push(docs_of(mgr, name, r));
        }
    }
    // Every search failed: no model call (v31 answers the results).
    if lists.is_empty() {
        return json(200, &response);
    }
    let prompt = params.get("q").cloned().unwrap_or_default();
    let min = match model::minimum_required_bytes(&ask.model) {
        Ok(m) => m,
        Err(e) => return message(400, &e.message),
    };
    let max_bytes = ask.model.get("max_bytes").and_then(Value::as_u64).unwrap_or(0) as usize;
    if max_bytes < min + prompt.len() {
        return message(
            400,
            &format!("`max_bytes` of the conversation model is less than the minimum required bytes({min})."),
        );
    }
    let room = max_bytes - min - prompt.len();
    let as_json =
        |l: &Vec<Vec<Value>>| model::dump0(&Value::Array(l.iter().map(|d| Value::Array(d.clone())).collect()));
    while as_json(&lists).len() > room {
        // v31 sorts the lists by size (descending; `std::sort`, which for up to 16 lists keeps equal ones in
        // order) and drops the last document of the first.
        lists.sort_by_key(|l| std::cmp::Reverse(l.len()));
        if lists[0].is_empty() {
            break;
        }
        lists[0].pop();
    }
    let docs: Vec<Value> = lists.into_iter().flatten().collect();
    let context = model::dump0(&Value::Array(docs));
    let exclude_history = excludes_history(&params);
    let finish = move |mgr: &CollectionManager,
                       ask: &Ask,
                       answer: &str,
                       id: &str,
                       created_in_advance: bool,
                       response: &mut Value|
          -> ApiResult<()> {
        let turn = Turn {
            raw_query: &common_query,
            query: &common_query,
            answer,
            conversation_id: id,
            created_in_advance,
            exclude_history,
        };
        let mut conversation = record(mgr, ask, &turn)?;
        if let Value::Object(o) = &mut conversation {
            o.insert("query".into(), json!(common_query));
        }
        response["conversation"] = conversation;
        Ok(())
    };
    let proxy = mgr.proxy();
    let cmodel = ConversationModel { proxy: &proxy };
    if !ask.stream {
        let answer = match cmodel.get_answer(&context, &prompt, &ask.model) {
            Ok(a) => a,
            Err(e) => return message(400, &e.message),
        };
        let id = ask.conversation_id.clone().unwrap_or_default();
        return match finish(mgr, &ask, &answer, &id, false, &mut response) {
            Ok(()) => json(200, &response),
            Err(e) => message(400, &e.message),
        };
    }
    let (id, created_in_advance) = match &ask.conversation_id {
        Some(id) => (id.clone(), false),
        None => (ts_engine::conversation::uuid4(), true),
    };
    let (provider, url, body, headers) = match cmodel.answer_stream_request(&context, &prompt, &ask.model) {
        Ok(r) => r,
        Err(e) => return message(400, &e.message),
    };
    match open_stream(&url, &body, &headers) {
        Err((status, body)) => message(400, &model::stream_error(provider, status, &body).message),
        Ok(upstream) => {
            let mgr = mgr.clone();
            stream_response(provider, upstream, id.clone(), move |answer| {
                let mut response = response;
                finish(&mgr, &ask, &answer, &id, created_in_advance, &mut response)?;
                Ok(response)
            })
        }
    }
}
