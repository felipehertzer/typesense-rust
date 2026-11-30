//! v31 `NaturalLanguageSearchModel` (src/natural_language_search_model.cpp): validating a model's config (with a
//! test call to its API unless skipped) and asking it for search params, for the six namespaces `openai`,
//! `cloudflare`, `vllm`, `google`, `gcp` (Vertex AI, OAuth or a service account) and `azure`.
//!
//! v31 keeps its mock responses and captured requests in statics; here they belong to the model instance (one per
//! manager), so concurrent tests and servers do not share them. Deviations from v31: a non-string `api_url`
//! or a remote error whose `message` is not a string is an error answer, not an exception; the OAuth refresh body is
//! form-encoded; a private key that is not RSA is refused at validation.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{Map, Value, json};
use ts_schema::{ApiError, ApiResult};

/// `DEFAULT_TIMEOUT_MS`.
pub const DEFAULT_TIMEOUT_MS: u64 = 200_000;
/// `VALIDATION_TIMEOUT_MS`.
pub const VALIDATION_TIMEOUT_MS: u64 = 30_000;

/// A request the model sent (v31 `CapturedRequest`).
#[derive(Debug, Clone, Default)]
pub struct CapturedRequest {
    pub url: String,
    pub body: String,
    pub headers: BTreeMap<String, String>,
}

#[derive(Default)]
struct Mocks {
    use_mock: bool,
    responses: Vec<(String, i64, BTreeMap<String, String>)>,
    index: usize,
    capture: bool,
    captured: Vec<CapturedRequest>,
}

/// The natural-language search model calls, with their test hooks.
#[derive(Default)]
pub struct NlModel {
    mocks: Mutex<Mocks>,
}

fn err(code: i64, message: impl Into<String>) -> ApiError {
    ApiError::new(u16::try_from(code).unwrap_or(500), message)
}

fn bad(message: impl Into<String>) -> ApiError {
    ApiError::new(400, message)
}

fn str_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// `model_config.value(key, 0.0f)` / `get<float>()`: the number narrowed to `float`, then widened again when it
/// goes back into a JSON body (nlohmann stores a `float` as a `double`).
fn float_of(v: &Value, key: &str) -> Option<f32> {
    v.get(key).and_then(Value::as_f64).map(|f| f as f32)
}

fn float_json(f: f32) -> Value {
    json!(f64::from(f))
}

/// `get<int>()` of an integer.
fn int_of(v: &Value, key: &str) -> Option<i32> {
    let n = v.get(key)?;
    n.as_i64().map(|i| i as i32).or_else(|| n.as_u64().map(|u| u as i32))
}

fn is_integer(v: &Value) -> bool {
    v.is_i64() || v.is_u64()
}

/// `get_model_namespace`: the part before the first `/`, empty without one.
fn model_namespace(name: &str) -> &str {
    name.find('/').map_or("", |i| &name[..i])
}

/// `model_name.substr(model_name.find('/') + 1)`: everything after the first `/` (the whole name without one).
fn name_without_namespace(name: &str) -> &str {
    name.find('/').map_or(name, |i| &name[i + 1..])
}

fn model_name(cfg: &Value) -> &str {
    str_of(cfg, "model_name").unwrap_or_default()
}

fn non_empty_string(cfg: &Value, key: &str) -> bool {
    str_of(cfg, key).is_some_and(|s| !s.is_empty())
}

/// The temperature check shared by OpenAI, vLLM, Google, GCP and Azure.
fn check_temperature(cfg: &Value) -> ApiResult<()> {
    if let Some(t) = cfg.get("temperature") {
        let f = t.as_f64().map(|f| f as f32);
        if !t.is_number() || f.is_some_and(|f| !(0.0..=2.0).contains(&f)) {
            return Err(bad("Property `temperature` must be a number between 0 and 2."));
        }
    }
    Ok(())
}

fn is_model_name_boundary(name: &[u8], pos: usize) -> bool {
    pos == 0 || matches!(name[pos - 1], b'-' | b'/' | b':')
}

fn is_model_name_digit(name: &[u8], pos: usize, low: u8) -> bool {
    pos < name.len() && name[pos] >= low && name[pos] <= b'9'
}

/// v31 `is_reasoning_model_name`: `o<digit>` at a name boundary (`o1`, `o3-mini`, `ft:o4-mini:…`), or `gpt-`
/// followed by 5 or above.
pub fn is_reasoning_model_name(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("ft:") {
        let base = rest.find(':').map_or(rest, |i| &rest[..i]);
        return is_reasoning_model_name(base);
    }
    let b = name.as_bytes();
    for i in 0..b.len().saturating_sub(1) {
        if b[i] == b'o'
            && is_model_name_digit(b, i + 1, b'0')
            && is_model_name_boundary(b, i)
            && (i == 0 || i + 2 == b.len() || (i + 3 <= b.len() && is_model_name_boundary(b, i + 3)))
        {
            return true;
        }
    }
    let mut from = 0;
    while let Some(off) = name[from..].find("gpt-") {
        let pos = from + off;
        if is_model_name_digit(b, pos + 4, b'5') {
            return true;
        }
        from = pos + 1;
    }
    false
}

/// v31 `is_openai_api_host`: the URL's host (no user info, no port, lowercased) is `api.openai.com` or ends with
/// `.api.openai.com`.
pub fn is_openai_api_host(api_url: &str) -> bool {
    let start = api_url.find("://").map_or(0, |i| i + 3);
    let rest = &api_url[start..];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let mut host = &rest[..end];
    if let Some(at) = host.rfind('@') {
        host = &host[at + 1..];
    }
    if let Some(colon) = host.find(':') {
        host = &host[..colon];
    }
    let host = host.to_ascii_lowercase();
    host == "api.openai.com" || (host.len() > ".api.openai.com".len() && host.ends_with(".api.openai.com"))
}

fn is_o_series_or_gpt5_model_name(name: &str) -> bool {
    let b = name.as_bytes();
    (b.len() >= 2 && b[0] == b'o' && b[1].is_ascii_digit()) || name.contains("gpt-5")
}

/// v31 `set_chat_completion_params`: `max_completion_tokens` for reasoning models and OpenAI's own hosts, else
/// `max_tokens`; the temperature (0 when validating) unless a reasoning model has none configured.
fn set_chat_completion_params(body: &mut Map<String, Value>, cfg: &Value, max_tokens: u64, validation: bool) {
    let name = model_name(cfg);
    let ns = model_namespace(name);
    let bare = name_without_namespace(name);
    let reasoning = ns != "vllm" && is_reasoning_model_name(bare);
    let openai_host = ns == "openai" && str_of(cfg, "api_url").is_none_or(is_openai_api_host);
    let key = if reasoning || openai_host { "max_completion_tokens" } else { "max_tokens" };
    body.insert(key.into(), json!(max_tokens));
    if !reasoning {
        let t = if validation { 0.0 } else { float_of(cfg, "temperature").unwrap_or(0.0) };
        body.insert("temperature".into(), float_json(t));
    } else if cfg.get("temperature").is_some() {
        let send_configured = !validation || openai_host || is_o_series_or_gpt5_model_name(bare);
        let t = if send_configured { float_of(cfg, "temperature").unwrap_or(0.0) } else { 0.0 };
        body.insert("temperature".into(), float_json(t));
    }
}

/// The chat request a model's check sends: the model, the hello messages, 10 tokens.
fn hello_request(cfg: &Value) -> Value {
    let mut req = Map::new();
    req.insert("model".into(), json!(name_without_namespace(model_name(cfg))));
    req.insert("messages".into(), hello_messages());
    set_chat_completion_params(&mut req, cfg, 10, true);
    Value::Object(req)
}

fn hello_messages() -> Value {
    json!([{"role": "user", "content": "hello"}])
}

/// `normalize_pem_newlines`: the two characters `\n` become a newline.
fn normalize_pem_newlines(pem: &str) -> String {
    pem.replace("\\n", "\n")
}

/// `base64url_encode`: base64 with `-` and `_`, unpadded.
fn base64url_encode(input: &[u8]) -> String {
    ts_auth::base64_encode(input).replace('+', "-").replace('/', "_").trim_end_matches('=').to_string()
}

/// The RSA key of a PEM block (`PRIVATE KEY`, PKCS#8, or `RSA PRIVATE KEY`, PKCS#1).
fn rsa_key(pem: &str) -> Option<ring::rsa::KeyPair> {
    let begin = pem.find("-----BEGIN ")?;
    let label_end = pem[begin + 11..].find("-----")? + begin + 11;
    let label = &pem[begin + 11..label_end];
    let body_start = label_end + 5;
    let end = pem[body_start..].find("-----END ")? + body_start;
    let b64: Vec<u8> = pem[body_start..end].bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let der = ts_auth::base64_decode(&b64);
    match label {
        "PRIVATE KEY" => ring::rsa::KeyPair::from_pkcs8(&der).ok(),
        "RSA PRIVATE KEY" => ring::rsa::KeyPair::from_der(&der).ok(),
        _ => None,
    }
}

/// `sign_jwt_rs256`: RSASSA-PKCS1-v1_5 with SHA-256.
fn sign_jwt_rs256(message: &str, private_key_pem: &str) -> ApiResult<Vec<u8>> {
    let Some(key) = rsa_key(private_key_pem) else { return Err(bad("Invalid service_account.private_key format.")) };
    let mut sig = vec![0u8; key.public().modulus_len()];
    key.sign(&ring::signature::RSA_PKCS1_SHA256, &ring::rand::SystemRandom::new(), message.as_bytes(), &mut sig)
        .map_err(|_| err(500, "Internal error: EVP_DigestSignFinal failed"))?;
    Ok(sig)
}

/// `application/x-www-form-urlencoded` value.
fn form_encode(s: &str) -> String {
    ts_json::encode::percent(s, |b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'*'), true)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// A remote error answer's `error.message` when it is a string.
fn error_message(response: &str) -> Option<String> {
    let j: Value = serde_json::from_str(response).ok()?;
    j.get("error")?.get("message")?.as_str().map(str::to_string)
}

impl NlModel {
    pub fn new() -> Self {
        Self::default()
    }

    fn mocks(&self) -> std::sync::MutexGuard<'_, Mocks> {
        self.mocks.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// `add_mock_response`: the next calls answer these, in order, instead of going out.
    pub fn add_mock_response(&self, body: &str, status: i64, headers: BTreeMap<String, String>) {
        let mut m = self.mocks();
        m.use_mock = true;
        m.responses.push((body.to_string(), status, headers));
    }

    /// `clear_mock_responses` (the captured requests go too).
    pub fn clear_mock_responses(&self) {
        let mut m = self.mocks();
        m.use_mock = false;
        m.responses.clear();
        m.index = 0;
        m.captured.clear();
    }

    pub fn enable_request_capture(&self) {
        self.mocks().capture = true;
    }

    pub fn disable_request_capture(&self) {
        let mut m = self.mocks();
        m.capture = false;
        m.captured.clear();
    }

    pub fn captured_requests(&self) -> Vec<CapturedRequest> {
        self.mocks().captured.clone()
    }

    /// v31 `post_response`: captured when capturing; the next mock answer when there is one left; else the call.
    /// The status is curl's: 408 on a timeout, 500 when no answer came.
    pub fn post_response(
        &self,
        url: &str,
        body: &str,
        headers: &BTreeMap<String, String>,
        timeout_ms: u64,
    ) -> (i64, String) {
        {
            let mut m = self.mocks();
            if m.capture {
                m.captured.push(CapturedRequest {
                    url: url.to_string(),
                    body: body.to_string(),
                    headers: headers.clone(),
                });
            }
            if m.use_mock && m.index < m.responses.len() {
                let (b, status, _) = m.responses[m.index].clone();
                m.index += 1;
                return (status, b);
            }
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_millis(timeout_ms)))
            .timeout_connect(Some(Duration::from_millis(4000.min(timeout_ms.max(1)))))
            .build()
            .into();
        let mut req = agent.post(url);
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        match req.send(body) {
            Ok(mut res) => {
                let status = i64::from(res.status().as_u16());
                let text = res.body_mut().read_to_string().unwrap_or_default();
                (status, text)
            }
            Err(ureq::Error::Timeout(_)) => (408, String::new()),
            Err(_) => (500, String::new()),
        }
    }

    /// v31 `extract_search_params_from_content`: the content as JSON, else the outermost `{…}` in it, with the
    /// answer kept under `llm_response`.
    pub fn extract_search_params_from_content(content: &str, model: &str) -> ApiResult<Value> {
        let as_params = |v: Value| match v {
            Value::Object(o) => Some(o),
            Value::Null => Some(Map::new()),
            _ => None,
        };
        if let Some(mut o) = ts_json::nl::parse(content.as_bytes()).ok().and_then(as_params) {
            o.insert("llm_response".into(), json!({"content": content, "model": model}));
            return Ok(Value::Object(o));
        }
        let re = regex::Regex::new(r"(?s)\{.*\}").expect("static regex");
        match re.find(content) {
            Some(m) => match ts_json::nl::parse(m.as_str().as_bytes()).ok().and_then(as_params) {
                Some(mut o) => {
                    o.insert(
                        "llm_response".into(),
                        json!({"content": content, "model": model, "extraction_method": "regex"}),
                    );
                    Ok(Value::Object(o))
                }
                None => Err(err(500, "Regex JSON parse failed on content")),
            },
            None => Err(err(500, "Could not extract search parameters")),
        }
    }

    /// v31 `validate_model`.
    pub fn validate_model(&self, cfg: &Value, skip_api_call: bool) -> ApiResult<()> {
        if str_of(cfg, "model_name").is_none() {
            return Err(bad("Property `model_name` is not provided or not a string."));
        }
        if cfg.get("system_prompt").is_some_and(|p| !p.is_string()) {
            return Err(bad("Property `system_prompt` is not a string."));
        }
        if cfg.get("max_bytes").and_then(Value::as_u64).is_none_or(|n| n == 0) {
            return Err(bad("Property `max_bytes` is not provided or not a positive integer."));
        }
        let ns = model_namespace(model_name(cfg));
        match ns {
            "openai" => self.validate_openai_model(cfg, skip_api_call),
            "cloudflare" => self.validate_cloudflare_model(cfg, skip_api_call),
            "vllm" => self.validate_vllm_model(cfg, skip_api_call),
            "google" => self.validate_google_model(cfg, skip_api_call),
            "gcp" => self.validate_gcp_model(cfg, skip_api_call),
            "azure" => self.validate_azure_model(cfg, skip_api_call),
            _ => Err(bad(format!("Model namespace `{ns}` is not supported."))),
        }
    }

    /// v31 `generate_search_params`: the model's own system prompt, a blank line, then the schema prompt.
    pub fn generate_search_params(&self, query: &str, schema_prompt: &str, cfg: &Value) -> ApiResult<Value> {
        let ns = model_namespace(model_name(cfg));
        let mut system_prompt = str_of(cfg, "system_prompt").unwrap_or_default().to_string();
        if !system_prompt.is_empty() {
            system_prompt.push_str("\n\n");
        }
        system_prompt.push_str(schema_prompt);
        match ns {
            "openai" | "vllm" => self.openai_vllm_generate_search_params(query, &system_prompt, cfg),
            "cloudflare" => self.cloudflare_generate_search_params(query, &system_prompt, cfg),
            "google" => self.google_generate_search_params(query, &system_prompt, cfg),
            "gcp" => self.gcp_generate_search_params(query, &system_prompt, cfg),
            "azure" => self.azure_generate_search_params(query, &system_prompt, cfg),
            _ => Err(bad(format!("Model namespace {ns} is not supported."))),
        }
    }

    fn check_api_url(cfg: &Value) -> ApiResult<()> {
        if cfg.get("api_url").is_some_and(|u| !u.is_string()) {
            return Err(bad("Property `api_url` is not a string."));
        }
        Ok(())
    }

    pub fn validate_openai_model(&self, cfg: &Value, skip_api_call: bool) -> ApiResult<()> {
        if !non_empty_string(cfg, "api_key") {
            return Err(bad("Property `api_key` is missing or is not a non-empty string."));
        }
        check_temperature(cfg)?;
        Self::check_api_url(cfg)?;
        if skip_api_call {
            return Ok(());
        }
        let req = hello_request(cfg);
        self.call_openai_api(&req, cfg, VALIDATION_TIMEOUT_MS).map(|_| ()).map_err(|e| bad(e.message))
    }

    fn openai_vllm_generate_search_params(&self, query: &str, system_prompt: &str, cfg: &Value) -> ApiResult<Value> {
        Self::check_api_url(cfg)?;
        let bare = name_without_namespace(model_name(cfg));
        let api_key = str_of(cfg, "api_key").unwrap_or_default();
        let max_bytes = cfg.get("max_bytes").and_then(Value::as_u64).unwrap_or(0);
        let api_url = str_of(cfg, "api_url").unwrap_or("https://api.openai.com/v1/chat/completions");
        let mut req = Map::new();
        req.insert("model".into(), json!(bare));
        set_chat_completion_params(&mut req, cfg, max_bytes, false);
        req.insert(
            "messages".into(),
            json!([{"role": "system", "content": system_prompt}, {"role": "user", "content": query}]),
        );
        let headers = BTreeMap::from([
            ("Content-Type".to_string(), "application/json".to_string()),
            ("Authorization".to_string(), format!("Bearer {api_key}")),
        ]);
        let (status, response) =
            self.post_response(api_url, &ts_json::to_string(&Value::Object(req)), &headers, DEFAULT_TIMEOUT_MS);
        if status != 200 {
            return Err(err(500, format!("Failed to get response from OpenAI: {status}")));
        }
        let Ok(res) = ts_json::nl::parse(response.as_bytes()) else {
            return Err(err(500, "Failed to parse OpenAI response: Invalid JSON"));
        };
        let Some(choice) = res.get("choices").and_then(Value::as_array).and_then(|c| c.first()) else {
            return Err(err(500, "No valid response from OpenAI"));
        };
        let Some(content) = choice.get("message").and_then(|m| m.get("content")).and_then(Value::as_str) else {
            return Err(err(500, "No valid response content from OpenAI"));
        };
        Self::extract_search_params_from_content(content, bare)
    }

    pub fn validate_cloudflare_model(&self, cfg: &Value, skip_api_call: bool) -> ApiResult<()> {
        if !non_empty_string(cfg, "api_key") {
            return Err(bad("Property `api_key` is missing or is not a non-empty string."));
        }
        if !non_empty_string(cfg, "account_id") {
            return Err(bad("Property `account_id` is missing or is not a non-empty string."));
        }
        if skip_api_call {
            return Ok(());
        }
        let req = json!({"messages": hello_messages(), "max_tokens": 10});
        self.call_cloudflare_api(&req, cfg, VALIDATION_TIMEOUT_MS).map(|_| ()).map_err(|e| bad(e.message))
    }

    fn cloudflare_generate_search_params(&self, query: &str, system_prompt: &str, cfg: &Value) -> ApiResult<Value> {
        let bare = name_without_namespace(model_name(cfg));
        let max_bytes = cfg.get("max_bytes").and_then(Value::as_u64).unwrap_or(0);
        let req = json!({
            "messages": [{"role": "system", "content": system_prompt}, {"role": "user", "content": query}],
            "max_tokens": max_bytes,
        });
        let res = self.call_cloudflare_api(&req, cfg, DEFAULT_TIMEOUT_MS).map_err(|e| err(500, e.message))?;
        let Some(content) =
            res.get("result").filter(|r| r.is_object()).and_then(|r| r.get("response")).and_then(Value::as_str)
        else {
            return Err(err(500, "Invalid format from Cloudflare API"));
        };
        Self::extract_search_params_from_content(content, bare)
    }

    pub fn validate_vllm_model(&self, cfg: &Value, skip_api_call: bool) -> ApiResult<()> {
        if !non_empty_string(cfg, "api_url") {
            return Err(bad("Property `api_url` is missing or is not a non-empty string."));
        }
        if cfg.get("api_key").is_some() && !non_empty_string(cfg, "api_key") {
            return Err(bad("Property `api_key` is not a string or is not a non-empty string."));
        }
        check_temperature(cfg)?;
        if skip_api_call {
            return Ok(());
        }
        let req = hello_request(cfg);
        self.call_openai_api(&req, cfg, VALIDATION_TIMEOUT_MS)
            .map(|_| ())
            .map_err(|e| bad(e.message.replacen("OpenAI", "vLLM", 1)))
    }

    fn check_google_options(cfg: &Value) -> ApiResult<()> {
        check_temperature(cfg)?;
        if let Some(p) = cfg.get("top_p") {
            let f = p.as_f64().map(|f| f as f32);
            if !p.is_number() || f.is_some_and(|f| !(0.0..=1.0).contains(&f)) {
                return Err(bad("Property `top_p` must be a number between 0 and 1."));
            }
        }
        if let Some(k) = cfg.get("top_k")
            && (!is_integer(k) || int_of(cfg, "top_k").is_some_and(|k| k < 0))
        {
            return Err(bad("Property `top_k` must be a non-negative integer."));
        }
        Ok(())
    }

    pub fn validate_google_model(&self, cfg: &Value, skip_api_call: bool) -> ApiResult<()> {
        if !non_empty_string(cfg, "api_key") {
            return Err(bad("Property `api_key` is missing or is not a non-empty string."));
        }
        Self::check_google_options(cfg)?;
        if cfg.get("stop_sequences").is_some_and(|s| !s.is_array()) {
            return Err(bad("Property `stop_sequences` must be an array of strings."));
        }
        if cfg.get("api_version").is_some_and(|s| !s.is_string()) {
            return Err(bad("Property `api_version` must be a string."));
        }
        if skip_api_call {
            return Ok(());
        }
        let req = json!({"contents": [{"parts": {"text": "hello"}}], "generationConfig": {"temperature": 0, "maxOutputTokens": 10}});
        self.call_google_api(&req, cfg, VALIDATION_TIMEOUT_MS).map(|_| ()).map_err(|e| bad(e.message))
    }

    /// The generation config Google and GCP share.
    fn generation_config(cfg: &Value) -> Map<String, Value> {
        let mut g = Map::new();
        g.insert("temperature".into(), float_json(float_of(cfg, "temperature").unwrap_or(0.0)));
        g.insert("maxOutputTokens".into(), json!(cfg.get("max_bytes").and_then(Value::as_u64).unwrap_or(0)));
        if cfg.get("top_p").is_some() {
            g.insert("topP".into(), float_json(float_of(cfg, "top_p").unwrap_or(0.0)));
        }
        if cfg.get("top_k").is_some() {
            g.insert("topK".into(), json!(int_of(cfg, "top_k").unwrap_or(0)));
        }
        g
    }

    /// The text of a Gemini answer (`candidates[0].content.parts[0].text`), with `who`'s messages.
    fn gemini_text(res: &Value, who: &str) -> ApiResult<String> {
        let Some(candidate) = res.get("candidates").and_then(Value::as_array).and_then(|c| c.first()) else {
            return Err(err(500, format!("No valid candidates in {who} response")));
        };
        let Some(part) =
            candidate.get("content").and_then(|c| c.get("parts")).and_then(Value::as_array).and_then(|p| p.first())
        else {
            return Err(err(500, format!("No valid content in {who} response")));
        };
        match part.get("text").and_then(Value::as_str) {
            Some(t) => Ok(t.to_string()),
            None => Err(err(500, format!("No valid text in {who} response"))),
        }
    }

    fn google_generate_search_params(&self, query: &str, system_prompt: &str, cfg: &Value) -> ApiResult<Value> {
        let bare = name_without_namespace(model_name(cfg));
        let mut req = Map::new();
        if !system_prompt.is_empty() {
            req.insert("systemInstruction".into(), json!({"parts": [{"text": system_prompt}]}));
        }
        req.insert("contents".into(), json!([{"parts": [{"text": query}]}]));
        let mut g = Self::generation_config(cfg);
        if let Some(s) = cfg.get("stop_sequences") {
            g.insert("stopSequences".into(), s.clone());
        }
        req.insert("generationConfig".into(), Value::Object(g));
        let res = self
            .call_google_api(&Value::Object(req), cfg, DEFAULT_TIMEOUT_MS)
            .map_err(|e| err(500, format!("Failed to get response from Google Gemini: {}", e.message)))?;
        let content = Self::gemini_text(&res, "Google Gemini")?;
        Self::extract_search_params_from_content(&content, bare)
    }

    /// `mint_sa_access_token_once`: a signed JWT exchanged for an access token.
    fn mint_sa_access_token(&self, client_email: &str, private_key: &str, token_uri: &str) -> ApiResult<String> {
        let now = now_secs();
        let header = json!({"alg": "RS256", "typ": "JWT"});
        let claims = json!({"aud": token_uri, "exp": now + 3600, "iat": now, "iss": client_email,
                            "scope": "https://www.googleapis.com/auth/cloud-platform"});
        let signing_input = format!(
            "{}.{}",
            base64url_encode(ts_json::to_string(&header).as_bytes()),
            base64url_encode(ts_json::to_string(&claims).as_bytes())
        );
        let sig = sign_jwt_rs256(&signing_input, private_key)?;
        let assertion = format!("{signing_input}.{}", base64url_encode(&sig));
        let headers = BTreeMap::from([("Content-Type".to_string(), "application/x-www-form-urlencoded".to_string())]);
        let body = format!("grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer&assertion={assertion}");
        let (status, res) = self.post_response(token_uri, &body, &headers, 30_000);
        if status != 200 {
            if status == 408 {
                return Err(err(408, "GCP API timeout."));
            }
            let Ok(j) = serde_json::from_str::<Value>(&res) else {
                return Err(bad("Got malformed response from GCP API."));
            };
            let msg = j.get("error").map_or(res, ts_json::to_string);
            return Err(bad(format!("GCP API error: {msg}")));
        }
        let Ok(j) = serde_json::from_str::<Value>(&res) else {
            return Err(bad("Got malformed response from GCP API."));
        };
        match (j.get("access_token").and_then(Value::as_str), j.get("expires_in")) {
            (Some(token), Some(_)) => Ok(token.to_string()),
            _ => Err(bad("GCP API error: access_token missing in response")),
        }
    }

    /// `ensure_gcp_access_token`: a service account mints one; else the configured token (unless refreshing);
    /// else the OAuth refresh.
    fn ensure_gcp_access_token(&self, cfg: &Value, force_refresh: bool) -> ApiResult<String> {
        if let Some(sa) = cfg.get("service_account").filter(|s| s.is_object()) {
            let client_email = str_of(sa, "client_email").unwrap_or_default();
            let private_key = normalize_pem_newlines(str_of(sa, "private_key").unwrap_or_default());
            let token_uri = str_of(sa, "token_uri").unwrap_or("https://oauth2.googleapis.com/token");
            return self.mint_sa_access_token(client_email, &private_key, token_uri);
        }
        if !force_refresh && non_empty_string(cfg, "access_token") {
            return Ok(str_of(cfg, "access_token").unwrap_or_default().to_string());
        }
        let (Some(refresh), Some(id), Some(secret)) =
            (str_of(cfg, "refresh_token"), str_of(cfg, "client_id"), str_of(cfg, "client_secret"))
        else {
            return Err(bad("Missing OAuth credentials (refresh_token, client_id, client_secret)"));
        };
        self.generate_gcp_access_token(refresh, id, secret)
    }

    /// v31 `generate_gcp_access_token`: the OAuth refresh grant.
    pub fn generate_gcp_access_token(
        &self,
        refresh_token: &str,
        client_id: &str,
        client_secret: &str,
    ) -> ApiResult<String> {
        let headers = BTreeMap::from([("Content-Type".to_string(), "application/x-www-form-urlencoded".to_string())]);
        let body = format!(
            "grant_type=refresh_token&client_id={}&client_secret={}&refresh_token={}",
            form_encode(client_id),
            form_encode(client_secret),
            form_encode(refresh_token)
        );
        let (status, res) =
            self.post_response("https://oauth2.googleapis.com/token", &body, &headers, DEFAULT_TIMEOUT_MS);
        if status != 200 {
            let Ok(j) = serde_json::from_str::<Value>(&res) else {
                return Err(bad("Got malformed response from GCP OAuth API."));
            };
            return Err(bad(match j.get("error") {
                Some(Value::String(e)) => match j.get("error_description").and_then(Value::as_str) {
                    Some(d) => format!("GCP OAuth API error: {e} - {d}"),
                    None => format!("GCP OAuth API error: {e}"),
                },
                Some(e) if e.is_object() && e.get("message").is_some() => {
                    format!("GCP OAuth API error: {}", e.get("message").and_then(Value::as_str).unwrap_or_default())
                }
                Some(_) => "GCP OAuth API error: Unknown error format".to_string(),
                None => format!("GCP OAuth API error: HTTP {status}"),
            }));
        }
        let Ok(j) = serde_json::from_str::<Value>(&res) else {
            return Err(bad("Got malformed response from GCP OAuth API."));
        };
        match j.get("access_token").and_then(Value::as_str) {
            Some(t) => Ok(t.to_string()),
            None => Err(bad("No access token in GCP OAuth response")),
        }
    }

    fn vertex_url(cfg: &Value) -> String {
        let region = str_of(cfg, "region").unwrap_or("us-central1");
        format!(
            "https://{region}-aiplatform.googleapis.com/v1/projects/{}/locations/{region}/publishers/google/models/{}:generateContent",
            str_of(cfg, "project_id").unwrap_or_default(),
            name_without_namespace(model_name(cfg))
        )
    }

    fn vertex_hello() -> Value {
        json!({"contents": [{"role": "user", "parts": [{"text": "hello"}]}], "generationConfig": {"temperature": 0, "maxOutputTokens": 10}})
    }

    pub fn validate_gcp_model(&self, cfg: &Value, skip_api_call: bool) -> ApiResult<()> {
        if let Some(sa) = cfg.get("service_account").filter(|s| s.is_object()) {
            if !non_empty_string(cfg, "project_id") {
                return Err(bad("Property `project_id` is missing or is not a non-empty string."));
            }
            if model_namespace(model_name(cfg)) != "gcp" {
                return Err(bad("Invalid GCP model name"));
            }
            let (Some(client_email), Some(private_key)) = (str_of(sa, "client_email"), str_of(sa, "private_key"))
            else {
                return Err(bad("Property `service_account.client_email/private_key` missing or not a string."));
            };
            let private_key = normalize_pem_newlines(private_key);
            if skip_api_call {
                return sign_jwt_rs256("", &private_key).map(|_| ());
            }
            let token_uri = str_of(sa, "token_uri").unwrap_or("https://oauth2.googleapis.com/token");
            let token = self.mint_sa_access_token(client_email, &private_key, token_uri)?;
            let headers = BTreeMap::from([
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Authorization".to_string(), format!("Bearer {token}")),
            ]);
            let (status, res) = self.post_response(
                &Self::vertex_url(cfg),
                &ts_json::to_string(&Self::vertex_hello()),
                &headers,
                VALIDATION_TIMEOUT_MS,
            );
            if status != 200 {
                let Ok(j) = serde_json::from_str::<Value>(&res) else {
                    return Err(bad("Got malformed response from GCP API."));
                };
                if status == 408 {
                    return Err(err(408, "GCP API timeout."));
                }
                return Err(bad(match j.get("error").and_then(|e| e.get("message")) {
                    None => format!("GCP API error: {res}"),
                    Some(m) => {
                        format!("GCP API error: {}", m.as_str().map_or_else(|| ts_json::to_string(m), str::to_string))
                    }
                }));
            }
            return Ok(());
        }
        for key in ["project_id", "access_token", "refresh_token", "client_id", "client_secret"] {
            if !non_empty_string(cfg, key) {
                return Err(bad(format!("Property `{key}` is missing or is not a non-empty string.")));
            }
        }
        if cfg.get("region").is_some_and(|r| !r.is_string()) {
            return Err(bad("Property `region` must be a string."));
        }
        Self::check_google_options(cfg)?;
        if let Some(m) = cfg.get("max_output_tokens")
            && (!is_integer(m) || int_of(cfg, "max_output_tokens").is_some_and(|m| m <= 0))
        {
            return Err(bad("Property `max_output_tokens` must be a positive integer."));
        }
        if skip_api_call {
            return Ok(());
        }
        self.call_gcp_api(&Self::vertex_hello(), cfg, VALIDATION_TIMEOUT_MS).map(|_| ()).map_err(|e| bad(e.message))
    }

    fn gcp_generate_search_params(&self, query: &str, system_prompt: &str, cfg: &Value) -> ApiResult<Value> {
        let bare = name_without_namespace(model_name(cfg));
        let mut prompt = system_prompt.to_string();
        if !prompt.is_empty() {
            prompt.push_str("\n\n");
        }
        prompt.push_str(query);
        let mut g = Self::generation_config(cfg);
        if cfg.get("max_output_tokens").is_some() {
            g.insert("maxOutputTokens".into(), json!(int_of(cfg, "max_output_tokens").unwrap_or(0)));
        }
        let req = json!({"contents": [{"role": "user", "parts": [{"text": prompt}]}], "generationConfig": g});
        let res = self
            .call_gcp_api(&req, cfg, DEFAULT_TIMEOUT_MS)
            .map_err(|e| err(500, format!("Failed to get response from GCP Vertex AI: {}", e.message)))?;
        let content = Self::gemini_text(&res, "GCP Vertex AI")?;
        Self::extract_search_params_from_content(&content, bare)
    }

    pub fn validate_azure_model(&self, cfg: &Value, skip_api_call: bool) -> ApiResult<()> {
        if !non_empty_string(cfg, "api_key") {
            return Err(bad("Property `api_key` is missing or is not a non-empty string."));
        }
        if !non_empty_string(cfg, "url") {
            return Err(bad("Property `url` is missing or is not a non-empty string."));
        }
        check_temperature(cfg)?;
        if skip_api_call {
            return Ok(());
        }
        let req = hello_request(cfg);
        self.call_azure_api(&req, cfg, VALIDATION_TIMEOUT_MS).map(|_| ()).map_err(|e| bad(e.message))
    }

    fn azure_generate_search_params(&self, query: &str, system_prompt: &str, cfg: &Value) -> ApiResult<Value> {
        let bare = name_without_namespace(model_name(cfg));
        let max_bytes = cfg.get("max_bytes").and_then(Value::as_u64).unwrap_or(0);
        let mut req = Map::new();
        req.insert("model".into(), json!(bare));
        set_chat_completion_params(&mut req, cfg, max_bytes, false);
        req.insert(
            "messages".into(),
            json!([{"role": "system", "content": system_prompt}, {"role": "user", "content": query}]),
        );
        let res = self
            .call_azure_api(&Value::Object(req), cfg, DEFAULT_TIMEOUT_MS)
            .map_err(|e| err(500, format!("Failed to get response from Azure OpenAI: {}", e.message)))?;
        let Some(choice) = res.get("choices").and_then(Value::as_array).and_then(|c| c.first()) else {
            return Err(err(500, "No valid choices in Azure OpenAI response"));
        };
        let Some(content) = choice.get("message").and_then(|m| m.get("content")).and_then(Value::as_str) else {
            return Err(err(500, "No valid content in Azure OpenAI response"));
        };
        Self::extract_search_params_from_content(content, bare)
    }

    /// The shared shape of `call_openai_api`, `call_google_api`, `call_azure_api` and the GCP call's end: 408 is
    /// `<who> API timeout.`; another failure `<who> API error: <error.message>` (or `HTTP <status>`) with the
    /// remote status; a 200 must be JSON.
    fn read_answer(status: i64, response: &str, who: &str, parse_error: &str) -> ApiResult<Value> {
        if status == 408 {
            return Err(err(408, format!("{who} API timeout.")));
        }
        if status != 200 {
            let detail = error_message(response).unwrap_or_else(|| format!("HTTP {status}"));
            return Err(err(status, format!("{who} API error: {detail}")));
        }
        ts_json::nl::parse(response.as_bytes()).map_err(|_| err(500, parse_error.to_string()))
    }

    fn call_openai_api(&self, req: &Value, cfg: &Value, timeout_ms: u64) -> ApiResult<Value> {
        let api_key = str_of(cfg, "api_key").unwrap_or_default();
        let api_url = str_of(cfg, "api_url").unwrap_or("https://api.openai.com/v1/chat/completions");
        let mut headers = BTreeMap::from([("Content-Type".to_string(), "application/json".to_string())]);
        if !api_key.is_empty() {
            headers.insert("Authorization".into(), format!("Bearer {api_key}"));
        }
        let (status, res) = self.post_response(api_url, &ts_json::to_string(req), &headers, timeout_ms);
        Self::read_answer(status, &res, "OpenAI", "Failed to parse OpenAI response: Invalid JSON")
    }

    fn call_cloudflare_api(&self, req: &Value, cfg: &Value, timeout_ms: u64) -> ApiResult<Value> {
        let url = format!(
            "https://api.cloudflare.com/client/v4/accounts/{}/ai/run/{}",
            str_of(cfg, "account_id").unwrap_or_default(),
            name_without_namespace(model_name(cfg))
        );
        let headers = BTreeMap::from([
            ("Content-Type".to_string(), "application/json".to_string()),
            ("Authorization".to_string(), format!("Bearer {}", str_of(cfg, "api_key").unwrap_or_default())),
        ]);
        let (status, res) = self.post_response(&url, &ts_json::to_string(req), &headers, timeout_ms);
        if status == 408 {
            return Err(err(408, "Cloudflare API timeout."));
        }
        if status != 200 {
            let first = serde_json::from_str::<Value>(&res).ok().and_then(|j| {
                j.get("errors")
                    .and_then(Value::as_array)
                    .and_then(|e| e.first())
                    .and_then(|e| e.get("message"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
            return Err(err(
                status,
                format!("Cloudflare API error: {}", first.unwrap_or_else(|| format!("HTTP {status}"))),
            ));
        }
        ts_json::nl::parse(res.as_bytes())
            .map_err(|_| err(500, "Cloudflare API response JSON parse error: Invalid JSON"))
    }

    fn call_google_api(&self, req: &Value, cfg: &Value, timeout_ms: u64) -> ApiResult<Value> {
        let url = format!(
            "https://generativelanguage.googleapis.com/{}/models/{}:generateContent?key={}",
            str_of(cfg, "api_version").unwrap_or("v1beta"),
            name_without_namespace(model_name(cfg)),
            str_of(cfg, "api_key").unwrap_or_default()
        );
        let headers = BTreeMap::from([("Content-Type".to_string(), "application/json".to_string())]);
        let (status, res) = self.post_response(&url, &ts_json::to_string(req), &headers, timeout_ms);
        Self::read_answer(status, &res, "Google Gemini", "Failed to parse Google Gemini response: Invalid JSON")
    }

    fn call_gcp_api(&self, req: &Value, cfg: &Value, timeout_ms: u64) -> ApiResult<Value> {
        let token = self
            .ensure_gcp_access_token(cfg, false)
            .map_err(|e| ApiError::new(e.code, format!("Failed to get GCP access token: {}", e.message)))?;
        let url = Self::vertex_url(cfg);
        let body = ts_json::to_string(req);
        let mut headers = BTreeMap::from([
            ("Content-Type".to_string(), "application/json".to_string()),
            ("Authorization".to_string(), format!("Bearer {token}")),
        ]);
        let (mut status, mut res) = self.post_response(&url, &body, &headers, timeout_ms);
        if status == 401 {
            let token = self
                .ensure_gcp_access_token(cfg, true)
                .map_err(|e| err(401, format!("Failed to refresh GCP access token: {}", e.message)))?;
            headers.insert("Authorization".into(), format!("Bearer {token}"));
            (status, res) = self.post_response(&url, &body, &headers, timeout_ms);
        }
        Self::read_answer(status, &res, "GCP Vertex AI", "Failed to parse GCP Vertex AI response: Invalid JSON")
    }

    fn call_azure_api(&self, req: &Value, cfg: &Value, timeout_ms: u64) -> ApiResult<Value> {
        let headers = BTreeMap::from([
            ("Content-Type".to_string(), "application/json".to_string()),
            ("api-key".to_string(), str_of(cfg, "api_key").unwrap_or_default().to_string()),
        ]);
        let (status, res) =
            self.post_response(str_of(cfg, "url").unwrap_or_default(), &ts_json::to_string(req), &headers, timeout_ms);
        Self::read_answer(status, &res, "Azure OpenAI", "Failed to parse Azure OpenAI response: Invalid JSON")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasoning_names_and_openai_hosts() {
        for (name, yes) in [
            ("o1", true),
            ("o3-mini", true),
            ("gpt-4o", false),
            ("ft:o4-mini:org:x", true),
            ("gpt-5.1", true),
            ("gpt-4.1-mini", false),
            ("foo1", false),
            ("gpt-6-luna", true),
        ] {
            assert_eq!(is_reasoning_model_name(name), yes, "{name}");
        }
        assert!(is_openai_api_host("https://api.openai.com/v1/chat/completions"));
        assert!(is_openai_api_host("https://eu.api.openai.com/v1"));
        assert!(!is_openai_api_host("https://proxy.example.com/api.openai.com/v1"));
        assert!(!is_openai_api_host("https://evilapi.openai.com.example/v1"));
    }

    #[test]
    fn content_extraction() {
        let p = NlModel::extract_search_params_from_content("{\"q\": \"a\"}", "m").expect("json");
        assert_eq!(p["q"], "a");
        let p = NlModel::extract_search_params_from_content("Here: {\"q\": \"b\"} done", "m").expect("regex");
        assert_eq!(p["llm_response"]["extraction_method"], "regex");
        assert_eq!(
            NlModel::extract_search_params_from_content("no json", "m").expect_err("none").message,
            "Could not extract search parameters"
        );
        assert_eq!(
            NlModel::extract_search_params_from_content("x {bad} y", "m").expect_err("bad").message,
            "Regex JSON parse failed on content"
        );
    }
}
