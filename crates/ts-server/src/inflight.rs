//! v31's in-flight search log (`HouseKeeper::add_req` / `remove_req` / `log_running_queries` /
//! `log_bad_queries`, src/housekeeper.cpp:109–207): every search and multi_search is registered while it runs
//! with its query log (taken when it starts, before the search changes its parameters); the housekeeping
//! thread logs a search that has run past `long_req_log_s` or grown the process by more than a GiB, once;
//! a panic logs every search running.
//!
//! Deviation: two searches that start in the same microsecond are both kept (v31 keys them by start time, so
//! the second is not registered and the first one's end removes it).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicU64, Ordering};

/// v31 `HouseKeeper::MAX_QUERY_LOG_BODY_SIZE`.
pub const MAX_QUERY_LOG_BODY_SIZE: usize = 16 * 1024;
const ONE_GB: i64 = 1_073_741_824;

struct Entry {
    query_log: String,
    active_memory: i64,
    already_logged: bool,
}

pub struct InFlight {
    queries: Mutex<BTreeMap<(u64, u64), Entry>>,
    next: AtomicU64,
    /// v31 `long_req_log_s` (60) and `memory_req_min_age_s` (6).
    pub long_req_log_s: AtomicU32,
    pub memory_req_min_age_s: AtomicU32,
    /// v31 `active_memory_used`, refreshed by the housekeeping thread.
    pub active_memory: AtomicI64,
}

impl Default for InFlight {
    fn default() -> Self {
        Self {
            queries: Mutex::new(BTreeMap::new()),
            next: AtomicU64::new(0),
            long_req_log_s: AtomicU32::new(60),
            memory_req_min_age_s: AtomicU32::new(6),
            active_memory: AtomicI64::new(0),
        }
    }
}

/// v31 `HouseKeeper::get_query_log`: `id=<start>, qs=?k=v&…, body=<first 16 KiB, newlines dropped>` (the API key
/// and user id left out).
pub fn query_log(start_ts: u64, params: &BTreeMap<String, String>, body: &str) -> String {
    let mut cut = body.len().min(MAX_QUERY_LOG_BODY_SIZE);
    while !body.is_char_boundary(cut) {
        cut -= 1;
    }
    let mut payload: String = body[..cut].chars().filter(|c| *c != '\n').collect();
    if body.len() > MAX_QUERY_LOG_BODY_SIZE {
        payload.push_str("...[truncated]");
    }
    let mut qs = String::from("?");
    for (k, v) in params {
        if k != "x-typesense-api-key" && k != "x-typesense-user-id" {
            let _ = write!(qs, "{k}={v}&");
        }
    }
    format!("id={start_ts}, qs={qs}, body={payload}")
}

/// A registered search; it leaves the log when dropped (v31 `in_flight_req_guard_t`).
pub struct Guard<'a> {
    inflight: &'a InFlight,
    key: (u64, u64),
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        if let Ok(mut q) = self.inflight.queries.lock() {
            q.remove(&self.key);
        }
    }
}

impl InFlight {
    /// v31 `add_req`: the search as it starts.
    pub fn add(&self, start_ts: u64, params: &BTreeMap<String, String>, body: &str) -> Guard<'_> {
        let key = (start_ts, self.next.fetch_add(1, Ordering::Relaxed));
        let entry = Entry {
            query_log: query_log(start_ts, params, body),
            active_memory: self.active_memory.load(Ordering::Relaxed),
            already_logged: false,
        };
        if let Ok(mut q) = self.queries.lock() {
            q.insert(key, entry);
        }
        Guard { inflight: self, key }
    }

    /// v31 `get_num_inflight_queries`.
    pub fn len(&self) -> usize {
        self.queries.lock().map_or(0, |q| q.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// v31 `log_running_queries`: every search running, oldest first.
    pub fn running_queries_log(&self) -> Vec<String> {
        let Ok(q) = self.queries.try_lock() else {
            return vec![
                "Unable to acquire the in-flight queries lock, skipping dump of in-flight search queries.".into(),
            ];
        };
        if q.is_empty() {
            return vec!["No in-flight search queries were found.".into()];
        }
        std::iter::once("Dump of in-flight search queries:".to_string())
            .chain(q.values().map(|e| e.query_log.clone()))
            .collect()
    }

    pub fn log_running_queries(&self) {
        for line in self.running_queries_log() {
            eprintln!("{line}");
        }
    }

    /// v31 `log_bad_queries`: a search older than `memory_req_min_age_s` that has run past `long_req_log_s` or
    /// grown the process by more than a GiB since it started, logged once.
    pub fn bad_queries_log(&self, now_us: u64) -> Vec<String> {
        let (min_age, long_req) = (
            u64::from(self.memory_req_min_age_s.load(Ordering::Relaxed)),
            u64::from(self.long_req_log_s.load(Ordering::Relaxed)),
        );
        let curr_memory = self.active_memory.load(Ordering::Relaxed);
        let mut out = Vec::new();
        let Ok(mut q) = self.queries.lock() else { return out };
        for ((start_ts, _), e) in q.iter_mut() {
            let elapsed_s = now_us.saturating_sub(*start_ts) / 1_000_000;
            if elapsed_s < min_age {
                // ordered by start time: the rest are younger
                break;
            }
            if e.already_logged {
                continue;
            }
            let memory_diff = curr_memory - e.active_memory;
            if memory_diff > ONE_GB || elapsed_s > long_req {
                out.push(format!(
                    "Detected bad query, start_ts: {start_ts}, memory_diff: {memory_diff}, {}",
                    e.query_log
                ));
                e.already_logged = true;
            }
        }
        out
    }

    pub fn log_bad_queries(&self, now_us: u64) {
        for line in self.bad_queries_log(now_us) {
            eprintln!("{line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_is_taken_at_start_and_bad_queries_once() {
        let f = InFlight::default();
        let mut params = BTreeMap::from([
            ("q".to_string(), "original".to_string()),
            ("x-typesense-api-key".to_string(), "k".to_string()),
        ]);
        let g = f.add(1001, &params, "{\n\"a\":1}");
        params.insert("q".into(), "mutated".into());
        let log = f.running_queries_log().join("\n");
        assert!(log.contains("id=1001, qs=?q=original&, body={\"a\":1}"), "{log}");
        assert!(!log.contains("mutated") && !log.contains("api-key"));
        assert_eq!(f.bad_queries_log(1001 + 61_000_000).len(), 1);
        assert!(f.bad_queries_log(1001 + 62_000_000).is_empty(), "logged once");
        drop(g);
        assert_eq!(f.len(), 0);
        let body = "x".repeat(MAX_QUERY_LOG_BODY_SIZE + 5);
        assert!(query_log(1, &BTreeMap::new(), &body).ends_with("...[truncated]"));
    }
}
