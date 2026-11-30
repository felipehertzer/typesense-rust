//! Request plumbing shared by the handlers: v31's router (src/http_server.cpp:303), query parsing
//! (`StringUtils::parse_query_string`, src/string_utils.cpp:86) and response helpers.

use axum::body::Body;
use axum::http::{HeaderValue, Response, StatusCode, header};
use serde_json::Value;
use std::collections::BTreeMap;

pub const JSON: &str = "application/json; charset=utf-8";
pub const TEXT: &str = "text/plain; charset=utf-8";

/// A parsed request, as v31's `http_req`: parameters merged from the query string and the path.
pub struct Req {
    pub params: BTreeMap<String, String>,
    pub body: Vec<u8>,
    /// The request's API key (header, else query parameter).
    pub api_key: String,
    /// Per-search parameters from authentication (scoped keys, the authorized collection).
    pub embedded_params: Vec<serde_json::Map<String, Value>>,
    /// The peer's address (v31 `http_req::get_ip_addr`), for the rate limits.
    pub client_ip: String,
    /// v31 `http_req::metadata` (http_server.cpp:619): what the node that received a write decided for it before
    /// replicating it (a generated key, a model id), so every node stores the same; empty otherwise.
    pub metadata: String,
}

impl Req {
    pub fn param(&self, k: &str) -> Option<&str> {
        self.params.get(k).map(String::as_str)
    }
    /// A write's body, already free of ill-formed UTF-8 (`route_request`).
    pub fn body_str(&self) -> String {
        ts_json::nl::drop_invalid_utf8(&self.body).into_owned()
    }
}

/// v31 `StringUtils::url_decode`: `%XX` (no hex validation), `+` as space; a `%` without two more bytes is dropped.
/// Ill-formed UTF-8 is left out, as v31's `error_handler_t::ignore` dumps do: a write's parameters go through
/// `http_req::to_json` before they are applied. A read's go through [`url_decode_read`].
pub fn url_decode(s: &str) -> String {
    ts_json::nl::drop_invalid_utf8(&url_decode_bytes(s)).into_owned()
}

/// [`url_decode`] for a read: v31 searches the raw bytes, so ill-formed UTF-8 stays in the value, each bad sequence
/// as U+FFFD, which no term matches (dropping it turned `q=%FF` into an empty query, which matches everything).
/// Deviation: a response that echoes the value shows the U+FFFD (v31's dump leaves the bytes out).
pub fn url_decode_read(s: &str) -> String {
    String::from_utf8_lossy(&url_decode_bytes(s)).into_owned()
}

fn url_decode_bytes(s: &str) -> Vec<u8> {
    fn from_hex(c: u8) -> u8 {
        if c.is_ascii_digit() { c - b'0' } else { c.to_ascii_lowercase().wrapping_sub(b'a').wrapping_add(10) }
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                // v31 tests `i[1] && i[2]`; past the end that is the string's NUL, and the `%` is dropped.
                if i + 2 < b.len() && b[i + 1] != 0 && b[i + 2] != 0 {
                    out.push((from_hex(b[i + 1]) << 4) | from_hex(b[i + 2]));
                    i += 2;
                }
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// v31 `StringUtils::parse_query_string`: values url-decoded, keys not; a repeated `filter_by` is joined
/// with `&&`, other repeated keys keep the last value; an unencoded `&&` stays inside a value.
pub fn parse_query_string(query: &str, map: &mut BTreeMap<String, String>) {
    parse_query(query, map, url_decode);
}

/// [`parse_query_string`] for a read: values decoded with [`url_decode_read`].
pub fn parse_query_string_read(query: &str, map: &mut BTreeMap<String, String>) {
    parse_query(query, map, url_decode_read);
}

fn parse_query(query: &str, map: &mut BTreeMap<String, String>, decode: fn(&str) -> String) {
    let q = query.as_bytes();
    let n = q.len();
    if n == 0 {
        return;
    }
    let mut i = usize::from(q[0] == b'?');
    let mut kv: Vec<u8> = Vec::new();
    while i < n {
        let start_of_new_param = q[i] == b'&' && (i != n - 1 && q[i + 1] != b'&') && (i != 0 && q[i - 1] != b'&');
        let end_of_params = i == n - 1;
        if start_of_new_param || end_of_params {
            if end_of_params && q[i] != b'&' {
                kv.push(q[i]);
            }
            let (key, value) = match kv.iter().position(|&c| c == b'=') {
                Some(p) => (&kv[..p], &kv[p + 1..]),
                None => (&kv[..], &kv[kv.len()..]),
            };
            let key = ts_json::nl::drop_invalid_utf8(key).into_owned();
            if !key.is_empty() && key != "&" {
                let value = decode(&ts_json::nl::drop_invalid_utf8(value));
                match map.get_mut(&key) {
                    Some(existing) if key == "filter_by" => {
                        existing.push_str("&&");
                        existing.push_str(&value);
                    }
                    _ => {
                        map.insert(key, value);
                    }
                }
            }
            kv.clear();
        } else {
            kv.push(q[i]);
        }
        i += 1;
    }
}

/// v31 `StringUtils::split(path, parts, "/")`: pieces trimmed of spaces, empty ones dropped.
pub fn path_parts(path: &str) -> Vec<String> {
    path.split('/').map(|p| p.trim_matches(' ')).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

pub fn respond(status: u16, content_type: &str, body: impl Into<Body>) -> Response<Body> {
    let mut r = Response::new(body.into());
    *r.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_str(content_type).unwrap_or(HeaderValue::from_static(JSON)));
    r
}

pub fn json(status: u16, v: &Value) -> Response<Body> {
    respond(status, JSON, ts_json::to_string(v))
}

/// `json` for a response the caller is done with: a big one (a facet of millions of values) is freed on another
/// thread instead of before the response goes (freeing its tree was a sixth of such a request).
pub fn json_owned(status: u16, v: Value) -> Response<Body> {
    let body = ts_json::to_string(&v);
    if body.len() >= 1 << 20 {
        rayon::spawn(move || drop(v));
    }
    respond(status, JSON, body)
}

/// v31 `http_res::set(code, message)`: `{"message":"..."}` through nlohmann.
pub fn message(status: u16, msg: &str) -> Response<Body> {
    json(status, &serde_json::json!({ "message": msg }))
}

pub fn api_error(e: &ts_schema::ApiError) -> Response<Body> {
    message(e.code, &e.message)
}

/// v31's CORS (src/http_server.cpp:416): every response gets `access-control-allow-origin`, `*` unless
/// `--cors-domains` lists the origins allowed (then the request's `Origin` when listed, nothing when not,
/// `*` when it sends none); an `OPTIONS` request with `access-control-request-headers` is a preflight.
pub struct Cors {
    domains: std::collections::BTreeSet<String>,
}

impl Cors {
    /// `domains` as v31 `set_cors_domains` reads it: comma-separated.
    pub fn new(domains: &str) -> Self {
        Self { domains: domains.split(',').map(str::trim).filter(|d| !d.is_empty()).map(str::to_string).collect() }
    }

    /// v31 `get_cors_domains()`.
    pub fn domains(&self) -> &std::collections::BTreeSet<String> {
        &self.domains
    }

    pub fn allow_origin(&self, origin: Option<&str>) -> Option<String> {
        match origin {
            Some(o) if !self.domains.is_empty() => self.domains.contains(o).then(|| o.to_string()),
            _ => Some("*".to_string()),
        }
    }

    /// The answer to a preflight that asked for `request_headers`.
    pub fn preflight(request_headers: &HeaderValue) -> Response<Body> {
        let mut r = Response::new(Body::empty());
        let h = r.headers_mut();
        h.insert("access-control-allow-methods", HeaderValue::from_static("POST, GET, DELETE, PUT, PATCH, OPTIONS"));
        h.insert("access-control-allow-headers", request_headers.clone());
        h.insert("access-control-max-age", HeaderValue::from_static("3600"));
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cors_origins_like_v31() {
        let any = Cors::new("");
        assert_eq!(any.allow_origin(Some("https://a.example")), Some("*".into()));
        assert_eq!(any.allow_origin(None), Some("*".into()));
        let some = Cors::new("https://a.example, https://b.example");
        assert_eq!(some.allow_origin(Some("https://b.example")), Some("https://b.example".into()));
        assert_eq!(some.allow_origin(Some("https://c.example")), None);
        assert_eq!(some.allow_origin(None), Some("*".into()), "v31 keeps `*` when no Origin is sent");
    }

    #[test]
    fn query_like_v31() {
        let mut m = BTreeMap::new();
        parse_query_string("q=a+b&filter_by=x:1&filter_by=y:%3E2&per_page=5&per_page=7&f=a&&b", &mut m);
        assert_eq!(m["q"], "a b");
        assert_eq!(m["filter_by"], "x:1&&y:>2");
        assert_eq!(m["per_page"], "7");
        assert_eq!(m["f"], "a&&b");
        assert_eq!(path_parts("/collections/x/documents/"), ["collections", "x", "documents"]);
    }

    #[test]
    fn ill_formed_utf8_kept_by_a_read_dropped_by_a_write() {
        assert_eq!(url_decode("%FFab%C3"), "ab");
        assert_eq!(url_decode_read("%FFab%C3"), "\u{FFFD}ab\u{FFFD}");
        assert_eq!(url_decode_read("caf%C3%A9"), "café");
        let (mut r, mut w) = (BTreeMap::new(), BTreeMap::new());
        parse_query_string_read("q=%FF&x=1", &mut r);
        parse_query_string("q=%FF&x=1", &mut w);
        assert_eq!((r["q"].as_str(), w["q"].as_str()), ("\u{FFFD}", ""));
    }
}

/// v31 `handle_gzip` (raft_server.cpp:275) fed a body chunk by chunk: each chunk inflated as it comes; the
/// last one must end the gzip stream ("Incomplete gzip stream." otherwise). A failure ends the stream.
/// Deviation: a corrupt stream's message is the decoder's (v31 passes zlib's `msg`).
#[derive(Default)]
pub struct GzipStream {
    dec: Option<flate2::write::GzDecoder<Vec<u8>>>,
}

impl GzipStream {
    /// v31 `zstream_initialized`: a stream is under way.
    pub fn initialized(&self) -> bool {
        self.dec.is_some()
    }

    pub fn push(&mut self, chunk: &[u8], last: bool) -> Result<Vec<u8>, (u16, String)> {
        use std::io::Write;
        let dec = self.dec.get_or_insert_with(|| flate2::write::GzDecoder::new(Vec::new()));
        if let Err(e) = dec.write_all(chunk).and_then(|()| dec.flush()) {
            self.dec = None;
            return Err((400, e.to_string()));
        }
        let mut out = std::mem::take(dec.get_mut());
        if last {
            let dec = self.dec.take().expect("stream");
            match dec.finish() {
                Ok(rest) => out.extend(rest),
                Err(_) => return Err((400, "Incomplete gzip stream.".into())),
            }
        }
        Ok(out)
    }
}

/// A whole gzip body inflated (see [`GzipStream`]).
pub fn gunzip(body: &[u8]) -> Result<Vec<u8>, String> {
    GzipStream::default().push(body, true).map_err(|(_, m)| m)
}

#[cfg(test)]
mod gzip_tests {
    #[test]
    fn gzip_bodies_inflate_and_truncated_ones_fail() {
        use std::io::Write;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let text = "{\"id\":\"0\"}\n".repeat(10_000);
        enc.write_all(text.as_bytes()).unwrap();
        let gz = enc.finish().unwrap();
        assert_eq!(super::gunzip(&gz).unwrap(), text.as_bytes());
        assert_eq!(super::gunzip(&gz[..gz.len() - 10]).unwrap_err(), "Incomplete gzip stream.");
        assert_eq!(super::gunzip(&gz[..gz.len() - 8]).unwrap_err(), "Incomplete gzip stream.");
        let mut s = super::GzipStream::default();
        let mut out = s.push(&gz[..gz.len() / 2], false).unwrap();
        assert!(s.initialized());
        out.extend(s.push(&gz[gz.len() / 2..], true).unwrap());
        assert_eq!(out, text.as_bytes());
        assert!(!s.initialized());
    }
}

#[cfg(test)]
mod uri_tests {
    /// Request targets as curl sends them from Typesense's docs (`filter_by=num_employees:>100`), which h2o takes as
    /// they come: the vendored `http` (Cargo.toml `[patch.crates-io]`) accepts `"`, `<`, `>` unencoded.
    #[test]
    fn unencoded_comparison_and_quote_bytes_are_accepted() {
        for target in [
            "/collections/companies/documents/search?q=stark&query_by=company_name&filter_by=num_employees:>100",
            "/collections/c/documents/export?filter_by=n:<5000&include_fields=id,title",
            "/collections/c/documents/search?q=\"exact phrase\"&query_by=t",
            "/collections/c/documents/a<b>`c",
        ] {
            let target = target.replace(' ', "%20");
            assert!(axum::http::Uri::try_from(target.as_str()).is_ok(), "{target}");
        }
    }
}
