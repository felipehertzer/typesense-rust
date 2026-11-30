//! v31 `ConversationModel` and its providers (src/conversation_model.cpp): `openai`, `cloudflare`, `vllm`,
//! `google` (Gemini) and `azure`. A model's config is validated (a call to it for all but Azure), answers a
//! question over the search's documents (whole, or streamed as server-sent events), and rewrites a follow-up
//! question with the conversation so far.
//!
//! The calls go through the proxy (`RemoteEmbedder::call_remote_api` → `HttpProxy::send`: the 30 s cache and
//! the retries), Azure's answer and every stream straight to the model, as in v31.
//!
//! Deviations from v31: where v31 `throw`s an `Option` out of `get_answer` (a timeout, a non-200 answer,
//! a body that is not JSON) the request gets that error; vLLM's validation reads the chat call's own error (v31
//! reads the model list's); a remote error whose `message` is not a string is reported as the body, not thrown.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;

use serde_json::{Map, Value, json};
use ts_schema::{ApiError, ApiResult};

use crate::http_proxy::{Proxy, ProxyReq};

/// The prompt markers v31 joins the documents and the question with.
const DATA_STR: &str = "<Data>\n";
const QUESTION_STR: &str = "\n\n<Question>\n";
const ANSWER_STR: &str = "\n\n<Answer>";
/// `ConversationModel::CONVERSATION_HISTORY`, `QUESTION`, `STANDALONE_QUESTION_PROMPT`.
const CONVERSATION_HISTORY: &str = "\n\n<Conversation history>\n";
const QUESTION: &str = "\n\n<Question>\n";
/// The providers' own standalone prompts (raw strings in v31, indentation included).
const STANDALONE_QUESTION_PROMPT: &str = "\n            Rewrite the follow-up question on top of a human-assistant conversation history as a standalone question that encompasses all pertinent context.\n        ";
const CF_STANDALONE_QUESTION_PROMPT: &str = "\n            Rewrite the follow-up question on top of a human-assistant conversation history as a standalone question that encompasses all pertinent context.Use 1024 characters maximum.\n        ";
/// Cloudflare's prompt markers.
const CF_CONTEXT_INFO: &str = "Context information is below.\n";
const CF_SPLITTER_STR: &str = "---------------------\n";
const CF_QUERY_STR: &str = "Given the context information and not prior knowledge, answer the query. Context is JSON format, do not return data directly, answer like a human assistant.\nQuery: ";
const CF_ANSWER_STR: &str = "\n\nAnswer:\n";
const GEMINI_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models/";
/// `HttpProxy::default_timeout_ms`.
const STREAM_TIMEOUT_MS: u64 = 60_000;

/// A model namespace v31 answers with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    OpenAi,
    Cloudflare,
    Vllm,
    Gemini,
    Azure,
}

fn bad(m: impl Into<String>) -> ApiError {
    ApiError::new(400, m)
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// `get_model_namespace`: before the first `/`, empty without one.
fn namespace(name: &str) -> &str {
    name.find('/').map_or("", |i| &name[..i])
}

/// `EmbedderManager::get_model_name_without_namespace`: after the first `/` (the whole name without one).
fn bare_name(name: &str) -> &str {
    name.find('/').map_or(name, |i| &name[i + 1..])
}

fn model_name(cfg: &Value) -> &str {
    str_of(cfg, "model_name")
}

impl Provider {
    pub fn of(cfg: &Value) -> ApiResult<Provider> {
        let ns = namespace(model_name(cfg));
        match ns {
            "openai" => Ok(Provider::OpenAi),
            "cloudflare" => Ok(Provider::Cloudflare),
            "vllm" => Ok(Provider::Vllm),
            "google" => Ok(Provider::Gemini),
            "azure" => Ok(Provider::Azure),
            _ => Err(bad(format!("Model namespace {ns} is not supported."))),
        }
    }
}

/// nlohmann `dump(0)`: a newline after each element, no indentation.
pub fn dump0(v: &Value) -> String {
    ts_json::to_string_pretty(v, 0)
}

/// A remote answer: `(status, body)`.
type Reply = (u16, String);

/// `RemoteEmbedder::call_remote_api(method, url, body, …, headers)`: through the proxy (`POST_STREAM` answers
/// `{"response": [chunks]}`).
fn call_remote_api(proxy: &Proxy, method: &str, url: &str, body: &str, headers: &BTreeMap<String, String>) -> Reply {
    let res = proxy.send(ProxyReq {
        url: url.to_string(),
        method: method.to_string(),
        body: body.to_string(),
        headers: headers.clone(),
        ssl_verify: true,
    });
    (res.status, String::from_utf8_lossy(&res.body).into_owned())
}

/// `HttpClient::post_response_verified` (Azure's answer): straight to the model; a timeout is 408, no answer 500.
fn post_verified(url: &str, body: &str, headers: &BTreeMap<String, String>, timeout_ms: u64) -> Reply {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_millis(timeout_ms)))
        .timeout_connect(Some(Duration::from_millis(4000)))
        .build()
        .into();
    let mut req = agent.post(url);
    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }
    match req.send(body) {
        Ok(mut res) => {
            (res.status().as_u16(), res.body_mut().with_config().limit(u64::MAX).read_to_string().unwrap_or_default())
        }
        Err(ureq::Error::Timeout(_)) => (408, String::new()),
        Err(_) => (500, String::new()),
    }
}

fn json_headers() -> BTreeMap<String, String> {
    BTreeMap::from([("Content-Type".to_string(), "application/json".to_string())])
}

fn bearer(headers: &mut BTreeMap<String, String>, key: &str) {
    headers.insert("Authorization".into(), format!("Bearer {key}"));
}

/// `error.message` of an OpenAI-style error body, when it is there.
fn error_message(body: &str) -> Option<String> {
    let j: Value = serde_json::from_str(body).ok()?;
    let m = j.get("error")?.get("message")?;
    Some(m.as_str().map_or_else(|| ts_json::to_string(m), str::to_string))
}

/// The OpenAI-style error of a non-200 answer (`OpenAI API error: <message>`, else the body).
fn openai_style_error(who: &str, body: &str) -> ApiError {
    bad(format!("{who} API error: {}", error_message(body).unwrap_or_else(|| body.to_string())))
}

/// `choices[0].message.content` of a chat answer.
fn chat_content(body: &str, malformed: &str) -> ApiResult<String> {
    let j: Value = serde_json::from_str(body).map_err(|_| bad(malformed))?;
    let choice = j.get("choices").and_then(Value::as_array).and_then(|c| c.first()).ok_or_else(|| bad(malformed))?;
    let content = choice.get("message").and_then(|m| m.get("content")).ok_or_else(|| bad(malformed))?;
    Ok(content.as_str().map_or_else(|| ts_json::to_string(content), str::to_string))
}

fn messages(system_prompt: &str, content: String) -> Value {
    let mut m = Vec::new();
    if !system_prompt.is_empty() {
        m.push(json!({"role": "system", "content": system_prompt}));
    }
    m.push(json!({"role": "user", "content": content}));
    Value::Array(m)
}

/// `OpenAIConversationModel::get_openai_url`: `openai_url` without its trailing `/`, else OpenAI's.
fn openai_url(cfg: &Value) -> ApiResult<String> {
    match cfg.get("openai_url") {
        None => Ok("https://api.openai.com".into()),
        Some(Value::String(u)) => Ok(u.strip_suffix('/').unwrap_or(u).to_string()),
        Some(_) => Err(bad("Property `openai_url` is not a string.")),
    }
}

/// `get_openai_path`: `openai_path` with a leading `/`, else `/v1/chat/completions`.
fn openai_path(cfg: &Value) -> ApiResult<String> {
    match cfg.get("openai_path") {
        None => Ok("/v1/chat/completions".into()),
        Some(Value::String(p)) if !p.is_empty() && !p.starts_with('/') => Ok(format!("/{p}")),
        Some(Value::String(p)) => Ok(p.clone()),
        Some(_) => Err(bad("Property `openai_path` is not a string.")),
    }
}

fn openai_endpoint(cfg: &Value) -> ApiResult<String> {
    Ok(format!("{}{}", openai_url(cfg)?, openai_path(cfg)?))
}

/// vLLM's `/v1/models` and `/v1/chat/completions` under `vllm_url`.
fn vllm_url(cfg: &Value, path: &str) -> String {
    let base = str_of(cfg, "vllm_url");
    if base.ends_with('/') { format!("{base}{path}") } else { format!("{base}/{path}") }
}

fn cf_url(cfg: &Value) -> String {
    format!(
        "https://api.cloudflare.com/client/v4/accounts/{}/ai/run/{}",
        str_of(cfg, "account_id"),
        bare_name(model_name(cfg))
    )
}

/// 400 "`what` is not provided" without `key` in `cfg`, "… is not a string" when it is something else.
fn require_string(cfg: &Value, key: &str, what: &str) -> ApiResult<()> {
    match cfg.get(key) {
        None => Err(bad(format!("{what} is not provided"))),
        Some(v) if !v.is_string() => Err(bad(format!("{what} is not a string"))),
        Some(_) => Ok(()),
    }
}

/// `get_gemini_url`: the model's `generateContent` (or `streamGenerateContent`) with the key.
fn gemini_url(cfg: &Value, stream: bool) -> ApiResult<String> {
    require_string(cfg, "model_name", "Gemini model name")?;
    require_string(cfg, "api_key", "Gemini API key")?;
    let suffix = if stream { ":streamGenerateContent" } else { ":generateContent" };
    Ok(format!("{GEMINI_URL}{}{suffix}?key={}", bare_name(model_name(cfg)), str_of(cfg, "api_key")))
}

fn gemini_text(body: &str) -> ApiResult<String> {
    let j: Value = serde_json::from_str(body).map_err(|_| bad("Got malformed response from Gemini API."))?;
    j.pointer("/candidates/0/content/parts/0/text")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| bad("Got malformed response from Gemini API."))
}

fn gemini_error(body: &str) -> ApiError {
    match serde_json::from_str::<Value>(body) {
        Ok(j) if j.get("error").is_some() => bad(format!(
            "Gemini API error: {}",
            j.pointer("/error/message")
                .map_or_else(|| body.to_string(), |m| m.as_str().map_or_else(|| ts_json::to_string(m), str::to_string))
        )),
        _ => bad(format!("Gemini API error: {body}")),
    }
}

/// Cloudflare's error answer: `errors[0].message`, else the body.
fn cf_error(body: &str) -> ApiError {
    match serde_json::from_str::<Value>(body) {
        Ok(j) => match j.get("errors").and_then(Value::as_array).and_then(|e| e.first()) {
            Some(e) => {
                bad(format!("Cloudflare API error: {}", e.get("message").and_then(Value::as_str).unwrap_or_default()))
            }
            None => bad(format!("Cloudflare API error: {body}")),
        },
        Err(_) => bad(format!("Cloudflare API error: {body}")),
    }
}

/// The error of a non-200 Cloudflare `POST_STREAM` answer (`{"response": ["<body>"]}`).
fn cf_stream_error(body: &str) -> ApiError {
    let Ok(j) = serde_json::from_str::<Value>(body) else { return bad(format!("Cloudflare API error: {body}")) };
    let Some(first) = j.get("response").and_then(Value::as_array).and_then(|r| r.first()) else {
        return bad(format!("Cloudflare API error: {body}"));
    };
    let Some(inner) = first.as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()) else {
        return bad(format!("Cloudflare API error: {body}"));
    };
    match inner.get("errors").and_then(Value::as_array).and_then(|e| e.first()) {
        Some(e) => {
            bad(format!("Cloudflare API error: {}", e.get("message").and_then(Value::as_str).unwrap_or_default()))
        }
        None => bad(format!("Cloudflare API error: {}", dump0(&inner))),
    }
}

/// A vLLM error answer: its `message`, or the whole body.
fn vllm_error(body: &str) -> ApiError {
    match serde_json::from_str::<Value>(body).ok().and_then(|j| j.get("message").cloned()) {
        Some(m) => {
            bad(format!("vLLM API error: {}", m.as_str().map_or_else(|| ts_json::to_string(&m), str::to_string)))
        }
        None => bad(format!("vLLM API error: {body}")),
    }
}

/// v31 `CFConversationModel::parse_stream_response`: the `response` of each `data: …` event of the chunks.
pub fn cf_parse_stream_response(body: &str) -> ApiResult<String> {
    let malformed = || bad("Got malformed response from Cloudflare API.");
    let j: Value = serde_json::from_str(body).map_err(|_| malformed())?;
    let lines = j.get("response").and_then(Value::as_array).ok_or_else(malformed)?;
    let re = regex::Regex::new(r"data: (.*?)\n\n").expect("static regex");
    let mut out = String::new();
    for line in lines {
        let line = line.as_str().ok_or_else(malformed)?;
        for m in re.captures_iter(line) {
            let event = &m[1];
            if event.contains("[DONE]") {
                break;
            }
            let ev: Value = serde_json::from_str(event).map_err(|_| malformed())?;
            match ev.get("response") {
                None | Some(Value::Null) => {}
                Some(Value::String(s)) => out.push_str(s),
                Some(_) => return Err(malformed()),
            }
        }
    }
    Ok(out)
}

/// The conversation model calls, through the server's proxy.
pub struct ConversationModel<'a> {
    pub proxy: &'a Proxy,
}

impl ConversationModel<'_> {
    /// The provider checks of v31 `validate_model`, with the call to the model.
    pub fn validate_provider(&self, cfg: &Value) -> ApiResult<()> {
        let ns = namespace(model_name(cfg));
        match ns {
            "openai" => self.validate_openai(cfg),
            "cloudflare" => self.validate_cf(cfg),
            "vllm" => self.validate_vllm(cfg),
            "google" => self.validate_gemini(cfg),
            "azure" => {
                if cfg.get("api_key").is_none() {
                    return Err(bad("api_key is required for Azure models"));
                }
                if cfg.get("url").is_none() {
                    return Err(bad("url is required for Azure models"));
                }
                Ok(())
            }
            _ => Err(bad(format!("Model namespace `{ns}` is not supported."))),
        }
    }

    fn validate_openai(&self, cfg: &Value) -> ApiResult<()> {
        require_string(cfg, "api_key", "API key")?;
        let url = openai_endpoint(cfg)?;
        let mut headers = json_headers();
        bearer(&mut headers, str_of(cfg, "api_key"));
        let body = json!({"model": bare_name(model_name(cfg)), "messages": [{"role": "user", "content": "hello"}]});
        let (status, res) = call_remote_api(self.proxy, "POST", &url, &ts_json::to_string(&body), &headers);
        match status {
            408 => Err(ApiError::new(408, "OpenAI API timeout.")),
            200 => Ok(()),
            _ => Err(openai_style_error("OpenAI", &res)),
        }
    }

    fn validate_cf(&self, cfg: &Value) -> ApiResult<()> {
        require_string(cfg, "api_key", "API key")?;
        require_string(cfg, "account_id", "Account ID")?;
        let mut headers = json_headers();
        bearer(&mut headers, str_of(cfg, "api_key"));
        let body = json!({"messages": [{"role": "user", "content": "hello"}]});
        let (status, res) = call_remote_api(self.proxy, "POST", &cf_url(cfg), &ts_json::to_string(&body), &headers);
        match status {
            408 => Err(ApiError::new(408, "Cloudflare API timeout.")),
            200 => Ok(()),
            _ => Err(cf_error(&res)),
        }
    }

    fn validate_vllm(&self, cfg: &Value) -> ApiResult<()> {
        require_string(cfg, "vllm_url", "vLLM URL")?;
        let mut headers = BTreeMap::new();
        if let Some(k) = cfg.get("api_key") {
            let Some(k) = k.as_str() else { return Err(bad("API key is not a string")) };
            bearer(&mut headers, k);
        }
        let (status, res) = call_remote_api(self.proxy, "GET", &vllm_url(cfg, "v1/models"), "", &headers);
        match status {
            408 => return Err(ApiError::new(408, "vLLM API timeout.")),
            200 => {}
            _ => return Err(vllm_error(&res)),
        }
        let Ok(models) = serde_json::from_str::<Value>(&res) else {
            return Err(bad("Got malformed response from vLLM API."));
        };
        let bare = bare_name(model_name(cfg));
        let found = models
            .get("data")
            .and_then(Value::as_array)
            .is_some_and(|d| d.iter().any(|m| m.get("id").and_then(Value::as_str) == Some(bare)));
        if !found {
            return Err(bad("Property `model_name` is not a valid vLLM model."));
        }
        headers.insert("Content-Type".into(), "application/json".into());
        let body = json!({"model": bare, "messages": [{"role": "user", "content": "hello"}]});
        let (status, chat) = call_remote_api(
            self.proxy,
            "POST",
            &vllm_url(cfg, "v1/chat/completions"),
            &ts_json::to_string(&body),
            &headers,
        );
        match status {
            408 => Err(ApiError::new(408, "vLLM API timeout.")),
            200 => Ok(()),
            _ => Err(vllm_error(&chat)),
        }
    }

    fn validate_gemini(&self, cfg: &Value) -> ApiResult<()> {
        let url = gemini_url(cfg, false)?;
        let body = json!({"contents": {"parts": [{"text": "hello"}]}});
        let (status, res) = call_remote_api(self.proxy, "POST", &url, &ts_json::to_string(&body), &json_headers());
        match status {
            408 => Err(ApiError::new(408, "Gemini API timeout.")),
            200 if serde_json::from_str::<Value>(&res).is_ok() => Ok(()),
            200 => Err(bad("Got malformed response from Gemini API.")),
            _ => Err(gemini_error(&res)),
        }
    }

    /// One OpenAI chat completion `body`: the answer's text.
    fn openai_chat(&self, cfg: &Value, body: &Value) -> ApiResult<String> {
        let mut headers = json_headers();
        bearer(&mut headers, str_of(cfg, "api_key"));
        let (status, res) =
            call_remote_api(self.proxy, "POST", &openai_endpoint(cfg)?, &ts_json::to_string(body), &headers);
        match status {
            408 => Err(bad("OpenAI API timeout.")),
            200 => chat_content(&res, "Got malformed response from OpenAI API."),
            _ => Err(openai_style_error("OpenAI", &res)),
        }
    }

    /// One vLLM chat completion `body` (the `api_key` is optional): the answer's text.
    fn vllm_chat(&self, cfg: &Value, body: &Value) -> ApiResult<String> {
        let mut headers = json_headers();
        if let Some(k) = cfg.get("api_key").and_then(Value::as_str) {
            bearer(&mut headers, k);
        }
        let (status, res) = call_remote_api(
            self.proxy,
            "POST",
            &vllm_url(cfg, "v1/chat/completions"),
            &ts_json::to_string(body),
            &headers,
        );
        match status {
            408 => Err(bad("vLLM API timeout.")),
            200 => chat_content(&res, "Got malformed response from OpenAI API."),
            _ => Err(vllm_error(&res)),
        }
    }

    /// One Gemini `generateContent` `body`: the answer's text.
    fn gemini_chat(&self, cfg: &Value, body: &Value) -> ApiResult<String> {
        let url = gemini_url(cfg, false)?;
        let (status, res) = call_remote_api(self.proxy, "POST", &url, &ts_json::to_string(body), &json_headers());
        match status {
            408 => Err(bad("Gemini API timeout.")),
            200 => gemini_text(&res),
            _ => Err(gemini_error(&res)),
        }
    }

    /// v31 `run_input_guardrail`: with an `input_guardrail_prompt`, the model must answer `SAFE` first.
    fn run_input_guardrail(&self, prompt: &str, cfg: &Value) -> ApiResult<()> {
        let Some(guardrail) = cfg.get("input_guardrail_prompt") else { return Ok(()) };
        let context = format!(
            "\n            You are an AI assistant that helps people find information.\n            Your task is to determine if the user's question is safe and appropriate to answer. Use these instructions to guide your decision:\n            \" {}\n            If the question is safe and appropriate, respond with \\\"SAFE\\\".\n            If the question is not safe or appropriate, respond with \\\"UNSAFE\\\".\n            Only respond with \\\"SAFE\\\" or \\\"UNSAFE\\\", nothing else.",
            guardrail.as_str().unwrap_or_default()
        );
        let mut copy = cfg.clone();
        if let Value::Object(o) = &mut copy {
            o.remove("input_guardrail_prompt");
        }
        let answer = self.get_answer(&context, prompt, &copy)?;
        if answer.trim().to_uppercase() != "SAFE" {
            return Err(bad("The question was deemed unsafe or inappropriate to answer."));
        }
        Ok(())
    }

    /// v31 `ConversationModel::get_answer`: the guardrail, then the provider's answer.
    pub fn get_answer(&self, context: &str, prompt: &str, cfg: &Value) -> ApiResult<String> {
        let provider = Provider::of(cfg)?;
        self.run_input_guardrail(prompt, cfg)?;
        let system_prompt = cfg.get("system_prompt").and_then(Value::as_str).unwrap_or_default();
        match provider {
            Provider::OpenAi => self.openai_chat(
                cfg,
                &json!({"model": bare_name(model_name(cfg)), "messages": messages(system_prompt, format!("{DATA_STR}{context}{QUESTION_STR}{prompt}{ANSWER_STR}"))}),
            ),
            Provider::Vllm => self.vllm_chat(
                cfg,
                &json!({"model": bare_name(model_name(cfg)), "messages": messages(system_prompt, format!("{DATA_STR}{context}{QUESTION_STR}{prompt}{ANSWER_STR}"))}),
            ),
            Provider::Cloudflare => {
                let mut headers = json_headers();
                bearer(&mut headers, str_of(cfg, "api_key"));
                let content = format!("{CF_CONTEXT_INFO}{CF_SPLITTER_STR}{context}{CF_QUERY_STR}{prompt}{CF_ANSWER_STR}");
                let body = json!({"messages": messages(system_prompt, content), "stream": true});
                let (status, res) = call_remote_api(self.proxy, "POST_STREAM", &cf_url(cfg), &ts_json::to_string(&body), &headers);
                match status {
                    408 => Err(bad("Cloudflare API timeout.")),
                    200 => cf_parse_stream_response(&res),
                    _ => Err(cf_stream_error(&res)),
                }
            }
            Provider::Gemini => {
                let mut body = Map::new();
                if !system_prompt.is_empty() {
                    body.insert("system_instruction".into(), json!({"parts": [{"text": system_prompt}]}));
                }
                body.insert("contents".into(), json!({"parts": [{"text": format!("{DATA_STR}{context}{QUESTION_STR}{prompt}{ANSWER_STR}")}]}));
                self.gemini_chat(cfg, &Value::Object(body))
            }
            Provider::Azure => {
                let Some(url) = cfg.get("url") else { return Err(bad("url is required for Azure models")) };
                let mut headers = json_headers();
                headers.insert("api-key".into(), str_of(cfg, "api_key").to_string());
                let body = json!({"model": bare_name(model_name(cfg)), "messages": messages(system_prompt, format!("{context}{prompt}"))});
                // v31 gives this call `post_response_verified`'s default 4 s, too short for an answer; Rust allows
                // the proxy's 60 s.
                let (status, res) = post_verified(url.as_str().unwrap_or_default(), &ts_json::to_string(&body), &headers, STREAM_TIMEOUT_MS);
                if status != 200 {
                    return Err(ApiError::new(status, format!("Failed to get response from Azure API: {res}")));
                }
                let Ok(j) = serde_json::from_str::<Value>(&res) else {
                    return Err(ApiError::new(500, "Failed to parse Azure API response: invalid JSON"));
                };
                match j.pointer("/choices/0/message/content") {
                    Some(c) => Ok(c.as_str().map_or_else(|| ts_json::to_string(c), str::to_string)),
                    None => Err(ApiError::new(500, "Invalid response format from Azure API")),
                }
            }
        }
    }

    /// v31 `get_standalone_question`: the follow-up rewritten with the conversation so far, the conversation cut
    /// from the front to what `max_bytes` leaves.
    pub fn get_standalone_question(&self, history: &Value, question: &str, cfg: &Value) -> ApiResult<String> {
        let provider = Provider::of(cfg)?;
        let prompt =
            if provider == Provider::Cloudflare { CF_STANDALONE_QUESTION_PROMPT } else { STANDALONE_QUESTION_PROMPT };
        // v31 counts the provider's own prompt (its static hides the base class's).
        let min_required = CONVERSATION_HISTORY.len() + QUESTION.len() + prompt.len() + question.len();
        let max_bytes = cfg.get("max_bytes").and_then(Value::as_u64).unwrap_or(0) as usize;
        if max_bytes < min_required {
            return Err(bad("Max bytes is not enough to generate standalone question."));
        }
        let conversation = history.get("conversation").cloned().unwrap_or(Value::Null);
        let truncated = match super::truncate_conversation(conversation, max_bytes - min_required) {
            Ok(t) => t,
            Err(e) if matches!(provider, Provider::OpenAi | Provider::Azure) => return Err(bad(e.message)),
            Err(_) => return Err(bad("Conversation history is not valid")),
        };
        let mut text = prompt.to_string();
        if provider == Provider::OpenAi || provider == Provider::Azure {
            text.push_str(CONVERSATION_HISTORY);
        }
        if provider == Provider::Gemini {
            text.push_str(CONVERSATION_HISTORY);
        }
        for m in truncated.as_array().into_iter().flatten() {
            if provider != Provider::Azure && m.get("user").is_none() && m.get("assistant").is_none() {
                return Err(bad("Conversation history is not valid"));
            }
            text.push_str(&if provider == Provider::Gemini { ts_json::to_string(m) } else { dump0(m) });
            text.push('\n');
        }
        let _ = write!(text, "\n\n<Question>\n{question}\n\n<Standalone question>\n");
        match provider {
            Provider::OpenAi => self.openai_chat(
                cfg,
                &json!({"model": bare_name(model_name(cfg)), "messages": [{"role": "user", "content": text}]}),
            ),
            Provider::Vllm => self.vllm_chat(
                cfg,
                &json!({"model": bare_name(model_name(cfg)), "messages": [{"role": "user", "content": text}]}),
            ),
            Provider::Cloudflare => {
                let mut headers = json_headers();
                bearer(&mut headers, str_of(cfg, "api_key"));
                let body = json!({"messages": [{"role": "user", "content": text}], "stream": true});
                let (status, res) =
                    call_remote_api(self.proxy, "POST_STREAM", &cf_url(cfg), &ts_json::to_string(&body), &headers);
                match status {
                    408 => Err(bad("Cloudflare API timeout.")),
                    200 => cf_parse_stream_response(&res),
                    _ => Err(
                        match serde_json::from_str::<Value>(&res).ok().and_then(|j| {
                            j.get("response")
                                .and_then(Value::as_str)
                                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                        }) {
                            Some(inner) => {
                                match inner.get("errors").and_then(Value::as_array).and_then(|e| e.first()) {
                                    Some(e) => bad(format!(
                                        "Cloudflare API error: {}",
                                        e.get("message").and_then(Value::as_str).unwrap_or_default()
                                    )),
                                    None => bad(format!("Cloudflare API error: {}", dump0(&inner))),
                                }
                            }
                            None => bad(format!("Cloudflare API error: {res}")),
                        },
                    ),
                }
            }
            Provider::Gemini => self.gemini_chat(cfg, &json!({"contents": {"parts": [{"text": text}]}})),
            Provider::Azure => {
                let Some(url) = cfg.get("url") else { return Err(bad("url is required for Azure models")) };
                let mut headers = json_headers();
                headers.insert("api-key".into(), str_of(cfg, "api_key").to_string());
                let body =
                    json!({"model": bare_name(model_name(cfg)), "messages": [{"role": "user", "content": text}]});
                let (status, res) = call_remote_api(
                    self.proxy,
                    "POST",
                    url.as_str().unwrap_or_default(),
                    &ts_json::to_string(&body),
                    &headers,
                );
                match status {
                    408 => Err(bad("Azure API timeout.")),
                    200 => chat_content(&res, "Got malformed response from Azure API."),
                    _ => Err(openai_style_error("Azure", &res)),
                }
            }
        }
    }

    /// The request a streamed answer makes (v31 `get_answer_stream` of each provider), after the guardrail.
    pub fn answer_stream_request(
        &self,
        context: &str,
        prompt: &str,
        cfg: &Value,
    ) -> ApiResult<(Provider, String, String, BTreeMap<String, String>)> {
        let provider = Provider::of(cfg)?;
        self.run_input_guardrail(prompt, cfg)?;
        let system_prompt = cfg.get("system_prompt").and_then(Value::as_str).unwrap_or_default();
        let question = format!("{DATA_STR}{context}{QUESTION_STR}{prompt}{ANSWER_STR}");
        let mut headers = json_headers();
        let (url, body) = match provider {
            Provider::OpenAi => {
                bearer(&mut headers, str_of(cfg, "api_key"));
                (
                    openai_endpoint(cfg)?,
                    json!({"model": bare_name(model_name(cfg)), "messages": messages(system_prompt, question), "stream": true}),
                )
            }
            Provider::Vllm => {
                if let Some(k) = cfg.get("api_key").and_then(Value::as_str) {
                    bearer(&mut headers, k);
                }
                (
                    vllm_url(cfg, "v1/chat/completions"),
                    json!({"model": bare_name(model_name(cfg)), "messages": messages(system_prompt, question), "stream": true}),
                )
            }
            Provider::Cloudflare => {
                bearer(&mut headers, str_of(cfg, "api_key"));
                let content =
                    format!("{CF_CONTEXT_INFO}{CF_SPLITTER_STR}{context}{CF_QUERY_STR}{prompt}{CF_ANSWER_STR}");
                (cf_url(cfg), json!({"messages": messages(system_prompt, content), "stream": true}))
            }
            Provider::Gemini => {
                let mut body = Map::new();
                if !system_prompt.is_empty() {
                    body.insert("system_instruction".into(), json!({"parts": [{"text": system_prompt}]}));
                }
                body.insert("contents".into(), json!({"parts": [{"text": question}]}));
                (gemini_url(cfg, true)?, Value::Object(body))
            }
            Provider::Azure => {
                headers.insert("api-key".into(), str_of(cfg, "api_key").to_string());
                (str_of(cfg, "url").to_string(), json!({"messages": messages(system_prompt, question), "stream": true}))
            }
        };
        Ok((provider, url, ts_json::to_string(&body), headers))
    }
}

/// The error a failed stream ends with (each provider's `get_answer_stream` after a non-200 answer).
pub fn stream_error(provider: Provider, status: u16, body: &str) -> ApiError {
    match provider {
        Provider::OpenAi => openai_style_error("OpenAI", body),
        Provider::Vllm => {
            if status == 408 {
                return bad("vLLM API timeout.");
            }
            vllm_error(body)
        }
        Provider::Cloudflare => {
            if status == 408 {
                return bad("Cloudflare API timeout.");
            }
            cf_stream_error(body)
        }
        Provider::Gemini => gemini_error(body),
        Provider::Azure => match error_message(body) {
            Some(m) => bad(format!("Azure API error: {m}")),
            None => bad(format!("Azure API error: {body}")),
        },
    }
}

/// `format_question` / `format_answer`: `{"user": …}` / `{"assistant": …}`; Azure `{"role", "content"}`.
pub fn format_message(cfg: &Value, message: &str, answer: bool) -> ApiResult<Value> {
    let provider = Provider::of(cfg)?;
    let role = if answer { "assistant" } else { "user" };
    Ok(if provider == Provider::Azure { json!({"content": message, "role": role}) } else { json!({ role: message }) })
}

/// `get_minimum_required_bytes`: the provider's prompt markers.
pub fn minimum_required_bytes(cfg: &Value) -> ApiResult<usize> {
    Ok(match Provider::of(cfg)? {
        Provider::Cloudflare => {
            CF_CONTEXT_INFO.len() + CF_SPLITTER_STR.len() + CF_QUERY_STR.len() + CF_ANSWER_STR.len()
        }
        _ => DATA_STR.len() + QUESTION_STR.len() + ANSWER_STR.len(),
    })
}

/// The state of one streamed answer (v31 `async_conversation_t`): the event bytes not yet complete and the
/// answer so far.
#[derive(Debug, Default, Clone)]
pub struct StreamState {
    pub conversation_id: String,
    pub remainder: String,
    pub response: String,
    /// Azure ends its stream itself (a `stop` finish reason).
    pub done: bool,
}

/// `find_next_sse_delimiter`: the first `\n\n` or `\r\n\r\n`.
fn next_sse_delimiter(buf: &str, start: usize) -> Option<(usize, usize)> {
    let lf = buf[start..].find("\n\n").map(|i| i + start);
    let crlf = buf[start..].find("\r\n\r\n").map(|i| i + start);
    match (lf, crlf) {
        (None, None) => None,
        (Some(l), None) => Some((l, 2)),
        (Some(l), Some(c)) if l < c => Some((l, 2)),
        (_, Some(c)) => Some((c, 4)),
    }
}

/// `consume_sse_payloads`: the `data:` payloads of the complete events (several `data:` lines of one event
/// joined by newlines); an incomplete event stays for the next chunk.
fn consume_sse_payloads(state: &mut StreamState, chunk: &str) -> Vec<String> {
    state.remainder.push_str(chunk);
    let mut payloads = Vec::new();
    let mut cursor = 0;
    while cursor < state.remainder.len() {
        let Some((end, len)) = next_sse_delimiter(&state.remainder, cursor) else { break };
        let event = &state.remainder[cursor..end];
        cursor = end + len;
        let mut payload = String::new();
        let mut found = false;
        for line in event.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if let Some(rest) = line.strip_prefix("data:") {
                let rest = rest.strip_prefix(' ').unwrap_or(rest);
                if found {
                    payload.push('\n');
                }
                payload.push_str(rest);
                found = true;
            }
        }
        if found {
            payloads.push(payload);
        }
    }
    if cursor > 0 {
        state.remainder.drain(..cursor);
    }
    payloads
}

/// `append_message_event`: `data: {"conversation_id", "message"}`.
fn message_event(conversation_id: &str, message: &str) -> String {
    if message.is_empty() {
        return String::new();
    }
    format!("data: {}\n\n", ts_json::to_string(&json!({"conversation_id": conversation_id, "message": message})))
}

/// `consume_gemini_stream_objects`: the complete JSON objects of Gemini's streamed array; a chunk that is not
/// the array's text is dropped.
fn consume_gemini_objects(state: &mut StreamState, chunk: &str) -> Vec<String> {
    state.remainder.push_str(chunk);
    let b = state.remainder.as_bytes();
    let mut objects = Vec::new();
    let mut cursor = 0;
    let mut malformed = false;
    while cursor < b.len() {
        while cursor < b.len() && (matches!(b[cursor], b'[' | b']' | b',') || b[cursor].is_ascii_whitespace()) {
            cursor += 1;
        }
        if cursor >= b.len() {
            break;
        }
        if b[cursor] != b'{' {
            malformed = true;
            break;
        }
        let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
        let mut end = None;
        for (i, &c) in b.iter().enumerate().skip(cursor) {
            if escaped {
                escaped = false;
                continue;
            }
            if c == b'\\' && in_string {
                escaped = true;
                continue;
            }
            if c == b'"' {
                in_string = !in_string;
                continue;
            }
            if in_string {
                continue;
            }
            if c == b'{' {
                depth += 1;
            } else if c == b'}' {
                depth -= 1;
                if depth == 0 {
                    end = Some(i);
                    break;
                }
            }
        }
        let Some(end) = end else { break };
        objects.push(state.remainder[cursor..=end].to_string());
        cursor = end + 1;
    }
    if cursor > 0 {
        state.remainder.drain(..cursor);
    } else if malformed {
        eprintln!("Malformed Gemini stream chunk: {}", state.remainder);
        state.remainder.clear();
    }
    objects
}

/// v31 `async_res_write_callback` of each provider: a chunk of the model's stream becomes the events sent to
/// the client (`data: {"conversation_id", "message"}`, then `data: [DONE]`), the answer kept in `state`.
pub fn write_callback(provider: Provider, state: &mut StreamState, chunk: &str) -> String {
    let mut parsed = String::new();
    let mut found_done = false;
    match provider {
        Provider::OpenAi | Provider::Vllm | Provider::Cloudflare => {
            for payload in consume_sse_payloads(state, chunk) {
                if payload.contains("[DONE]") {
                    found_done = true;
                    continue;
                }
                let Ok(j) = serde_json::from_str::<Value>(&payload) else {
                    eprintln!("Response: {payload}");
                    continue;
                };
                let piece = if provider == Provider::Cloudflare {
                    j.get("response")
                } else {
                    j.pointer("/choices/0/delta/content")
                };
                match piece {
                    Some(Value::String(s)) => parsed.push_str(s),
                    Some(Value::Null) | None => {}
                    Some(_) => eprintln!("Response: {payload}"),
                }
            }
        }
        Provider::Gemini => {
            for object in consume_gemini_objects(state, chunk) {
                let Ok(j) = serde_json::from_str::<Value>(&object) else { continue };
                let Some(candidate) = j.get("candidates").and_then(Value::as_array).and_then(|c| c.first()) else {
                    continue;
                };
                let Some(text) = candidate.pointer("/content/parts/0/text").and_then(Value::as_str) else { continue };
                parsed.push_str(text);
                if candidate.get("finishReason").and_then(Value::as_str) == Some("STOP") {
                    found_done = true;
                }
            }
            let mut out = String::new();
            if !parsed.is_empty() {
                out = message_event(&state.conversation_id, &parsed);
                state.response.push_str(&parsed);
            }
            if found_done {
                out.push_str("data: [DONE]\n\n");
            }
            return out;
        }
        Provider::Azure => {
            for payload in consume_sse_payloads(state, chunk) {
                if payload.contains("[DONE]") {
                    found_done = true;
                    continue;
                }
                if payload.is_empty() || payload == "{}" {
                    continue;
                }
                let Ok(j) = serde_json::from_str::<Value>(&payload) else {
                    eprintln!("Azure callback: Failed to parse JSON: {payload}");
                    continue;
                };
                let choices = j.get("choices").and_then(Value::as_array);
                if j.get("prompt_filter_results").is_some() || choices.is_some_and(Vec::is_empty) {
                    continue;
                }
                let first = choices.and_then(|c| c.first());
                if first.and_then(|c| c.get("delta")).is_some_and(|d| d.get("role").is_some()) {
                    continue;
                }
                if let Some(Value::String(s)) = first.and_then(|c| c.pointer("/delta/content")) {
                    parsed.push_str(s);
                }
                if first.and_then(|c| c.get("finish_reason")).and_then(Value::as_str) == Some("stop") {
                    found_done = true;
                }
            }
            if found_done {
                state.done = true;
            }
        }
    }
    state.response.push_str(&parsed);
    let mut out = message_event(&state.conversation_id, &parsed);
    if found_done {
        out.push_str("data: [DONE]\n\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_events_split_across_chunks() {
        let mut st = StreamState { conversation_id: "test".into(), ..Default::default() };
        let out = write_callback(
            Provider::OpenAi,
            &mut st,
            "data: {\"choices\":[{\"delta\":{\"content\":\"You\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\" can",
        );
        assert_eq!(out, "data: {\"conversation_id\":\"test\",\"message\":\"You\"}\n\n");
        let out = write_callback(Provider::OpenAi, &mut st, " define\"}}]}\n\ndata: [DONE]\n\n");
        assert_eq!(out, "data: {\"conversation_id\":\"test\",\"message\":\" can define\"}\n\ndata: [DONE]\n\n");
        assert_eq!(st.response, "You can define");
    }

    #[test]
    fn cf_stream_body() {
        let body =
            json!({"response": ["data: {\"response\":\"Hel\"}\n\ndata: {\"response\":\"lo\"}\n\ndata: [DONE]\n\n"]});
        assert_eq!(cf_parse_stream_response(&ts_json::to_string(&body)).expect("parsed"), "Hello");
    }
}
