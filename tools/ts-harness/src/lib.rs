//! Shared pieces of `ts-diff` and `ts-bench`: the request corpus, an HTTP client that sends a corpus
//! entry exactly as written, the recorded-response format, and the structural JSON comparison.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::time::{Duration, Instant};

pub mod compare;
pub mod endpoints;

/// One corpus line. `query` keeps the order it was written in (serde_json `preserve_order`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Request {
    pub id: String,
    #[serde(default)]
    pub source: String,
    pub kind: String,
    pub method: String,
    pub path: String,
    #[serde(default)]
    pub query: Map<String, Value>,
    #[serde(default)]
    pub body: Option<Value>,
    #[serde(default)]
    pub body_text: Option<String>,
    #[serde(default)]
    pub step: Option<i64>,
    /// For state the server settles in the background (async references): resend once a second,
    /// up to this many seconds, until two responses in a row are equal.
    #[serde(default)]
    pub settle_s: Option<u64>,
    /// Set where the reference server (v31) is known to be wrong; the diff reports it apart.
    #[serde(default)]
    pub known_v31_bug: Option<String>,
    /// Extra or overriding headers, e.g. a wrong API key for the 401 case.
    #[serde(default)]
    pub headers: Map<String, Value>,
    /// Milliseconds to wait before sending (work the server does in the background, such as a flush).
    #[serde(default)]
    pub delay_ms: Option<u64>,
}

pub fn read_jsonl<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Vec<T>> {
    let f = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut out = Vec::new();
    for (n, line) in BufReader::new(f).lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        out.push(serde_json::from_str(&line).with_context(|| format!("{}:{}", path.display(), n + 1))?);
    }
    Ok(out)
}

/// Reads entries in replay order: reads and errors as listed, then writes by `step`.
pub fn load_corpus(path: &Path, kinds: &[String], only: Option<&str>) -> Result<Vec<Request>> {
    let all: Vec<Request> = read_jsonl(path)?;
    let mut seen = std::collections::HashSet::new();
    for r in &all {
        if !seen.insert(r.id.clone()) {
            bail!("duplicate corpus id {}", r.id);
        }
    }
    let keep = |r: &Request| {
        (kinds.is_empty() || kinds.iter().any(|k| k == &r.kind)) && only.is_none_or(|p| r.id.starts_with(p))
    };
    let mut first: Vec<Request> = all.iter().filter(|r| r.kind != "write" && keep(r)).cloned().collect();
    let mut writes: Vec<Request> = all.iter().filter(|r| r.kind == "write" && keep(r)).cloned().collect();
    writes.sort_by_key(|r| r.step.unwrap_or(i64::MAX));
    first.extend(writes);
    Ok(first)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recorded {
    pub id: String,
    pub status: u16,
    #[serde(default)]
    pub content_type: String,
    /// "json", "jsonl", "sse" (server-sent events, one value per `data:` line) or "text".
    pub format: String,
    /// Parsed body: the JSON value, or an array with one value per JSONL line.
    #[serde(default)]
    pub body: Value,
    /// Raw body, kept for JSONL and text so byte-level differences stay visible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub ms: f64,
}

pub struct Client {
    base: String,
    key: String,
    agent: ureq::Agent,
}

impl Client {
    pub fn new(base: &str, key_file: &Path) -> Result<Self> {
        Self::with_timeout(base, key_file, Duration::from_secs(900))
    }

    pub fn with_timeout(base: &str, key_file: &Path, timeout: Duration) -> Result<Self> {
        let key = std::fs::read_to_string(key_file)
            .with_context(|| format!("read {}", key_file.display()))?
            .trim()
            .to_string();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
            .max_idle_connections_per_host(64)
            .build()
            .into();
        Ok(Self { base: base.trim_end_matches('/').to_string(), key, agent })
    }

    pub fn get_json(&self, path: &str) -> Result<Value> {
        let r = self.send(&Request {
            id: String::new(),
            source: String::new(),
            kind: "read".into(),
            method: "GET".into(),
            path: path.into(),
            query: Map::new(),
            body: None,
            body_text: None,
            step: None,
            settle_s: None,
            known_v31_bug: None,
            headers: Map::new(),
            delay_ms: None,
        })?;
        Ok(r.body)
    }

    /// Like `send`, but a transport failure (timeout, reset) becomes a recorded response with
    /// status 0 and format "error", so a replay can continue past a server that never answers.
    pub fn send_or_record_error(&self, req: &Request) -> Recorded {
        if let Some(ms) = req.delay_ms {
            std::thread::sleep(Duration::from_millis(ms));
        }
        let first = self.send_once_or_error(req);
        let Some(limit) = req.settle_s else { return first };
        let deadline = Instant::now() + Duration::from_secs(limit);
        let mut prev = first;
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_secs(1));
            let next = self.send_once_or_error(req);
            if next.status == prev.status && next.body == prev.body && next.text == prev.text {
                return next;
            }
            prev = next;
        }
        prev
    }

    fn send_once_or_error(&self, req: &Request) -> Recorded {
        let start = Instant::now();
        self.send(req).unwrap_or_else(|e| Recorded {
            id: req.id.clone(),
            status: 0,
            content_type: String::new(),
            format: "error".into(),
            body: Value::String(format!("{e:#}").lines().last().unwrap_or("").trim().to_string()),
            text: None,
            ms: start.elapsed().as_secs_f64() * 1000.0,
        })
    }

    pub fn send(&self, req: &Request) -> Result<Recorded> {
        let (mut resp, start) = self.call(req)?;
        let status = resp.status().as_u16();
        let content_type = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let mut raw = Vec::new();
        resp.body_mut().as_reader().read_to_end(&mut raw)?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let text = String::from_utf8_lossy(&raw).into_owned();
        let (format, body, keep_text) = parse_body(&text);
        Ok(Recorded {
            id: req.id.clone(),
            status,
            content_type,
            format: format.into(),
            body,
            text: keep_text.then_some(text),
            ms,
        })
    }

    /// Status and milliseconds to the body's last byte, the body dropped as it arrives. For timing only: a
    /// multi-gigabyte export parsed as `send` does would take the client's memory past the server's.
    pub fn time(&self, req: &Request) -> Result<(u16, f64)> {
        let (mut resp, start) = self.call(req)?;
        let status = resp.status().as_u16();
        std::io::copy(&mut resp.body_mut().as_reader(), &mut std::io::sink())?;
        Ok((status, start.elapsed().as_secs_f64() * 1000.0))
    }

    fn call(&self, req: &Request) -> Result<(ureq::http::Response<ureq::Body>, Instant)> {
        let url = format!("{}{}", self.base, req.path);
        let mut headers: Vec<(String, String)> = vec![("X-TYPESENSE-API-KEY".into(), self.key.clone())];
        for (k, v) in &req.headers {
            let v = v.as_str().map_or_else(|| v.to_string(), str::to_string);
            headers.retain(|(hk, _)| !hk.eq_ignore_ascii_case(k));
            headers.push((k.clone(), v));
        }
        let query = req
            .query
            .iter()
            .map(|(k, v)| {
                let v = v.as_str().map_or_else(|| v.to_string(), str::to_string);
                format!("{}={}", urlencode(k), urlencode(&v))
            })
            .collect::<Vec<_>>()
            .join("&");
        let url = if query.is_empty() { url } else { format!("{url}?{query}") };
        let (payload, ctype): (Option<Vec<u8>>, &str) = match (&req.body_text, &req.body) {
            (Some(t), _) => (Some(t.clone().into_bytes()), "text/plain"),
            (None, Some(Value::Null) | None) => (None, "application/json"),
            (None, Some(v)) => (Some(serde_json::to_vec(v)?), "application/json"),
        };

        let start = Instant::now();
        let resp = match req.method.as_str() {
            "GET" | "DELETE" => {
                let mut b = if req.method == "GET" { self.agent.get(&url) } else { self.agent.delete(&url) };
                for (k, v) in &headers {
                    b = b.header(k, v);
                }
                match payload {
                    Some(p) => b.header("Content-Type", ctype).force_send_body().send(&p[..]),
                    None => b.call(),
                }
            }
            "POST" | "PUT" | "PATCH" => {
                let mut b = match req.method.as_str() {
                    "POST" => self.agent.post(&url),
                    "PUT" => self.agent.put(&url),
                    _ => self.agent.patch(&url),
                };
                for (k, v) in &headers {
                    b = b.header(k, v);
                }
                b.header("Content-Type", ctype).send(&payload.unwrap_or_default()[..])
            }
            m => bail!("unsupported method {m} in {}", req.id),
        }
        .with_context(|| format!("{} {} ({})", req.method, req.path, req.id))?;
        Ok((resp, start))
    }
}

/// JSON if the whole body parses; JSONL if every non-empty line does (import and export bodies);
/// otherwise text.
fn parse_body(text: &str) -> (&'static str, Value, bool) {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return ("json", v, false);
    }
    // Split on '\n' only, as clients do: a U+2028 inside a line must not split it.
    let lines: Vec<&str> = text.split('\n').filter(|l| !l.trim().is_empty()).collect();
    if !lines.is_empty() {
        let parsed: Result<Vec<Value>, _> = lines.iter().map(|l| serde_json::from_str::<Value>(l)).collect();
        if let Ok(p) = parsed {
            return ("jsonl", Value::Array(p), true);
        }
        // Server-sent events (a streamed conversation answer): each `data:` payload, as JSON when it parses.
        if lines.iter().all(|l| l.starts_with("data:")) {
            let events = lines
                .iter()
                .map(|l| {
                    let payload = l["data:".len()..].trim_start();
                    serde_json::from_str::<Value>(payload).unwrap_or_else(|_| Value::from(payload))
                })
                .collect();
            return ("sse", Value::Array(events), true);
        }
    }
    ("text", Value::Null, true)
}

/// Python's `urllib.parse.urlencode` encoding (quote_plus, nothing safe): the corpus measures
/// query-string lengths this way, e.g. the 4000-character limit cases.
pub fn urlencode(s: &str) -> String {
    ts_json::encode::percent(s, ts_json::encode::unreserved, true)
}

pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let rank = (p / 100.0 * (sorted.len() - 1) as f64).round() as usize;
    sorted[rank.min(sorted.len() - 1)]
}
