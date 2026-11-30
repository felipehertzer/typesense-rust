//! v31 `test/api_acl_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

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
