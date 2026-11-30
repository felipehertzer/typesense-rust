//! v31 `test/api_acl_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

use ts_v31_tests::*;

/// `APIAcl::instance()` as the fixture leaves it (`reset_acl`): no rate limit, no disallowed CIDRs, no hits.
/// Each test has its own.
struct Acl(ts_auth::acl::ApiAcl);

impl Acl {
    fn set_rate_limit_10s(&self, n: usize) {
        self.0.set_rate_limit_10s(n);
    }
    fn set_disallowed_dest_cidrs(&self, s: &str) {
        self.0.set_disallowed_dest_cidrs(s);
    }
    fn is_allowed(&self, src: &str, url: &str, allowed: impl AllowedIps) -> bool {
        self.0.is_allowed(src, url, &allowed.ips(), false)
    }
    fn is_allowed_req(&self, src: &str, url: &str, allowed: impl AllowedIps, require: bool) -> bool {
        self.0.is_allowed(src, url, &allowed.ips(), require)
    }
}

/// `allowed_src_ips` as the tests pass it (a vector variable or a brace list).
trait AllowedIps {
    fn ips(&self) -> Vec<String>;
}
impl AllowedIps for Vec<String> {
    fn ips(&self) -> Vec<String> {
        self.clone()
    }
}
impl AllowedIps for &Vec<String> {
    fn ips(&self) -> Vec<String> {
        (*self).clone()
    }
}
impl<const N: usize> AllowedIps for [&str; N] {
    fn ips(&self) -> Vec<String> {
        self.iter().map(|s| s.to_string()).collect()
    }
}

fn acl() -> Acl {
    Acl(ts_auth::acl::ApiAcl::new())
}
#[test]
fn AllowsWhenAllowedSourceIpsEmpty() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = vec![];
    assert!(acl.is_allowed("192.168.1.10", "https://example.com", &allowed_src_ips));
}

#[test]
fn DeniesWhenAllowedSourceIpsEmptyAndMatchRequired() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = vec![];
    assert!(!acl.is_allowed_req("192.168.1.10", "https://example.com", &allowed_src_ips, true));
    assert!(acl.is_allowed_req("192.168.1.10", "https://example.com", ["192.168.1.10"], true));
}

#[test]
fn DisallowsWhenDisallowedCidrsEmptyWhenSrcNotAllowed() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("");

    let mut allowed_src_ips: Vec<String> = strs(&["1.1.1.1"]);
    assert!(!acl.is_allowed("2.2.2.2", "http://127.0.0.1:80/path", &allowed_src_ips));
}

#[test]
fn DeniesWhenSrcIpNotParseable() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("not_an_ip", "http://8.8.8.8:80", &allowed_src_ips));
}

#[test]
fn DeniesWhenAllowedSrcIpsHasInvalidIp() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4", "999.999.999.999"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://8.8.8.8:80", &allowed_src_ips));
}

#[test]
fn DeniesWhenSrcIpNotInAllowedList() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.5", "http://8.8.8.8:80", &allowed_src_ips));
}

#[test]
fn AllowsWhenSrcAllowedAndDestNotDisallowed() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(acl.is_allowed("1.2.3.4", "http://8.8.8.8:8080/foo?bar#baz", &allowed_src_ips));
}

#[test]
fn AllowsUrlWithoutScheme() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(acl.is_allowed("1.2.3.4", "8.8.8.8:8080/some/path", &allowed_src_ips));
}

#[test]
fn DeniesWhenDestinationHostMissing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://:80/path", &allowed_src_ips));
    assert!(!acl.is_allowed("1.2.3.4", "", &allowed_src_ips));
}

#[test]
fn DeniesUnbracketedIpv6Hosts() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://::1:8080/", &allowed_src_ips));
    assert!(!acl.is_allowed("1.2.3.4", "::1", &allowed_src_ips));
}

#[test]
fn DeniesBracketedIpv6HostsBecauseOnlyIpv4IsSupported() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://[::1]:8080/", &allowed_src_ips));
}

#[test]
fn BlocksWhenResolvedDestinationIpFallsInDisallowedCidr() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://127.0.0.1:80", &allowed_src_ips));
    assert!(acl.is_allowed("1.2.3.4", "http://8.8.8.8:80", &allowed_src_ips));
}

#[test]
fn BlocksPrivate10OutgoingRange() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("10.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://10.1.1.1:80", &allowed_src_ips));
    assert!(acl.is_allowed("1.2.3.4", "http://11.0.0.1:80", &allowed_src_ips));
}

#[test]
fn BlocksExactIpWithCidr32() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("8.8.8.8/32");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://8.8.8.8:80", &allowed_src_ips));
    assert!(acl.is_allowed("1.2.3.4", "http://8.8.8.9:80", &allowed_src_ips));
}

#[test]
fn BlocksAllDestinationsWithCidr0() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("0.0.0.0/0");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://8.8.8.8:80", &allowed_src_ips));
    assert!(!acl.is_allowed("1.2.3.4", "http://127.0.0.1:80", &allowed_src_ips));
}

#[test]
fn TrimsAndParsesMultipleDisallowedCidrs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs(" 10.0.0.0/8 , 192.168.0.0/16 ");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://192.168.1.2:80", &allowed_src_ips));
    assert!(acl.is_allowed("1.2.3.4", "http://8.8.8.8:80", &allowed_src_ips));
}

#[test]
fn IgnoresInvalidCidrEntries() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("not_a_cidr,127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://127.0.0.1:80", &allowed_src_ips));
}

#[test]
fn ResolvesHostnamesAndAppliesDisallowedCidrs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_rate_limit_10s(0);
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");

    let mut allowed_src_ips: Vec<String> = strs(&["1.2.3.4"]);
    assert!(!acl.is_allowed("1.2.3.4", "http://localhost:80", &allowed_src_ips));
}

#[test]
fn EnforcesRateLimitAcrossCalls() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_disallowed_dest_cidrs("127.0.0.0/8"); // non-empty; real ACL checks are bypassed via empty allowed_src_ips
    acl.set_rate_limit_10s(2);

    let mut allowed_src_ips: Vec<String> = vec![];
    assert!(acl.is_allowed("8.8.1.1", "http://192.169.1.200", &allowed_src_ips));
    assert!(acl.is_allowed("8.8.1.1", "http://192.169.1.200", &allowed_src_ips));
    assert!(!acl.is_allowed("8.8.1.1", "http://192.169.1.200", &allowed_src_ips));
}

#[test]
fn DisablingRateLimitAllowsRequestsAgain() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut acl = acl();
    acl.set_disallowed_dest_cidrs("127.0.0.0/8");
    acl.set_rate_limit_10s(1);

    let mut allowed_src_ips: Vec<String> = vec![];
    assert!(acl.is_allowed("8.8.1.1", "http://192.169.1.200", &allowed_src_ips));
    assert!(!acl.is_allowed("8.8.1.1", "http://192.169.1.200", &allowed_src_ips));

    acl.set_rate_limit_10s(0);
    assert!(acl.is_allowed("8.8.1.1", "http://192.169.1.200", &allowed_src_ips));
}
