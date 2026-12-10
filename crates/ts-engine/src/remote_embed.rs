//! v31 `RemoteEmbedder` and its providers (src/text_embedder_remote.cpp, include/text_embedder_remote.h):
//! OpenAI (and OpenAI-compatible services through the config's `url` / `path`), Azure OpenAI, Google
//! (`embedding-gecko-001`) and GCP Vertex AI (an OAuth refresh token, or a service account key whose JWT is
//! signed here with RS256). Every call goes through the server's `HttpProxy` (v31 `call_remote_api` →
//! `HttpProxy::send`: the retries, the `timeout_ms` / `num_try` headers, the 30 s cache of answers), and the
//! query embeddings are kept in a 100-entry LRU cache (v31 `RemoteEmbedder::cache`).
//!
//! Where v31 is wrong the Rust embedders do it right:
//! - the query cache is keyed by the embedder (model, credentials, url, dimensions) and the text; v31 keys
//!   it by the text and the model name, so fields of one model with other dimensions, keys or urls share
//!   answers;
//! - an OpenAI `text-embedding-ada-002` field never sends `dimensions` (the model refuses them): v31 skips
//!   them only while validating, comparing the bare name to `openai/text-embedding-ada-002` afterwards;
//! - a malformed answer fails the documents with `{"error": "Got malformed response from … API."}`; v31 keeps
//!   the bare string, and its import answer then throws reading `["error"]` of a string;
//! - Google: two timeouts in a row fail the whole batch (v31 clears the flag right after setting it, so it
//!   never does), and its error JSON carries the answer's body (v31 parses into a shadowed variable and always
//!   reports "Malformed response from Google API.");
//! - GCP: a refresh-token validation that times out after the refresh is "GCP API timeout." (v31 compares the
//!   parsed body to 408), as is a token refresh that times out (v31 reports the empty body as malformed), and
//!   the refresh form's values are URL-encoded (v31 concatenates them raw, so a `+` or `&` breaks them);
//! - a custom OpenAI `url` ending in `/` gets no `//` before the path v31 adds.

use base64::Engine as _;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::{Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use ts_embed::models;
use ts_schema::{ApiError, ApiResult};

use crate::http_proxy::{Proxy, ProxyReq};

const OPENAI_URL: &str = "https://api.openai.com";
const OPENAI_CREATE_EMBEDDING: &str = "v1/embeddings";
const OPENAI_ADA_002: &str = "text-embedding-ada-002";
const GOOGLE_SUPPORTED_MODEL: &str = "embedding-gecko-001";
const GOOGLE_CREATE_EMBEDDING: &str =
    "https://generativelanguage.googleapis.com/v1beta2/models/embedding-gecko-001:embedText?key=";
const GCP_AUTH_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GCP_DEFAULT_REGION: &str = "us-central1";
/// v31 `LRU::Cache<std::string, embedding_res_t>(100)`.
const QUERY_CACHE_CAPACITY: usize = 100;

/// v31's `TEST_BUILD`: OpenAI's 401 (a test's made-up key) passes validation. Only the C++ test harness sets
/// it (never the server).
static TEST_BUILD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turns v31's `TEST_BUILD` validation on (the ported C++ tests).
pub fn set_test_build(on: bool) {
    TEST_BUILD.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// A failed embedding (v31 `embedding_res_t` with `success == false`): the status and the error JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct EmbedFailure {
    pub status: u16,
    pub error: Value,
}

impl EmbedFailure {
    fn new(status: u16, error: Value) -> Self {
        Self { status, error }
    }

    fn message(status: u16, msg: &str) -> Self {
        Self::new(status, json!({ "error": msg }))
    }
}

pub type Embedding = Result<Vec<f32>, EmbedFailure>;

/// The import's `remote_embedding_batch_size`, `remote_embedding_timeout_ms` and `remote_embedding_num_tries`
/// (v31 `TextEmbedder::embed_documents` defaults: 200, 60000, 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteOpts {
    pub batch_size: usize,
    pub timeout_ms: u64,
    pub num_tries: u64,
}

impl Default for RemoteOpts {
    fn default() -> Self {
        Self { batch_size: 200, timeout_ms: 60_000, num_tries: 2 }
    }
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// v31 `RemoteEmbedder::validate_string_properties`.
fn validate_string_properties(cfg: &Value, props: &[&str]) -> ApiResult<()> {
    for p in props {
        if !cfg.get(*p).is_some_and(Value::is_string) {
            return Err(ApiError::new(400, format!("Property `embed.model_config.{p} is missing or is not a string.")));
        }
    }
    Ok(())
}

/// `RemoteEmbedder::call_remote_api`: through the proxy, `(status, body)`.
fn call_remote_api(proxy: &Proxy, url: &str, body: &str, headers: BTreeMap<String, String>) -> (u16, String) {
    let res = proxy.send(ProxyReq {
        url: url.to_string(),
        method: "POST".into(),
        body: body.to_string(),
        headers,
        ssl_verify: true,
    });
    (res.status, String::from_utf8_lossy(&res.body).into_owned())
}

fn headers(pairs: &[(&str, String)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect()
}

fn with_tries(mut h: BTreeMap<String, String>, timeout_ms: u64, num_tries: u64) -> BTreeMap<String, String> {
    h.insert("timeout_ms".into(), timeout_ms.to_string());
    h.insert("num_try".into(), num_tries.to_string());
    h
}

/// `error.message` of an error body, when it is a string there.
fn error_message(body: &str) -> Option<String> {
    let j: Value = serde_json::from_str(body).ok()?;
    j.get("error")?.get("message")?.as_str().map(str::to_string)
}

fn floats(v: &Value) -> Option<Vec<f32>> {
    v.as_array()?.iter().map(|x| x.as_f64().map(|f| f as f32)).collect()
}

/// v31 `RemoteEmbedder::get_model_key`: what an embedder is shared by.
pub fn model_key(cfg: &Value, num_dims: usize) -> String {
    let name = str_of(cfg, "model_name");
    let mut key = match models::namespace(name) {
        Some("openai" | "google" | "azure") => format!("{name}:{}", str_of(cfg, "api_key")),
        Some("gcp") => {
            let project = str_of(cfg, "project_id");
            let mut k = match cfg.get("service_account").filter(|v| v.is_object()) {
                Some(sa) => format!(
                    "{name}:{project}:sa:{}",
                    sa.get("client_email").and_then(Value::as_str).unwrap_or("unknown")
                ),
                None => format!("{name}:{project}:{}", str_of(cfg, "client_secret")),
            };
            // embedders are shared by key, so fields on different regions need different keys
            k.push(':');
            k.push_str(cfg.get("region").and_then(Value::as_str).unwrap_or(GCP_DEFAULT_REGION));
            k
        }
        _ => return String::new(),
    };
    if num_dims > 0 {
        let _ = write!(key, ":{num_dims}");
    }
    key
}

/// `OpenAIEmbedder::get_embedding_url_for_config`, with a custom url's trailing `/`s dropped first (typesense#3214):
/// `http://host/v1/` and `http://host/v1/embeddings/` both call `http://host/v1/embeddings`.
fn openai_url(url: &str, path: &str) -> String {
    if url != OPENAI_URL {
        let url = url.trim_end_matches('/');
        if url.contains("/v1/embeddings") {
            url.to_string()
        } else if url.contains("/v1") {
            format!("{url}/embeddings")
        } else {
            format!("{url}/v1/embeddings")
        }
    } else if url.ends_with('/') {
        format!("{url}{OPENAI_CREATE_EMBEDDING}")
    } else {
        format!("{url}/{path}")
    }
}

fn gcp_url(project_id: &str, model: &str, region: &str) -> String {
    format!(
        "https://{region}-aiplatform.googleapis.com/v1/projects/{project_id}/locations/{region}/publishers/google/models/{model}:predict"
    )
}

/// `GCPEmbedder::normalize_pem_newlines`: an escaped `\n` in the key becomes a newline.
fn normalize_pem_newlines(pem: &str) -> String {
    pem.replace("\\n", "\n")
}

fn base64url(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// `GCPEmbedder::sign_jwt_rs256`: an RSA key in PEM (PKCS#8 `PRIVATE KEY`, or PKCS#1 `RSA PRIVATE KEY`).
fn sign_jwt_rs256(message: &str, pem: &str) -> ApiResult<Vec<u8>> {
    let invalid = || ApiError::new(400, "Invalid service_account.private_key format.");
    let mut body = String::new();
    let mut pkcs1 = false;
    let mut inside = false;
    for line in pem.lines().map(str::trim) {
        if line.starts_with("-----BEGIN") {
            inside = true;
            pkcs1 = line.contains("RSA PRIVATE KEY");
        } else if line.starts_with("-----END") {
            break;
        } else if inside {
            body.push_str(line);
        }
    }
    let der = base64::engine::general_purpose::STANDARD.decode(body.as_bytes()).map_err(|_| invalid())?;
    let key =
        if pkcs1 { ring::signature::RsaKeyPair::from_der(&der) } else { ring::signature::RsaKeyPair::from_pkcs8(&der) }
            .map_err(|_| invalid())?;
    let mut sig = vec![0u8; key.public().modulus_len()];
    key.sign(&ring::signature::RSA_PKCS1_SHA256, &ring::rand::SystemRandom::new(), message.as_bytes(), &mut sig)
        .map_err(|_| ApiError::new(500, "Internal error: EVP_DigestSignFinal failed"))?;
    Ok(sig)
}

fn form_headers() -> BTreeMap<String, String> {
    headers(&[("Content-Type", "application/x-www-form-urlencoded".into())])
}

/// `GCPEmbedder::mint_sa_access_token_once`: a service account's token and when it expires.
fn mint_sa_access_token(proxy: &Proxy, client_email: &str, pem: &str, token_uri: &str) -> ApiResult<(String, i64)> {
    let now = now_secs();
    let header = json!({"alg": "RS256", "typ": "JWT"});
    let claims = json!({
        "aud": token_uri,
        "exp": now + 3600,
        "iat": now,
        "iss": client_email,
        "scope": "https://www.googleapis.com/auth/cloud-platform",
    });
    let signing_input = format!(
        "{}.{}",
        base64url(ts_json::to_string(&header).as_bytes()),
        base64url(ts_json::to_string(&claims).as_bytes())
    );
    let sig = sign_jwt_rs256(&signing_input, pem)?;
    let body =
        format!("grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer&assertion={signing_input}.{}", base64url(&sig));
    let (code, res) = call_remote_api(proxy, token_uri, &body, form_headers());
    if code != 200 {
        if code == 408 {
            return Err(ApiError::new(408, "GCP API timeout."));
        }
        let j: Value =
            serde_json::from_str(&res).map_err(|_| ApiError::new(400, "Got malformed response from GCP API."))?;
        let msg = j.get("error").map_or(res, ts_json::to_string);
        return Err(ApiError::new(400, format!("GCP API error: {msg}")));
    }
    let j: Value =
        serde_json::from_str(&res).map_err(|_| ApiError::new(400, "Got malformed response from GCP API."))?;
    match (j.get("access_token").and_then(Value::as_str), j.get("expires_in").and_then(Value::as_i64)) {
        (Some(token), Some(expires_in)) => Ok((token.to_string(), now + expires_in)),
        _ => Err(ApiError::new(400, "GCP API error: access_token missing in response")),
    }
}

/// `GCPEmbedder::generate_access_token`: a new access token from the refresh token.
fn generate_access_token(
    proxy: &Proxy,
    refresh_token: &str,
    client_id: &str,
    client_secret: &str,
) -> ApiResult<String> {
    let body = format!(
        "grant_type=refresh_token&client_id={}&client_secret={}&refresh_token={}",
        crate::manager::url_encode(client_id),
        crate::manager::url_encode(client_secret),
        crate::manager::url_encode(refresh_token)
    );
    let (code, res) = call_remote_api(proxy, GCP_AUTH_TOKEN_URL, &body, form_headers());
    if code != 200 {
        if code == 408 {
            return Err(ApiError::new(408, "GCP API timeout."));
        }
        let j: Value =
            serde_json::from_str(&res).map_err(|_| ApiError::new(400, "Got malformed response from GCP API."))?;
        return Err(ApiError::new(
            400,
            match j.get("error").and_then(|e| e.get("message")).and_then(Value::as_str) {
                Some(m) => format!("GCP API error: {m}"),
                None => format!("GCP API error: {res}"),
            },
        ));
    }
    let j: Value =
        serde_json::from_str(&res).map_err(|_| ApiError::new(400, "Got malformed response from GCP API."))?;
    j.get("access_token")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| ApiError::new(400, "Got malformed response from GCP API."))
}

/// The `{"instances": [...]}` body of a GCP call.
fn gcp_body(texts: &[&str], task: &str, has_custom_dims: bool, num_dims: usize) -> Value {
    let instances: Vec<Value> = texts
        .iter()
        .map(|t| {
            let mut i = serde_json::Map::new();
            if !task.is_empty() {
                i.insert("task_type".into(), json!(task));
            }
            i.insert("content".into(), json!(t));
            Value::Object(i)
        })
        .collect();
    let mut body = json!({ "instances": instances });
    if has_custom_dims {
        body["parameters"] = json!({ "outputDimensionality": num_dims });
    }
    body
}

/// The validation call's error (`<who> API error: <message>`, else the body).
fn api_error(who: &str, res: &str) -> ApiError {
    ApiError::new(400, format!("{who} API error: {}", error_message(res).unwrap_or_else(|| res.to_string())))
}

/// v31 `EmbedderManager::validate_and_init_remote_model`'s check of the model: a call to it; the model's
/// number of dimensions.
pub fn validate(proxy: &Proxy, cfg: &Value, num_dims: usize, has_custom_dims: bool) -> ApiResult<usize> {
    let name = str_of(cfg, "model_name");
    match models::namespace(name) {
        Some("openai") => validate_openai(proxy, cfg, num_dims, has_custom_dims),
        Some("google") => validate_google(proxy, cfg),
        Some("gcp") => validate_gcp(proxy, cfg, num_dims, has_custom_dims),
        Some("azure") => validate_azure(proxy, cfg, num_dims, has_custom_dims),
        _ => Err(ApiError::new(400, "Invalid model namespace")),
    }
}

/// `OpenAIEmbedder::is_model_valid`.
fn validate_openai(proxy: &Proxy, cfg: &Value, num_dims: usize, has_custom_dims: bool) -> ApiResult<usize> {
    validate_string_properties(cfg, &["model_name", "api_key"])?;
    let url = cfg.get("url").and_then(Value::as_str).unwrap_or(OPENAI_URL);
    let path = cfg.get("path").and_then(Value::as_str).unwrap_or(OPENAI_CREATE_EMBEDDING);
    let name = str_of(cfg, "model_name");
    if models::namespace(name) != Some("openai") {
        return Err(ApiError::new(400, "Property `embed.model_config.model_name` malformed."));
    }
    let bare = models::name_without_namespace(name);
    let mut body = json!({ "input": "typesense", "model": bare });
    if has_custom_dims && bare != OPENAI_ADA_002 {
        body["dimensions"] = json!(num_dims);
    }
    let h = headers(&[
        ("Authorization", format!("Bearer {}", str_of(cfg, "api_key"))),
        ("Content-Type", "application/json".into()),
    ]);
    let (code, res) = call_remote_api(proxy, &openai_url(url, path), &ts_json::to_string(&body), h);
    if code == 401 && TEST_BUILD.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(num_dims);
    }
    embedding_dims("OpenAI", code, &res)
}

/// An OpenAI-style validation answer (`{"data": [{"embedding": […]}]}`): its embedding's length, else the
/// provider's timeout or error.
fn embedding_dims(who: &str, code: u16, res: &str) -> ApiResult<usize> {
    match code {
        408 => Err(ApiError::new(408, format!("{who} API timeout."))),
        200 => serde_json::from_str::<Value>(res)
            .ok()
            .and_then(|j| floats(&j["data"][0]["embedding"]))
            .map(|e| e.len())
            .ok_or_else(|| ApiError::new(400, format!("Got malformed response from {who} API."))),
        _ => Err(api_error(who, res)),
    }
}

/// `GoogleEmbedder::is_model_valid`.
fn validate_google(proxy: &Proxy, cfg: &Value) -> ApiResult<usize> {
    validate_string_properties(cfg, &["model_name", "api_key"])?;
    let name = str_of(cfg, "model_name");
    if models::namespace(name) != Some("google") {
        return Err(ApiError::new(400, "Property `embed.model_config.model_name` malformed."));
    }
    if models::name_without_namespace(name) != GOOGLE_SUPPORTED_MODEL {
        return Err(ApiError::new(400, "Property `embed.model_config.model_name` is not a supported Google model."));
    }
    let h = headers(&[("Content-Type", "application/json".into())]);
    let (code, res) = call_remote_api(
        proxy,
        &format!("{GOOGLE_CREATE_EMBEDDING}{}", str_of(cfg, "api_key")),
        r#"{"text":"test"}"#,
        h,
    );
    if code != 200 {
        if code == 408 {
            return Err(ApiError::new(408, "Google API timeout."));
        }
        return Err(api_error("Google", &res));
    }
    serde_json::from_str::<Value>(&res)
        .ok()
        .and_then(|j| floats(&j["embedding"]["value"]))
        .map(|e| e.len())
        .ok_or_else(|| ApiError::new(500, "Got malformed response from Google API."))
}

/// The answer of a GCP validation call: the number of dimensions.
fn gcp_validation_answer(code: u16, res: &str) -> ApiResult<usize> {
    if code != 200 {
        let j: Value =
            serde_json::from_str(res).map_err(|_| ApiError::new(400, "Got malformed response from GCP API."))?;
        if code == 408 {
            return Err(ApiError::new(408, "GCP API timeout."));
        }
        return Err(match j.get("error").and_then(|e| e.get("message")).and_then(Value::as_str) {
            Some(m) => ApiError::new(400, format!("GCP API error: {m}")),
            None => ApiError::new(400, format!("GCP API error: {res}")),
        });
    }
    let j: Value = serde_json::from_str(res).map_err(|_| ApiError::new(400, "Got malformed response from GCP API."))?;
    if j["predictions"].as_array().is_none_or(std::vec::Vec::is_empty)
        || j["predictions"][0].get("embeddings").is_none()
    {
        return Err(ApiError::new(400, "GCP API error: Invalid response"));
    }
    Ok(j["predictions"][0]["embeddings"]["values"].as_array().map_or(0, Vec::len))
}

/// `GCPEmbedder::is_model_valid`: a service account (its token minted once), or an OAuth access token with
/// its refresh token.
fn validate_gcp(proxy: &Proxy, cfg: &Value, num_dims: usize, has_custom_dims: bool) -> ApiResult<usize> {
    let body = ts_json::to_string(&gcp_body(&["typesense"], "", has_custom_dims, num_dims));
    let json_headers = |token: &str| {
        headers(&[("Content-Type", "application/json".into()), ("Authorization", format!("Bearer {token}"))])
    };
    if let Some(sa) = cfg.get("service_account").filter(|v| v.is_object()) {
        validate_string_properties(cfg, &["model_name", "project_id"])?;
        let name = str_of(cfg, "model_name");
        let region = cfg.get("region").and_then(Value::as_str).unwrap_or(GCP_DEFAULT_REGION);
        if models::namespace(name) != Some("gcp") {
            return Err(ApiError::new(400, "Invalid GCP model name"));
        }
        let (Some(email), Some(key)) =
            (sa.get("client_email").and_then(Value::as_str), sa.get("private_key").and_then(Value::as_str))
        else {
            return Err(ApiError::new(
                400,
                "Property `embed.model_config.service_account.client_email/private_key` missing or not a string.",
            ));
        };
        let token_uri = sa.get("token_uri").and_then(Value::as_str).unwrap_or(GCP_AUTH_TOKEN_URL);
        let (token, _) = mint_sa_access_token(proxy, email, &normalize_pem_newlines(key), token_uri)?;
        let url = gcp_url(str_of(cfg, "project_id"), models::name_without_namespace(name), region);
        let (code, res) = call_remote_api(proxy, &url, &body, json_headers(&token));
        return gcp_validation_answer(code, &res);
    }
    validate_string_properties(
        cfg,
        &["model_name", "project_id", "access_token", "refresh_token", "client_id", "client_secret"],
    )?;
    for k in ["document_task", "query_task", "region"] {
        if cfg.get(k).is_some_and(|v| !v.is_string()) {
            return Err(ApiError::new(400, format!("Property `embed.model_config.{k}` is not a string.")));
        }
    }
    let name = str_of(cfg, "model_name");
    let region = cfg.get("region").and_then(Value::as_str).unwrap_or(GCP_DEFAULT_REGION);
    if models::namespace(name) != Some("gcp") {
        return Err(ApiError::new(400, "Invalid GCP model name"));
    }
    let (refresh_token, client_id, client_secret) =
        (str_of(cfg, "refresh_token"), str_of(cfg, "client_id"), str_of(cfg, "client_secret"));
    let creds_err = || ApiError::new(400, "Invalid client_id, client_secret or refresh_token in `embed.model config'.");
    let url = gcp_url(str_of(cfg, "project_id"), models::name_without_namespace(name), region);
    let (mut code, mut res) = call_remote_api(proxy, &url, &body, json_headers(str_of(cfg, "access_token")));
    if code == 401 {
        let token = generate_access_token(proxy, refresh_token, client_id, client_secret).map_err(|_| creds_err())?;
        (code, res) = call_remote_api(proxy, &url, &body, json_headers(&token));
    }
    let dims = gcp_validation_answer(code, &res)?;
    generate_access_token(proxy, refresh_token, client_id, client_secret).map_err(|_| creds_err())?;
    Ok(dims)
}

/// `AzureEmbedder::is_model_valid`.
fn validate_azure(proxy: &Proxy, cfg: &Value, num_dims: usize, has_custom_dims: bool) -> ApiResult<usize> {
    validate_string_properties(cfg, &["model_name", "api_key", "url"])?;
    if models::namespace(str_of(cfg, "model_name")) != Some("azure") {
        return Err(ApiError::new(400, "Property `embed.model_config.model_name` malformed."));
    }
    let mut body = json!({ "input": "typesense" });
    if has_custom_dims {
        body["dimensions"] = json!(num_dims);
    }
    let h = headers(&[("api-key", str_of(cfg, "api_key").to_string()), ("Content-Type", "application/json".into())]);
    let (code, res) = call_remote_api(proxy, str_of(cfg, "url"), &ts_json::to_string(&body), h);
    embedding_dims("Azure", code, &res)
}

/// A GCP embedder's credentials (v31 `GCPEmbedder::AuthType`).
enum GcpAuth {
    OAuth { refresh_token: String, client_id: String, client_secret: String },
    ServiceAccount { client_email: String, private_key: String, token_uri: String },
}

/// What an embedder calls.
enum Kind {
    /// OpenAI, or Azure OpenAI (`azure`: the `api-key` header and no `model` in the body).
    OpenAi {
        url: String,
        model: String,
        azure: bool,
    },
    Google,
    Gcp {
        project_id: String,
        model: String,
        region: String,
        document_task: String,
        query_task: String,
        auth: GcpAuth,
        token: Mutex<(String, i64)>,
    },
}

/// v31 `TextEmbedder` of a remote model.
pub struct RemoteEmbedder {
    kind: Kind,
    /// The model's `api_key` (v31 `update_api_key` changes it in place).
    api_key: RwLock<String>,
    num_dims: usize,
    has_custom_dims: bool,
    /// The query cache's key prefix: the embedder's own key.
    cache_key: RwLock<String>,
}

static QUERY_CACHE: Mutex<Option<QueryCache>> = Mutex::new(None);

/// v31 `RemoteEmbedder::cache`: the last 100 query embeddings.
#[derive(Default)]
struct QueryCache {
    tick: u64,
    entries: HashMap<String, (u64, Vec<f32>)>,
}

fn cache_get(key: &str) -> Option<Vec<f32>> {
    let mut g = QUERY_CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let c = g.get_or_insert_with(QueryCache::default);
    c.tick += 1;
    let tick = c.tick;
    c.entries.get_mut(key).map(|(t, v)| {
        *t = tick;
        v.clone()
    })
}

fn cache_put(key: String, v: Vec<f32>) {
    let mut g = QUERY_CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let c = g.get_or_insert_with(QueryCache::default);
    c.tick += 1;
    if c.entries.len() >= QUERY_CACHE_CAPACITY
        && !c.entries.contains_key(&key)
        && let Some(oldest) = c.entries.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| k.clone())
    {
        c.entries.remove(&oldest);
    }
    let tick = c.tick;
    c.entries.insert(key, (tick, v));
}

impl RemoteEmbedder {
    /// v31 `TextEmbedder(model_config, num_dims, has_custom_dims)`.
    pub fn new(cfg: &Value, num_dims: usize, has_custom_dims: bool) -> ApiResult<Self> {
        let name = str_of(cfg, "model_name");
        let kind = match models::namespace(name) {
            Some("openai") => Kind::OpenAi {
                url: openai_url(
                    cfg.get("url").and_then(Value::as_str).unwrap_or(OPENAI_URL),
                    cfg.get("path").and_then(Value::as_str).unwrap_or(OPENAI_CREATE_EMBEDDING),
                ),
                model: models::name_without_namespace(name).to_string(),
                azure: false,
            },
            Some("azure") => Kind::OpenAi { url: str_of(cfg, "url").to_string(), model: String::new(), azure: true },
            Some("google") => Kind::Google,
            Some("gcp") => {
                let get = |k: &str, d: &str| cfg.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
                let auth = match cfg.get("service_account").filter(|v| v.is_object()) {
                    Some(sa) => GcpAuth::ServiceAccount {
                        client_email: str_of(sa, "client_email").to_string(),
                        private_key: normalize_pem_newlines(str_of(sa, "private_key")),
                        token_uri: sa
                            .get("token_uri")
                            .and_then(Value::as_str)
                            .unwrap_or(GCP_AUTH_TOKEN_URL)
                            .to_string(),
                    },
                    None => GcpAuth::OAuth {
                        refresh_token: get("refresh_token", ""),
                        client_id: get("client_id", ""),
                        client_secret: get("client_secret", ""),
                    },
                };
                let token = match auth {
                    GcpAuth::OAuth { .. } => get("access_token", ""),
                    GcpAuth::ServiceAccount { .. } => String::new(),
                };
                Kind::Gcp {
                    project_id: get("project_id", ""),
                    model: models::name_without_namespace(name).to_string(),
                    region: get("region", GCP_DEFAULT_REGION),
                    document_task: get("document_task", "RETRIEVAL_DOCUMENT"),
                    query_task: get("query_task", "RETRIEVAL_QUERY"),
                    auth,
                    token: Mutex::new((token, 0)),
                }
            }
            _ => return Err(ApiError::new(400, "Invalid model namespace")),
        };
        Ok(Self {
            kind,
            api_key: RwLock::new(str_of(cfg, "api_key").to_string()),
            num_dims,
            has_custom_dims,
            cache_key: RwLock::new(model_key(cfg, num_dims)),
        })
    }

    pub fn num_dim(&self) -> usize {
        self.num_dims
    }

    /// v31 `update_api_key` (GCP keeps its credentials).
    pub fn update_api_key(&self, cfg: &Value, api_key: &str) {
        if matches!(self.kind, Kind::Gcp { .. }) {
            return;
        }
        *self.api_key.write().unwrap_or_else(std::sync::PoisonError::into_inner) = api_key.to_string();
        let mut updated = cfg.clone();
        updated["api_key"] = json!(api_key);
        *self.cache_key.write().unwrap_or_else(std::sync::PoisonError::into_inner) = model_key(&updated, self.num_dims);
    }

    fn api_key(&self) -> String {
        self.api_key.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    fn sends_dims(&self, model: &str) -> bool {
        self.has_custom_dims && model != OPENAI_ADA_002
    }

    /// `embed_query(text, remote_embedder_timeout_ms, remote_embedding_num_tries)`.
    pub fn embed_query(&self, proxy: &Proxy, text: &str, timeout_ms: u64, num_tries: u64) -> Embedding {
        let key = format!("{}\u{0}{text}", self.cache_key.read().unwrap_or_else(std::sync::PoisonError::into_inner));
        if let Some(v) = cache_get(&key) {
            return Ok(v);
        }
        let res = match &self.kind {
            Kind::OpenAi { .. } => self
                .openai_call(proxy, &[text], timeout_ms, num_tries)
                .pop()
                .unwrap_or_else(|| Err(EmbedFailure::message(500, "Got malformed response from OpenAI API."))),
            Kind::Google => self.google_query(proxy, text, timeout_ms, num_tries),
            Kind::Gcp { query_task, .. } => self
                .gcp_call(proxy, &[text], query_task, timeout_ms, num_tries)
                .pop()
                .unwrap_or_else(|| Err(EmbedFailure::message(500, "Got malformed response from GCP API."))),
        };
        if let Ok(v) = &res {
            cache_put(key, v.clone());
        }
        res
    }

    /// `embed_documents(inputs, remote_embedding_batch_size, remote_embedding_timeout_ms, remote_embedding_num_tries)`.
    pub fn embed_documents(&self, proxy: &Proxy, inputs: &[String], opts: RemoteOpts) -> Vec<Embedding> {
        let texts: Vec<&str> = inputs.iter().map(String::as_str).collect();
        match &self.kind {
            Kind::OpenAi { .. } => texts
                .chunks(opts.batch_size.max(1))
                .flat_map(|b| self.openai_call(proxy, b, opts.timeout_ms, opts.num_tries))
                .collect(),
            Kind::Google => {
                let mut out = Vec::with_capacity(texts.len());
                let mut timeout_prev = false;
                for t in &texts {
                    let r = self.embed_query(proxy, t, opts.timeout_ms, opts.num_tries);
                    let timed_out = matches!(&r, Err(f) if f.status == 408);
                    if timed_out && timeout_prev {
                        // two consecutive timeouts fail the whole batch
                        let err = self.google_error(&json!({"text": t}), 408, "");
                        return vec![Err(EmbedFailure::new(408, err)); texts.len()];
                    }
                    timeout_prev = timed_out;
                    out.push(r);
                }
                out
            }
            // GCP takes at most 5 instances per request.
            Kind::Gcp { document_task, .. } => texts
                .chunks(5)
                .flat_map(|b| self.gcp_call(proxy, b, document_task, opts.timeout_ms, opts.num_tries))
                .collect(),
        }
    }

    /// `OpenAIEmbedder::get_error_json`.
    pub fn openai_error(url: &str, body: &Value, code: u16, res: &str) -> Value {
        let response = serde_json::from_str::<Value>(res)
            .unwrap_or_else(|_| json!({"error": "Malformed response from OpenAI API."}));
        let mut body = body.clone();
        if let Some(input) = body.get_mut("input").and_then(Value::as_array_mut) {
            input.truncate(1);
        }
        let mut e = json!({ "response": response, "request": { "url": url, "method": "POST", "body": body } });
        if let Some(m) = response.get("error").and_then(|x| x.get("message")).and_then(Value::as_str) {
            e["error"] = json!(format!("API error: {m}"));
        }
        if code == 408 {
            e["error"] = json!("API timeout.");
        }
        e
    }

    /// `OpenAIEmbedder::embed_documents(url, inputs, …)` (Azure's too): one call for the batch.
    fn openai_call(&self, proxy: &Proxy, inputs: &[&str], timeout_ms: u64, num_tries: u64) -> Vec<Embedding> {
        let Kind::OpenAi { url, model, azure } = &self.kind else { return Vec::new() };
        let mut body = json!({ "input": inputs });
        if self.sends_dims(model) {
            body["dimensions"] = json!(self.num_dims);
        }
        let mut h = headers(&[("Content-Type", "application/json".into())]);
        if *azure {
            h.insert("api-key".into(), self.api_key());
        } else {
            body["model"] = json!(model);
            h.insert("Authorization".into(), format!("Bearer {}", self.api_key()));
        }
        let (code, res) = call_remote_api(proxy, url, &ts_json::to_string(&body), with_tries(h, timeout_ms, num_tries));
        let per_input = |status: u16| -> Vec<Embedding> {
            let mut e = Self::openai_error(url, &body, code, &res);
            inputs
                .iter()
                .map(|i| {
                    e["request"]["body"]["input"] = json!([i]);
                    Err(EmbedFailure::new(status, e.clone()))
                })
                .collect()
        };
        if code != 200 {
            return per_input(code);
        }
        let Ok(j) = serde_json::from_str::<Value>(&res) else { return per_input(500) };
        let malformed = || Err(EmbedFailure::message(500, "Got malformed response from OpenAI API."));
        match j.get("data").and_then(Value::as_array) {
            Some(data) if data.len() == inputs.len() => data
                .iter()
                .map(|d| floats(&d["embedding"]).filter(|v| !v.is_empty()).map_or_else(malformed, Ok))
                .collect(),
            _ => inputs.iter().map(|_| malformed()).collect(),
        }
    }

    /// `GoogleEmbedder::get_error_json`.
    fn google_error(&self, body: &Value, code: u16, res: &str) -> Value {
        let response = serde_json::from_str::<Value>(res)
            .unwrap_or_else(|_| json!({"error": "Malformed response from Google API."}));
        let mut e = json!({ "response": response, "request": { "url": GOOGLE_CREATE_EMBEDDING, "method": "POST", "body": body } });
        if let Some(m) = response.get("error").and_then(|x| x.get("message")).and_then(Value::as_str) {
            e["error"] = json!(format!("Google API error: {m}"));
        }
        if code == 408 {
            e["error"] = json!("Google API timeout.");
        }
        e
    }

    fn google_query(&self, proxy: &Proxy, text: &str, timeout_ms: u64, num_tries: u64) -> Embedding {
        let body = json!({ "text": text });
        let h = with_tries(headers(&[("Content-Type", "application/json".into())]), timeout_ms, num_tries);
        let (code, res) = call_remote_api(
            proxy,
            &format!("{GOOGLE_CREATE_EMBEDDING}{}", self.api_key()),
            &ts_json::to_string(&body),
            h,
        );
        if code != 200 {
            return Err(EmbedFailure::new(code, self.google_error(&body, code, &res)));
        }
        serde_json::from_str::<Value>(&res)
            .ok()
            .and_then(|j| floats(&j["embedding"]["value"]))
            .ok_or_else(|| EmbedFailure::new(500, self.google_error(&body, code, &res)))
    }

    /// `GCPEmbedder::get_error_json`.
    fn gcp_error(&self, body: &Value, code: u16, res: &str) -> Value {
        let Kind::Gcp { project_id, model, region, .. } = &self.kind else { return Value::Null };
        let response =
            serde_json::from_str::<Value>(res).unwrap_or_else(|_| json!({"error": "Malformed response from GCP API."}));
        let mut e = json!({ "response": response, "request": { "url": gcp_url(project_id, model, region), "method": "POST", "body": body } });
        e["error"] = match response.get("error").and_then(|x| x.get("message")).and_then(Value::as_str) {
            Some(m) => json!(format!("GCP API error: {m}")),
            None => json!("Malformed response from GCP API."),
        };
        if code == 408 {
            e["error"] = json!("GCP API timeout.");
        }
        e
    }

    /// `GCPEmbedder::ensure_access_token`: the token to call with, minted or refreshed when needed.
    fn ensure_access_token(&self, proxy: &Proxy, force_refresh: bool) -> ApiResult<String> {
        let Kind::Gcp { auth, token, .. } = &self.kind else { return Ok(String::new()) };
        let mut t = token.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match auth {
            GcpAuth::ServiceAccount { client_email, private_key, token_uri } => {
                if !force_refresh && !t.0.is_empty() && now_secs() + 60 < t.1 {
                    return Ok(t.0.clone());
                }
                *t = mint_sa_access_token(proxy, client_email, private_key, token_uri)?;
            }
            GcpAuth::OAuth { refresh_token, client_id, client_secret } => {
                if !force_refresh && !t.0.is_empty() {
                    return Ok(t.0.clone());
                }
                t.0 = generate_access_token(proxy, refresh_token, client_id, client_secret)?;
            }
        }
        Ok(t.0.clone())
    }

    /// `GCPEmbedder::embed_query` / `embed_documents`: one `:predict` call, again with a new token after a 401.
    fn gcp_call(&self, proxy: &Proxy, inputs: &[&str], task: &str, timeout_ms: u64, num_tries: u64) -> Vec<Embedding> {
        let Kind::Gcp { project_id, model, region, .. } = &self.kind else { return Vec::new() };
        let body = gcp_body(inputs, task, self.has_custom_dims, self.num_dims);
        let all = |f: EmbedFailure| -> Vec<Embedding> { inputs.iter().map(|_| Err(f.clone())).collect() };
        let token = match self.ensure_access_token(proxy, false) {
            Ok(t) => t,
            Err(e) => return all(EmbedFailure::message(e.code, &e.message)),
        };
        let url = gcp_url(project_id, model, region);
        let call = |token: &str| {
            let h =
                headers(&[("Authorization", format!("Bearer {token}")), ("Content-Type", "application/json".into())]);
            call_remote_api(proxy, &url, &ts_json::to_string(&body), with_tries(h, timeout_ms, num_tries))
        };
        let (mut code, mut res) = call(&token);
        if code == 401 {
            match self.ensure_access_token(proxy, true) {
                Ok(t) => (code, res) = call(&t),
                Err(e) => return all(EmbedFailure::message(e.code, &e.message)),
            }
        }
        if code != 200 {
            return all(EmbedFailure::new(code, self.gcp_error(&body, code, &res)));
        }
        let Ok(j) = serde_json::from_str::<Value>(&res) else {
            return all(EmbedFailure::new(400, self.gcp_error(&body, code, &res)));
        };
        let malformed = || Err(EmbedFailure::message(500, "Got malformed response from GCP API."));
        match j.get("predictions").and_then(Value::as_array) {
            Some(p) if p.len() == inputs.len() => p
                .iter()
                .map(|x| floats(&x["embeddings"]["values"]).filter(|v| !v.is_empty()).map_or_else(malformed, Ok))
                .collect(),
            _ => inputs.iter().map(|_| malformed()).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_keys_like_v31() {
        let openai = json!({"model_name": "openai/text-embedding-3-large", "api_key": "k"});
        assert_eq!(model_key(&openai, 0), "openai/text-embedding-3-large:k");
        assert_eq!(model_key(&openai, 512), "openai/text-embedding-3-large:k:512");
        let gcp_sa = json!({"model_name": "gcp/gemini-embedding-001", "project_id": "p", "service_account": {"client_email": "e@x"}});
        assert_eq!(model_key(&gcp_sa, 768), "gcp/gemini-embedding-001:p:sa:e@x:us-central1:768");
        let gcp = json!({"model_name": "gcp/m", "project_id": "p", "client_secret": "s", "region": "us-west1"});
        assert_eq!(model_key(&gcp, 0), "gcp/m:p:s:us-west1");
        assert_eq!(model_key(&json!({"model_name": "ts/e5-small"}), 0), "");
    }

    #[test]
    fn openai_urls_like_v31() {
        assert_eq!(openai_url(OPENAI_URL, OPENAI_CREATE_EMBEDDING), "https://api.openai.com/v1/embeddings");
        assert_eq!(openai_url("https://api.openai.com/", "x"), "https://api.openai.com/v1/embeddings");
        assert_eq!(openai_url("http://host:8080", "x"), "http://host:8080/v1/embeddings");
        assert_eq!(openai_url("http://host/v1", "x"), "http://host/v1/embeddings");
        assert_eq!(openai_url("http://host/v1/", "x"), "http://host/v1/embeddings");
        assert_eq!(openai_url("http://host/v1/embeddings", "x"), "http://host/v1/embeddings");
        assert_eq!(openai_url("http://host/v1/embeddings/", "x"), "http://host/v1/embeddings");
        assert_eq!(openai_url("http://localhost:11434/", "x"), "http://localhost:11434/v1/embeddings");
    }

    #[test]
    fn bad_private_key_is_a_400() {
        let e = sign_jwt_rs256("x", "-----BEGIN PRIVATE KEY-----\ndummy\n-----END PRIVATE KEY-----")
            .expect_err("not a key");
        assert_eq!((e.code, e.message.as_str()), (400, "Invalid service_account.private_key format."));
        assert_eq!(normalize_pem_newlines("a\\nb"), "a\nb");
        assert_eq!(crate::manager::url_encode("a+b/c&d"), "a%2Bb%2Fc%26d");
    }

    /// An OpenAI-compatible service on localhost: `Bearer good` embeds each input as `[len, 1, 2]`, any other
    /// key is a 401 with OpenAI's error body. Answers `n` requests.
    fn mock_openai(n: usize) -> (String, std::thread::JoinHandle<Vec<Value>>) {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!("http://{}", listener.local_addr().expect("addr"));
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for stream in listener.incoming().take(n) {
                let mut stream = stream.expect("stream");
                let mut reader = BufReader::new(stream.try_clone().expect("clone"));
                let (mut len, mut auth) = (0usize, String::new());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).expect("line");
                    let l = line.trim_end().to_ascii_lowercase();
                    if l.is_empty() {
                        break;
                    }
                    if let Some(v) = l.strip_prefix("content-length:") {
                        len = v.trim().parse().expect("len");
                    }
                    if let Some(v) = line
                        .trim_end()
                        .strip_prefix("Authorization:")
                        .or_else(|| line.trim_end().strip_prefix("authorization:"))
                    {
                        auth = v.trim().to_string();
                    }
                }
                let mut body = vec![0u8; len];
                reader.read_exact(&mut body).expect("body");
                let req: Value = serde_json::from_slice(&body).expect("json");
                let (status, res) = if auth == "Bearer good" {
                    let inputs: Vec<String> = match &req["input"] {
                        Value::String(s) => vec![s.clone()],
                        v => {
                            v.as_array().expect("inputs").iter().map(|x| x.as_str().expect("str").to_string()).collect()
                        }
                    };
                    let data: Vec<Value> =
                        inputs.iter().map(|t| json!({"embedding": [t.len() as f64, 1.0, 2.0]})).collect();
                    (200, json!({ "data": data }))
                } else {
                    (401, json!({"error": {"message": "Incorrect API key provided"}}))
                };
                seen.push(req);
                let out = ts_json::to_string(&res);
                let reason = if status == 200 { "OK" } else { "Unauthorized" };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
                    out.len()
                );
            }
            seen
        });
        (url, h)
    }

    #[test]
    fn openai_compatible_service_end_to_end() {
        let proxy = Proxy::new("", 1000, false);
        let (url, server) = mock_openai(5);
        let cfg = json!({"model_name": "openai/text-embedding-3-small", "api_key": "good", "url": url});
        assert_eq!(validate(&proxy, &cfg, 0, false).expect("valid"), 3);
        let e = RemoteEmbedder::new(&cfg, 3, false).expect("embedder");
        let docs = e.embed_documents(
            &proxy,
            &["ab".into(), "abcd".into(), "x".into()],
            RemoteOpts { batch_size: 2, ..RemoteOpts::default() },
        );
        assert_eq!(docs, vec![Ok(vec![2.0, 1.0, 2.0]), Ok(vec![4.0, 1.0, 2.0]), Ok(vec![1.0, 1.0, 2.0])]);
        assert_eq!(e.embed_query(&proxy, "hello", 5000, 2), Ok(vec![5.0, 1.0, 2.0]));
        // the second ask comes from the query cache: no request
        assert_eq!(e.embed_query(&proxy, "hello", 5000, 2), Ok(vec![5.0, 1.0, 2.0]));
        let bad = json!({"model_name": "openai/text-embedding-3-small", "api_key": "bad", "url": url});
        let err = validate(&proxy, &bad, 0, false).expect_err("401");
        assert_eq!((err.code, err.message.as_str()), (400, "OpenAI API error: Incorrect API key provided"));
        let seen = server.join().expect("server");
        assert_eq!(seen.len(), 5);
        assert_eq!(seen[1]["input"], json!(["ab", "abcd"]));
        assert_eq!(seen[1]["model"], json!("text-embedding-3-small"));
        assert_eq!(seen[2]["input"], json!(["x"]));
    }

    #[test]
    fn failed_batch_reports_each_input() {
        let proxy = Proxy::new("", 1000, false);
        let (url, server) = mock_openai(1);
        let cfg = json!({"model_name": "openai/text-embedding-3-small", "api_key": "bad", "url": url});
        let e = RemoteEmbedder::new(&cfg, 3, true).expect("embedder");
        let docs = e.embed_documents(&proxy, &["one".into(), "two".into()], RemoteOpts::default());
        let errs: Vec<EmbedFailure> = docs.into_iter().map(|d| d.expect_err("401")).collect();
        assert_eq!(errs[0].status, 401);
        assert_eq!(errs[0].error["error"], json!("API error: Incorrect API key provided"));
        assert_eq!(errs[0].error["request"]["body"]["input"], json!(["one"]));
        assert_eq!(errs[1].error["request"]["body"]["input"], json!(["two"]));
        assert_eq!(errs[1].error["request"]["body"]["dimensions"], json!(3));
        server.join().expect("server");
    }

    /// A service account key as GCP's JSON carries it (newlines escaped), PKCS#8 or PKCS#1: the JWT verifies
    /// with the key's public half. The keys are test-only (tests/data).
    #[test]
    fn service_account_jwt_is_rs256() {
        use ring::signature::{KeyPair, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        let pkcs8 = std::fs::read_to_string(dir.join("test_rsa_pkcs8.pem")).expect("pkcs8 key");
        let pkcs1 = std::fs::read_to_string(dir.join("test_rsa_pkcs1.pem")).expect("pkcs1 key");
        let escaped = pkcs8.replace('\n', "\\n");
        let pem = normalize_pem_newlines(&escaped);
        let sig = sign_jwt_rs256("header.claims", &pem).expect("signed");
        let lines: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
        let der = base64::engine::general_purpose::STANDARD.decode(lines).expect("der");
        let key = ring::signature::RsaKeyPair::from_pkcs8(&der).expect("key");
        let public = UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key.public_key().as_ref().to_vec());
        public.verify(b"header.claims", &sig).expect("verifies");
        let sig1 = sign_jwt_rs256("header.claims", &pkcs1).expect("signed with pkcs1");
        public.verify(b"header.claims", &sig1).expect("same key, pkcs1 form");
    }

    #[test]
    fn query_cache_keeps_the_last_100() {
        for i in 0..150 {
            cache_put(format!("cache-test-{i}"), vec![i as f32]);
        }
        assert_eq!(cache_get("cache-test-149"), Some(vec![149.0]));
        assert_eq!(cache_get("cache-test-0"), None);
    }
}
