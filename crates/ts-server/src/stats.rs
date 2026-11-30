//! v31 `AppMetrics` (include/app_metrics.h, src/app_metrics.cpp) behind `/stats.json`: request counts and
//! durations per `METHOD /path`, searches (each search of a multi_search, cache hits included), document
//! writes, imports and deletes, cache hits and misses, over the last complete 10-second window.
//! Deviation: the latency percentiles are exact (nearest rank over the window's samples); v31 keeps a
//! t-digest, which gives the same values until it starts merging samples.

use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

pub const SEARCH: &str = "search";
pub const IMPORT: &str = "import";
pub const DOC_WRITE: &str = "write";
pub const DOC_DELETE: &str = "delete";
pub const CACHE_HIT: &str = "cache_hit";
pub const CACHE_MISS: &str = "cache_miss";
const OVERLOADED: &str = "overloaded";

/// v31 `METRICS_REFRESH_INTERVAL_MS`.
pub const WINDOW: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Window {
    counts: HashMap<String, u64>,
    durations: HashMap<String, Vec<u64>>,
}

#[derive(Default)]
pub struct Stats {
    /// (the window being filled, the last complete one)
    windows: Mutex<(Window, Window)>,
}

impl Stats {
    /// Every request counts here: a label already in the window takes no copy of its text.
    pub fn count(&self, label: &str, n: u64) {
        if let Ok(mut w) = self.windows.lock() {
            match w.0.counts.get_mut(label) {
                Some(c) => *c += n,
                None => {
                    w.0.counts.insert(label.to_string(), n);
                }
            }
        }
    }

    pub fn duration(&self, label: &str, ms: u64) {
        if let Ok(mut w) = self.windows.lock() {
            match w.0.durations.get_mut(label) {
                Some(d) => d.push(ms),
                None => {
                    w.0.durations.insert(label.to_string(), vec![ms]);
                }
            }
        }
    }

    /// v31 `update_app_metrics`: one search and its time.
    pub fn search(&self, ms: u64) {
        self.count(SEARCH, 1);
        self.duration(SEARCH, ms);
    }

    /// v31 `window_reset`, every `WINDOW`.
    pub fn roll(&self) {
        if let Ok(mut w) = self.windows.lock() {
            w.1 = std::mem::take(&mut w.0);
        }
    }

    /// v31 `AppMetrics::get("requests_per_second", "latency_ms", result)` (`/stats.json`).
    pub fn get(&self) -> Map<String, Value> {
        self.get_with("requests_per_second", "latency_ms")
    }

    /// v31 `AppMetrics::get(rps_key, latency_key, result)`.
    pub fn get_with(&self, rps_key: &str, latency_key: &str) -> Map<String, Value> {
        let secs = WINDOW.as_secs() as f64;
        let mut r = Map::new();
        let Ok(w) = self.windows.lock() else { return r };
        let last = &w.1;
        let mut per_endpoint = Map::new();
        let mut total = 0u64;
        for (k, &n) in &last.counts {
            match k.as_str() {
                SEARCH | IMPORT | DOC_WRITE | DOC_DELETE | OVERLOADED => {
                    r.insert(format!("{k}_{rps_key}"), json!(n as f64 / secs));
                }
                CACHE_HIT | CACHE_MISS => {
                    r.insert(format!("{k}_count"), json!(n));
                }
                _ => {
                    per_endpoint.insert(k.clone(), json!(n as f64 / secs));
                    total += n;
                }
            }
        }
        r.insert(rps_key.into(), Value::Object(per_endpoint));
        let (hit, miss) = (last.counts.get(CACHE_HIT), last.counts.get(CACHE_MISS));
        let ratio = match (hit, miss) {
            (Some(&h), Some(&m)) if h > 0 => {
                if m == 0 {
                    1.0
                } else {
                    h as f64 / (h + m) as f64
                }
            }
            _ => 0.0,
        };
        r.insert("cache_hit_ratio".into(), json!(ratio));
        r.insert(format!("total_{rps_key}"), json!(total as f64 / secs));
        let mut per_endpoint = Map::new();
        for (k, samples) in &last.durations {
            let Some(&n) = last.counts.get(k).filter(|n| **n > 0) else { continue };
            let sum: u64 = samples.iter().sum();
            let mean = sum as f64 / n as f64;
            if matches!(k.as_str(), SEARCH | IMPORT | DOC_WRITE | DOC_DELETE) {
                let mut sorted = samples.clone();
                sorted.sort_unstable();
                r.insert(format!("{k}_{latency_key}"), json!(mean));
                r.insert(format!("{k}_min_{latency_key}"), json!(sorted.first().copied().unwrap_or(0)));
                r.insert(format!("{k}_max_{latency_key}"), json!(sorted.last().copied().unwrap_or(0)));
                for p in [70u64, 95, 99] {
                    r.insert(format!("{k}_{p}Percentile_{latency_key}"), json!(percentile(&sorted, p) as f64));
                }
            } else {
                per_endpoint.insert(k.clone(), json!(mean));
            }
        }
        r.insert(latency_key.into(), Value::Object(per_endpoint));
        for k in [SEARCH, IMPORT, DOC_WRITE, DOC_DELETE] {
            r.entry(format!("{k}_{rps_key}")).or_insert(json!(0));
            r.entry(format!("{k}_{latency_key}")).or_insert(json!(0));
        }
        r.entry(format!("{OVERLOADED}_{rps_key}")).or_insert(json!(0));
        r
    }
}

/// v31 `sanitize_access_log_field`: a tab, a newline, any other control character or DEL becomes `_`.
fn sanitize_access_log_field(value: &str) -> String {
    value.chars().map(|c| if (c as u32) < 0x20 || c == '\x7f' { '_' } else { c }).collect()
}

/// v31 `AppMetrics::format_access_log`: `<epoch ms>\t<ip>\t<METHOD /path>\t<key prefix>\n`.
pub fn format_access_log(epoch_millis: u64, remote_ip: &str, path: &str, api_key_prefix: &str) -> String {
    format!(
        "{epoch_millis}\t{}\t{}\t{}\n",
        sanitize_access_log_field(remote_ip),
        sanitize_access_log_field(path),
        sanitize_access_log_field(api_key_prefix)
    )
}

/// v31's access log (`--enable-access-logging`): `<log-dir>/typesense-access.log`, appended to, flushed every
/// metrics window.
pub struct AccessLog(std::sync::Mutex<std::io::BufWriter<std::fs::File>>);

impl AccessLog {
    pub fn open(path: &std::path::Path) -> std::io::Result<Self> {
        let f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self(std::sync::Mutex::new(std::io::BufWriter::new(f))))
    }

    /// v31 `write_access_log`: one request, now.
    pub fn write(&self, remote_ip: &str, path: &str, api_key_prefix: &str) {
        use std::io::Write;
        let epoch_millis =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        if let Ok(mut w) = self.0.lock() {
            let _ = w.write_all(format_access_log(epoch_millis, remote_ip, path, api_key_prefix).as_bytes());
        }
    }

    /// v31 `flush_access_log`.
    pub fn flush(&self) {
        use std::io::Write;
        if let Ok(mut w) = self.0.lock() {
            let _ = w.flush();
        }
    }
}

/// The first sample at or past `p` percent of them (v31's t-digest walk before it merges).
fn percentile(sorted: &[u64], p: u64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let target = p as f64 * sorted.len() as f64 / 100.0;
    sorted.iter().enumerate().find(|(i, _)| (*i + 1) as f64 >= target).map_or(sorted[sorted.len() - 1], |(_, v)| *v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_like_v31() {
        let s = Stats::default();
        for ms in [10, 20, 30, 40] {
            s.count("GET /collections/c/documents/search", 1);
            s.duration("GET /collections/c/documents/search", ms);
            s.search(ms);
        }
        s.count(CACHE_HIT, 1);
        s.count(CACHE_MISS, 3);
        assert_eq!(s.get()["total_requests_per_second"], json!(0.0), "nothing until the window rolls");
        s.roll();
        let r = s.get();
        assert_eq!(r["requests_per_second"]["GET /collections/c/documents/search"], json!(0.4));
        assert_eq!(r["total_requests_per_second"], json!(0.4));
        assert_eq!(r["search_requests_per_second"], json!(0.4));
        assert_eq!(r["search_latency_ms"], json!(25.0));
        assert_eq!((r["search_min_latency_ms"].clone(), r["search_max_latency_ms"].clone()), (json!(10), json!(40)));
        assert_eq!(r["search_70Percentile_latency_ms"], json!(30.0));
        assert_eq!(r["search_99Percentile_latency_ms"], json!(40.0));
        assert_eq!(r["latency_ms"]["GET /collections/c/documents/search"], json!(25.0));
        assert_eq!(r["cache_hit_ratio"], json!(0.25));
        assert_eq!((r["import_requests_per_second"].clone(), r["write_latency_ms"].clone()), (json!(0), json!(0)));
    }
}
