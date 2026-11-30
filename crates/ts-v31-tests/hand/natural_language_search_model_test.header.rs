//! v31 `test/natural_language_search_model_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use std::collections::BTreeMap;
use ts_engine::nl_search::{CapturedRequest, NlModel, model};
use ts_v31_tests::*;

/// v31's `NaturalLanguageSearchModel` statics, on a model of the test's own (v31's mocks are process-wide).
struct Nlsm(NlModel);

/// The fixture's `SetUp`: no mock answers, requests captured.
fn setup() -> Nlsm {
    let m = NlModel::new();
    m.clear_mock_responses();
    m.enable_request_capture();
    Nlsm(m)
}

/// `{}` / `{{"k", "v"}}` response headers.
trait MockHeaders {
    fn headers(self) -> BTreeMap<String, String>;
}
impl MockHeaders for EmptyList {
    fn headers(self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}
impl MockHeaders for () {
    fn headers(self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}
impl MockHeaders for Value {
    fn headers(self) -> BTreeMap<String, String> {
        self.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default()
    }
}

impl Nlsm {
    fn add_mock_response(&self, body: impl AsRef<str>, status: i64, headers: impl MockHeaders) {
        self.0.add_mock_response(body.as_ref(), status, headers.headers());
    }
    fn clear_mock_responses(&self) {
        self.0.clear_mock_responses();
    }
    fn generate_search_params(&self, query: impl AsRef<str>, prompt: impl AsRef<str>, cfg: Value) -> Op<Value> {
        self.0.generate_search_params(query.as_ref(), prompt.as_ref(), &cfg).into()
    }
    fn validate_model(&self, cfg: Value) -> Op<bool> {
        self.0.validate_model(&cfg, false).map(|()| true).into()
    }
    fn is_reasoning_model_name(&self, name: &str) -> bool {
        model::is_reasoning_model_name(name)
    }
    fn is_openai_api_host(&self, url: &str) -> bool {
        model::is_openai_api_host(url)
    }
    fn generate_gcp_access_token(&self, refresh_token: &str, client_id: &str, client_secret: &str) -> Op<String> {
        self.0.generate_gcp_access_token(refresh_token, client_id, client_secret).into()
    }
    fn get_num_captured_requests(&self) -> usize {
        self.0.captured_requests().len()
    }
    fn get_captured_request(&self, i: usize) -> CapturedRequest {
        self.0.captured_requests().get(i).cloned().unwrap_or_default()
    }
    fn get_last_request_url(&self) -> String {
        self.0.captured_requests().last().map(|r| r.url.clone()).unwrap_or_default()
    }
    fn get_last_request_body(&self) -> String {
        self.0.captured_requests().last().map(|r| r.body.clone()).unwrap_or_default()
    }
    fn get_last_request_headers(&self) -> BTreeMap<String, String> {
        self.0.captured_requests().last().map(|r| r.headers.clone()).unwrap_or_default()
    }
}

