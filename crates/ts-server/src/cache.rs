//! v31's search response cache (src/core_api.cpp:36, `use_response_cache` :75, `hash_request` :603, `get_search`
//! :640, `post_multi_search` :935): with `use_cache=1|true` (and not `conversation=true`), a search or
//! multi_search answers from a response cached for the same request (route, body, every parameter but
//! `use_cache`, the scoped key's embedded parameters) while it is younger than its `cache_ttl` seconds (60 by
//! default). Only 200 responses are kept, at most `--cache-num-entries` (1000) of them, the least recently
//! used dropped first. Writes do not clear it, as in v31: a client that sets `cache_ttl` accepts answers
//! that old. `POST /operations/cache/clear` empties it.

use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Entry {
    created: Instant,
    ttl: Duration,
    content_type: String,
    body: bytes::Bytes,
    used: u64,
}

pub struct ResponseCache {
    /// v31 `--cache-num-entries`; `POST /config` changes it.
    cap: std::sync::atomic::AtomicUsize,
    inner: Mutex<(HashMap<u64, Entry>, u64)>,
}

/// v31 `use_response_cache`.
pub fn wanted(params: &BTreeMap<String, String>) -> bool {
    matches!(params.get("use_cache").map(String::as_str), Some("1" | "true"))
        && params.get("conversation").map(String::as_str) != Some("true")
}

/// v31 `hash_request`: the route, the body, the parameters but `use_cache` and the embedded parameters but
/// `expires_at`.
pub fn key(
    method: &str,
    route: &[&str],
    body: &[u8],
    params: &BTreeMap<String, String>,
    embedded: &[Map<String, Value>],
) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    method.hash(&mut h);
    route.hash(&mut h);
    body.hash(&mut h);
    for (k, v) in params.iter().filter(|(k, _)| k.as_str() != "use_cache") {
        k.hash(&mut h);
        v.hash(&mut h);
    }
    for item in embedded {
        ';'.hash(&mut h);
        for (k, v) in item.iter().filter(|(k, _)| k.as_str() != "expires_at") {
            k.hash(&mut h);
            ts_json::to_string(v).hash(&mut h);
        }
    }
    h.finish()
}

/// The `cache_ttl` parameter (v31: an int32, else 60 seconds).
pub fn ttl(params: &BTreeMap<String, String>) -> Duration {
    let secs = params.get("cache_ttl").and_then(|v| v.parse::<i32>().ok()).map_or(60, |v| u64::from(v as u32));
    Duration::from_secs(secs)
}

impl ResponseCache {
    pub fn new(cap: usize) -> Self {
        Self { cap: std::sync::atomic::AtomicUsize::new(cap), inner: Mutex::new((HashMap::new(), 0)) }
    }

    /// v31 `res_cache.capacity(n)`: the least recently used go down to the new size.
    pub fn set_capacity(&self, cap: usize) {
        self.cap.store(cap, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut g) = self.inner.lock() {
            Self::evict(&mut g.0, cap);
        }
    }

    fn evict(map: &mut HashMap<u64, Entry>, keep: usize) {
        while map.len() > keep {
            let Some(oldest) = map.iter().min_by_key(|(_, e)| e.used).map(|(k, _)| *k) else { break };
            map.remove(&oldest);
        }
    }

    /// The cached content type and body, if still fresh.
    pub fn get(&self, key: u64) -> Option<(String, bytes::Bytes)> {
        let mut g = self.inner.lock().ok()?;
        let (map, tick) = &mut *g;
        *tick += 1;
        let now = *tick;
        match map.get_mut(&key) {
            Some(e) if e.created.elapsed() < e.ttl => {
                e.used = now;
                Some((e.content_type.clone(), e.body.clone()))
            }
            Some(_) => {
                map.remove(&key);
                None
            }
            None => None,
        }
    }

    pub fn put(&self, key: u64, ttl: Duration, content_type: &str, body: bytes::Bytes) {
        let cap = self.cap.load(std::sync::atomic::Ordering::Relaxed);
        if cap == 0 {
            return;
        }
        let Ok(mut g) = self.inner.lock() else { return };
        let (map, tick) = &mut *g;
        *tick += 1;
        if !map.contains_key(&key) {
            Self::evict(map, cap - 1);
        }
        map.insert(
            key,
            Entry { created: Instant::now(), ttl, content_type: content_type.to_string(), body, used: *tick },
        );
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.0.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn keys_ttl_and_eviction_like_v31() {
        let route = ["multi_search"];
        let a = key("POST", &route, b"{}", &p(&[("use_cache", "true"), ("cache_ttl", "300")]), &[]);
        assert_eq!(
            a,
            key("POST", &route, b"{}", &p(&[("use_cache", "1"), ("cache_ttl", "300")]), &[]),
            "use_cache is not part of the key"
        );
        assert_ne!(a, key("POST", &route, b"{}", &p(&[("use_cache", "true"), ("cache_ttl", "60")]), &[]));
        assert_ne!(a, key("POST", &route, b"{ }", &p(&[("use_cache", "true"), ("cache_ttl", "300")]), &[]));
        assert!(wanted(&p(&[("use_cache", "true")])) && !wanted(&p(&[("use_cache", "yes")])));
        assert!(!wanted(&p(&[("use_cache", "1"), ("conversation", "true")])));
        assert_eq!(ttl(&p(&[("cache_ttl", "300")])), Duration::from_secs(300));
        assert_eq!(ttl(&p(&[("cache_ttl", "x")])), Duration::from_secs(60));

        let c = ResponseCache::new(2);
        c.put(1, Duration::from_secs(60), "application/json", bytes::Bytes::from_static(b"one"));
        c.put(2, Duration::from_secs(60), "application/json", bytes::Bytes::from_static(b"two"));
        assert!(c.get(1).is_some());
        c.put(3, Duration::from_secs(60), "application/json", bytes::Bytes::from_static(b"three"));
        assert!(c.get(2).is_none(), "the least recently used goes");
        assert_eq!(c.get(1).map(|x| x.1), Some(bytes::Bytes::from_static(b"one")));
        c.put(4, Duration::from_secs(0), "application/json", bytes::Bytes::from_static(b"stale"));
        assert!(c.get(4).is_none(), "expired");
        c.put(5, Duration::from_secs(60), "application/json", bytes::Bytes::from_static(b"five"));
        c.set_capacity(1);
        assert!(c.get(1).is_none() && c.get(5).is_some(), "shrunk to the most recent");
        c.clear();
        assert!(c.get(1).is_none());
    }
}
