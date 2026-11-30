//! v31 `APIAcl` (include/api_acl.h): who may use `/proxy` and where it may go. A 10 s throttle over every
//! call, the source IP in the allowlist (when there is one, or when a match is required), and every IPv4
//! address the destination host resolves to outside the disallowed CIDRs.

use std::collections::VecDeque;
use std::ffi::CString;
use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// v31 `APIAcl`.
#[derive(Default)]
pub struct ApiAcl {
    disallowed: Mutex<Vec<(u32, u32)>>,
    rate_limit_10s: AtomicUsize,
    hits: Mutex<VecDeque<Instant>>,
}

/// v31 `parse_cidr_v4`: `a.b.c.d/prefix` as (network, mask).
fn parse_cidr_v4(cidr: &str) -> Option<(u32, u32)> {
    let (ip, prefix) = cidr.split_once('/')?;
    let prefix: u32 = prefix.parse().ok().filter(|p| *p <= 32)?;
    let ip = u32::from(ip.parse::<Ipv4Addr>().ok()?);
    let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
    Some((ip & mask, mask))
}

/// v31 `extract_host_`: `[scheme://]host[:port][/...]`, a bracketed IPv6 host without its brackets.
pub fn extract_host(url: &str) -> String {
    let start = url.find("://").map_or(0, |i| i + 3);
    let rest = &url[start..];
    let hostport = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if hostport.is_empty() {
        return String::new();
    }
    if let Some(inner) = hostport.strip_prefix('[') {
        return inner.find(']').map_or_else(String::new, |rb| inner[..rb].to_string());
    }
    match hostport.rfind(':') {
        Some(colon) if hostport.find(':') != Some(colon) => String::new(),
        Some(colon) => hostport[..colon].to_string(),
        None => hostport.to_string(),
    }
}

/// v31 `host_to_ipv4s_`: an IPv4 literal, or the host's IPv4 addresses (none when it does not resolve).
fn host_to_ipv4s(host: &str) -> Vec<u32> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return vec![u32::from(ip)];
    }
    // `getaddrinfo` for IPv4 only, as v31 asks (`AF_INET`): a resolver asked for any family also waits for the
    // host's IPv6 answer (`ToSocketAddrs`), a second DNS round trip on every `/proxy` call.
    let Ok(name) = CString::new(host) else { return Vec::new() };
    // SAFETY: `hints` is a zeroed `addrinfo` with only its family and socket type set, as getaddrinfo(3) asks;
    // `name` outlives the call; `res` is read only when the call succeeds and then freed once with
    // `freeaddrinfo`; each `ai_addr` of an `AF_INET` entry points to a `sockaddr_in`.
    let mut out: Vec<u32> = unsafe {
        let mut hints: libc::addrinfo = std::mem::zeroed();
        hints.ai_family = libc::AF_INET;
        hints.ai_socktype = libc::SOCK_STREAM;
        let mut res: *mut libc::addrinfo = std::ptr::null_mut();
        if libc::getaddrinfo(name.as_ptr(), std::ptr::null(), &raw const hints, &raw mut res) != 0 || res.is_null() {
            return Vec::new();
        }
        let mut ips = Vec::new();
        let mut p = res;
        while !p.is_null() {
            let a = &*p;
            if a.ai_family == libc::AF_INET
                && !a.ai_addr.is_null()
                && a.ai_addrlen as usize >= std::mem::size_of::<libc::sockaddr_in>()
            {
                let sin = &*a.ai_addr.cast::<libc::sockaddr_in>();
                ips.push(u32::from_be(sin.sin_addr.s_addr));
            }
            p = a.ai_next;
        }
        libc::freeaddrinfo(res);
        ips
    };
    out.sort_unstable();
    out.dedup();
    out
}

impl ApiAcl {
    pub fn new() -> Self {
        Self::default()
    }

    /// v31 `set_disallowed_dest_cidrs`: comma-separated, trimmed; entries that do not parse are skipped.
    pub fn set_disallowed_dest_cidrs(&self, list: &str) {
        let parsed = list.split(',').map(str::trim).filter(|c| !c.is_empty()).filter_map(parse_cidr_v4).collect();
        *self.disallowed.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = parsed;
    }

    /// v31 `set_rate_limit_10s` (0: no limit).
    pub fn set_rate_limit_10s(&self, limit: usize) {
        self.rate_limit_10s.store(limit, Ordering::Relaxed);
    }

    /// v31 `throttle_ok_`: at most `rate_limit_10s` calls in any 10 s.
    fn throttle_ok(&self) -> bool {
        let limit = self.rate_limit_10s.load(Ordering::Relaxed);
        if limit == 0 {
            return true;
        }
        let now = Instant::now();
        let mut hits = self.hits.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        while hits.front().is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(10)) {
            hits.pop_front();
        }
        if hits.len() >= limit {
            return false;
        }
        hits.push_back(now);
        true
    }

    /// Whether `url`'s host resolves, and only outside the disallowed CIDRs (no throttle, no source check):
    /// the destination rule alone, for a redirect.
    pub fn destination_allowed(&self, url: &str) -> bool {
        let host = extract_host(url);
        if host.is_empty() {
            return false;
        }
        let ips = host_to_ipv4s(&host);
        let disallowed = self.disallowed.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        !ips.is_empty() && ips.iter().all(|ip| !disallowed.iter().any(|(net, mask)| ip & mask == *net))
    }

    /// v31 `APIAcl::is_allowed`: an empty `allowed_src_ips` allows every source unless `require_src_ip_match`.
    pub fn is_allowed(
        &self,
        src_ip: &str,
        dest_url: &str,
        allowed_src_ips: &[String],
        require_src_ip_match: bool,
    ) -> bool {
        if !self.throttle_ok() {
            return false;
        }
        if require_src_ip_match && allowed_src_ips.is_empty() {
            return false;
        }
        let Ok(src) = src_ip.parse::<Ipv4Addr>() else { return false };
        let mut allowed = Vec::with_capacity(allowed_src_ips.len());
        for ip in allowed_src_ips {
            match ip.parse::<Ipv4Addr>() {
                Ok(v) => allowed.push(v),
                Err(_) => return false,
            }
        }
        if !allowed.is_empty() && !allowed.contains(&src) {
            return false;
        }
        self.destination_allowed(dest_url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts() {
        assert_eq!(extract_host("http://example.com:8080/x?y"), "example.com");
        assert_eq!(extract_host("https://[::1]:8080/"), "::1");
        assert_eq!(extract_host("10.0.0.1/path"), "10.0.0.1");
        assert_eq!(extract_host("http://a:b:c/"), "");
        assert_eq!(extract_host("http:///x"), "");
    }
}
