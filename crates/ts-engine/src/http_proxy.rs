//! v31 `HttpProxy` (src/http_proxy.cpp: a 30 s cache of successful answers, retries), behind `POST /proxy` and
//! `POST /proxy_sse` (v31 `post_proxy`, `post_proxy_sse`, core_api.cpp:3187, 3508) and the remote model calls
//! (`RemoteEmbedder::call_remote_api` sends through it), with `APIAcl`
//! (include/api_acl.h: a 10 s throttle, the source IP allowlist, destinations outside the disallowed CIDRs).
//!
//! Where v31 is wrong the Rust proxy does it right:
//! - a redirect is followed only to a destination the ACL allows (curl follows any `Location`, so a public URL
//!   that redirects reaches a disallowed network);
//! - `PUT` and `DELETE` send the request's headers (v31's `put_response` / `delete_response` drop them);
//! - a non-numeric `timeout_ms` or `num_try` header is a 400 (v31's `std::stoul` throws).

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use ts_auth::acl::ApiAcl;

/// v31 `HttpProxy::default_timeout_ms` / `default_num_try`.
const DEFAULT_TIMEOUT_MS: u64 = 60_000;
const DEFAULT_NUM_TRY: u64 = 2;
/// v31's `LRU::TimedCache(30s)` (128 entries).
const CACHE_TTL: Duration = Duration::from_secs(30);
const CACHE_CAPACITY: usize = 128;
const MAX_REDIRECTS: usize = 30;

/// A proxied answer (v31 `http_proxy_res_t`); v31 answers it as JSON whatever the upstream sent.
#[derive(Debug, Clone)]
pub struct ProxyRes {
    pub status: u16,
    pub body: Vec<u8>,
}

fn json_res(status: u16, v: &Value) -> ProxyRes {
    ProxyRes { status, body: ts_json::to_string(v).into_bytes() }
}

/// The request a proxy call makes.
#[derive(Debug)]
pub struct ProxyReq {
    pub url: String,
    pub method: String,
    pub body: String,
    pub headers: BTreeMap<String, String>,
    pub ssl_verify: bool,
}

/// v31 `HttpProxy` with its `APIAcl` and the source rules of `Config`.
pub struct Proxy {
    pub acl: ApiAcl,
    /// The cluster peers' IPs (v31 `update_proxy_src_ips`); a single node has none.
    allowed_src_ips: std::sync::RwLock<Vec<String>>,
    /// `proxy-allow-only-peer-src-ips`.
    allow_only_peer_src_ips: bool,
    cache: Mutex<HashMap<u64, (Instant, ProxyRes)>>,
}

fn agent(timeout_ms: u64, verify: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_millis(timeout_ms)))
        .timeout_connect(Some(Duration::from_millis(4000.min(timeout_ms.max(1)))))
        .user_agent("Typesense/1.0")
        .tls_config(ureq::tls::TlsConfig::builder().disable_verification(!verify).build())
        .build()
        .into()
}

/// The URL a `Location` points to from `base`.
fn resolve_location(base: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    let scheme_end = base.find("://").map_or(0, |i| i + 3);
    let path_start = base[scheme_end..].find('/').map_or(base.len(), |i| scheme_end + i);
    if location.starts_with('/') {
        return format!("{}{location}", &base[..path_start]);
    }
    let dir_end = base[..base.find(['?', '#']).unwrap_or(base.len())]
        .rfind('/')
        .filter(|i| *i >= path_start)
        .map_or(base.len(), |i| i + 1);
    let prefix = if dir_end == base.len() && path_start == base.len() {
        format!("{base}/")
    } else {
        base[..dir_end].to_string()
    };
    format!("{prefix}{location}")
}

/// The upstream status of a failed call (curl: a timeout is 408, anything else 500).
fn failure_status(e: &ureq::Error) -> u16 {
    if matches!(e, ureq::Error::Timeout(_)) { 408 } else { 500 }
}

impl Proxy {
    /// v31 `set_disallowed_dest_cidrs(proxy-disallowed-dest-cidrs)`, `set_rate_limit_10s(proxy-rate-limit)`.
    pub fn new(disallowed_dest_cidrs: &str, rate_limit_10s: usize, allow_only_peer_src_ips: bool) -> Self {
        let acl = ApiAcl::new();
        acl.set_disallowed_dest_cidrs(disallowed_dest_cidrs);
        acl.set_rate_limit_10s(rate_limit_10s);
        Self { acl, allowed_src_ips: Default::default(), allow_only_peer_src_ips, cache: Mutex::new(HashMap::new()) }
    }

    /// v31 `APIAcl::is_allowed(client_ip, url, proxy_allowed_src_ips, proxy_allow_only_peer_src_ips)`.
    pub fn is_allowed(&self, client_ip: &str, url: &str) -> bool {
        self.acl.is_allowed(
            client_ip,
            url,
            &self.allowed_src_ips.read().expect("src ips"),
            self.allow_only_peer_src_ips,
        )
    }

    /// v31 `Config::update_proxy_src_ips`: the peers' addresses, from the resolved nodes configuration.
    pub fn set_allowed_src_ips(&self, ips: Vec<String>) {
        *self.allowed_src_ips.write().expect("src ips") = ips;
    }

    /// Sends `r`: the response, or a failure status. A GET follows redirects (v31 sets `CURLOPT_FOLLOWLOCATION`
    /// for `get_response` only), each one to a destination the ACL allows.
    fn request(&self, r: &ProxyReq, method: &str, timeout_ms: u64) -> Result<ureq::http::Response<ureq::Body>, u16> {
        let agent = agent(timeout_ms, r.ssl_verify);
        let mut url = r.url.clone();
        for _ in 0..=MAX_REDIRECTS {
            let result = match method {
                "GET" | "DELETE" => {
                    let mut b = if method == "GET" { agent.get(&url) } else { agent.delete(&url) };
                    for (k, v) in &r.headers {
                        b = b.header(k, v);
                    }
                    b.call()
                }
                _ => {
                    let mut b = if method == "PUT" { agent.put(&url) } else { agent.post(&url) };
                    for (k, v) in &r.headers {
                        b = b.header(k, v);
                    }
                    // curl's default for `CURLOPT_POSTFIELDS`.
                    if !r.headers.keys().any(|k| k.eq_ignore_ascii_case("content-type")) {
                        b = b.header("Content-Type", "application/x-www-form-urlencoded");
                    }
                    b.send(r.body.as_bytes())
                }
            };
            let res = result.map_err(|e| failure_status(&e))?;
            let status = res.status().as_u16();
            let location = res.headers().get("location").and_then(|l| l.to_str().ok()).map(str::to_string);
            match (method, status, location) {
                ("GET", 301 | 302 | 303 | 307 | 308, Some(loc)) => {
                    url = resolve_location(&url, &loc);
                    if !self.acl.destination_allowed(&url) {
                        return Err(400);
                    }
                }
                _ => return Ok(res),
            }
        }
        Err(500)
    }

    /// v31 `HttpProxy::call`.
    fn call(&self, r: &ProxyReq, timeout_ms: u64) -> ProxyRes {
        match r.method.as_str() {
            "GET" | "POST" | "PUT" | "DELETE" => match self.request(r, &r.method, timeout_ms) {
                Ok(mut res) => {
                    let status = res.status().as_u16();
                    match res.body_mut().with_config().limit(u64::MAX).read_to_vec() {
                        Ok(body) => ProxyRes { status, body },
                        Err(e) => ProxyRes { status: failure_status(&e), body: Vec::new() },
                    }
                }
                Err(400) => json_res(400, &json!({"message": "Bad request."})),
                Err(status) => ProxyRes { status, body: Vec::new() },
            },
            // The upstream body as it arrived, chunk by chunk.
            "POST_STREAM" => match self.request(r, "POST", timeout_ms) {
                Ok(mut res) => {
                    let status = res.status().as_u16();
                    let mut chunks: Vec<String> = Vec::new();
                    let mut reader = res.body_mut().with_config().limit(u64::MAX).reader();
                    let mut buf = vec![0u8; 16 * 1024];
                    loop {
                        match reader.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => chunks.push(String::from_utf8_lossy(&buf[..n]).into_owned()),
                            Err(_) => break,
                        }
                    }
                    json_res(status, &json!({"response": chunks}))
                }
                Err(400) => json_res(400, &json!({"message": "Bad request."})),
                Err(status) => json_res(status, &json!({"response": []})),
            },
            _ => json_res(
                400,
                &json!({"message": "Parameter `method` must be one of GET, POST, POST_STREAM, PUT, DELETE."}),
            ),
        }
    }

    /// v31 `HttpProxy::send`: `timeout_ms` and `num_try` taken from the headers, a cached answer when one is
    /// younger than 30 s, retries while the upstream times out or fails, the answer cached when it is a 200.
    pub fn send(&self, mut r: ProxyReq) -> ProxyRes {
        let mut num = |k: &str, default: u64| -> Result<u64, ()> {
            match r.headers.remove(k) {
                None => Ok(default),
                Some(v) => v.trim().parse::<u64>().map_err(|_| ()),
            }
        };
        let (Ok(timeout_ms), Ok(num_try)) = (num("timeout_ms", DEFAULT_TIMEOUT_MS), num("num_try", DEFAULT_NUM_TRY))
        else {
            return json_res(400, &json!({"message": "Bad request."}));
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&r.url, &r.method, &r.body, r.ssl_verify, &r.headers).hash(&mut h);
        let key = h.finish();
        {
            let mut cache = self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            cache.retain(|_, (t, _)| t.elapsed() < CACHE_TTL);
            if let Some((_, res)) = cache.get(&key) {
                return res.clone();
            }
        }
        let mut res = json_res(500, &json!({}));
        for _ in 0..num_try.max(1) {
            res = self.call(&r, timeout_ms);
            if res.status != 408 && res.status < 500 {
                break;
            }
            eprintln!("Proxy call failed, status_code: {}, timeout_ms: {timeout_ms}, num_try: {num_try}", res.status);
        }
        if res.status == 408 {
            res = json_res(408, &json!({"message": "Server error on remote server. Please try again later."}));
        }
        if res.status == 200 {
            let mut cache = self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if cache.len() >= CACHE_CAPACITY
                && let Some(oldest) = cache.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| *k)
            {
                cache.remove(&oldest);
            }
            cache.insert(key, (Instant::now(), res.clone()));
        }
        res
    }

    /// v31 `HttpProxy::call_sse` + `HttpClient::post_response_sse`: the upstream response to stream, or the
    /// failure answer (`{"message", "error": {"message"}}`).
    pub fn open_sse(&self, r: &ProxyReq, timeout_ms: u64) -> Result<ureq::http::Response<ureq::Body>, ProxyRes> {
        match self.request(r, "POST", timeout_ms) {
            Ok(res) => Ok(res),
            Err(400) => Err(json_res(400, &json!({"message": "Bad request."}))),
            Err(status) => {
                let message = if status == 408 {
                    "Remote server request timed out."
                } else {
                    "Server error on remote server. Please try again later."
                };
                Err(json_res(status, &json!({"message": message, "error": {"message": message}})))
            }
        }
    }
}

/// The body of `/proxy` and `/proxy_sse` checked as v31 does: (url, method, body, headers, ssl_verify), or the
/// 400 message.
pub fn parse_request(body: &[u8]) -> Result<ProxyReq, &'static str> {
    let Ok(v) = ts_json::nl::parse(body) else { return Err("Bad JSON.") };
    let (Some(url), Some(method)) = (v.get("url"), v.get("method")) else { return Err("Missing required fields.") };
    let (Some(url), Some(method)) = (url.as_str().filter(|s| !s.is_empty()), method.as_str().filter(|s| !s.is_empty()))
    else {
        return Err("URL and method must be non-empty strings.");
    };
    if v.get("body").is_some_and(|b| !b.is_string()) {
        return Err("Body must be a string.");
    }
    if v.get("headers").is_some_and(|h| !h.is_object()) {
        return Err("Headers must be a JSON object.");
    }
    if v.get("ssl_verify").is_some_and(|s| !s.is_boolean()) {
        return Err("SSL verify must be a boolean.");
    }
    let mut headers = BTreeMap::new();
    if let Some(Value::Object(h)) = v.get("headers") {
        for (k, val) in h {
            // v31 `get<unordered_map<string, string>>` throws on a non-string value.
            let Some(s) = val.as_str() else { return Err("Bad JSON.") };
            headers.insert(k.clone(), s.to_string());
        }
    }
    Ok(ProxyReq {
        url: url.to_string(),
        method: method.to_string(),
        body: v.get("body").and_then(Value::as_str).unwrap_or("").to_string(),
        headers,
        ssl_verify: v.get("ssl_verify").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// `timeout_ms` of an SSE request (v31 passes the default).
pub fn sse_timeout_ms() -> u64 {
    DEFAULT_TIMEOUT_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations() {
        assert_eq!(resolve_location("http://h:1/a/b?c", "/x"), "http://h:1/x");
        assert_eq!(resolve_location("http://h/a/b", "c"), "http://h/a/c");
        assert_eq!(resolve_location("http://h", "c"), "http://h/c");
        assert_eq!(resolve_location("http://h/a", "https://o/p"), "https://o/p");
    }

    #[test]
    fn request_checks() {
        assert_eq!(parse_request(b"{").unwrap_err(), "Bad JSON.");
        assert_eq!(parse_request(br#"{"url": "x"}"#).unwrap_err(), "Missing required fields.");
        assert_eq!(
            parse_request(br#"{"url": "", "method": "GET"}"#).unwrap_err(),
            "URL and method must be non-empty strings."
        );
        assert_eq!(
            parse_request(br#"{"url": "u", "method": "GET", "body": 1}"#).unwrap_err(),
            "Body must be a string."
        );
        assert_eq!(
            parse_request(br#"{"url": "u", "method": "GET", "headers": []}"#).unwrap_err(),
            "Headers must be a JSON object."
        );
        assert_eq!(
            parse_request(br#"{"url": "u", "method": "GET", "ssl_verify": "y"}"#).unwrap_err(),
            "SSL verify must be a boolean."
        );
        assert_eq!(parse_request(br#"{"url": "u", "method": "GET", "headers": {"a": 1}}"#).unwrap_err(), "Bad JSON.");
        let r =
            parse_request(br#"{"url": "u", "method": "POST", "body": "b", "headers": {"a": "1"}, "ssl_verify": true}"#)
                .unwrap();
        assert!(r.ssl_verify && r.body == "b" && r.headers["a"] == "1");
    }
}
