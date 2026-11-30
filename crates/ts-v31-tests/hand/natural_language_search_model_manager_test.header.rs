//! v31 `test/natural_language_search_model_manager_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use std::borrow::Borrow;
use std::collections::BTreeMap;
use ts_engine::nl_search::{self as nl, NlSearch, SchemaPromptParams};
use ts_v31_tests::*;

type schema_prompt_params_t = SchemaPromptParams;

/// `NaturalLanguageSearchModelManager::…` on the test's collection manager.
struct Nlm<'a>(&'a Env);

fn nlm(env: &Env) -> Nlm<'_> {
    Nlm(env)
}

impl Nlm<'_> {
    fn s(&self) -> &NlSearch {
        self.0.mgr.nl_search()
    }
    fn add_model(&self, model: &mut Value, id: impl AsRef<str>, write_to_disk: bool) -> Op<bool> {
        self.s().add_model(model, id.as_ref(), write_to_disk, false).map(|()| true).into()
    }
    fn get_model(&self, id: impl AsRef<str>) -> Op<Value> {
        self.s().get_model(id.as_ref()).into()
    }
    fn delete_model(&self, id: impl AsRef<str>) -> Op<Value> {
        self.s().delete_model(id.as_ref()).into()
    }
    fn get_all_models(&self) -> Op<Value> {
        Op::ok_with(self.s().get_all_models())
    }
    fn update_model(&self, id: impl AsRef<str>, model: Value) -> Op<Value> {
        self.s().update_model(id.as_ref(), &model).into()
    }
    /// `init(store)`: the stored models of the test's store, without calling them.
    fn init<S>(&self, _store: S) -> Op<i64> {
        Op::ok_with(self.s().init(self.0.mgr.store().clone()) as i64)
    }
    fn dispose(&self) {
        self.s().dispose();
    }
    fn get_schema_prompt(&self, collection: impl AsRef<str>, ttl: u64, params: impl Borrow<SchemaPromptParams>) -> Op<String> {
        self.s().get_schema_prompt(&self.0.mgr, collection.as_ref(), ttl, params.borrow()).into()
    }
    fn clear_schema_prompt(&self, collection: impl AsRef<str>) {
        self.s().clear_schema_prompt(collection.as_ref());
    }
    fn has_cached_schema_prompt(&self, collection: impl AsRef<str>) -> bool {
        self.s().has_cached_schema_prompt(collection.as_ref())
    }
    fn process_nl_query_and_augment_params(&self, params: &mut BTreeMap<String, String>) -> Op<u64> {
        self.s().process_nl_query_and_augment_params(&self.0.mgr, params, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC).into()
    }
    fn add_nl_query_data_to_results(&self, results: &mut Value, params: &BTreeMap<String, String>, nl_ms: u64) {
        NlSearch::add_nl_query_data_to_results(results, params, nl_ms, false);
    }
    fn set_mock_time_for_testing(&self, t: std::time::SystemTime) {
        self.s().set_mock_time(t);
    }
    fn advance_mock_time_for_testing(&self, seconds: u64) {
        self.s().advance_mock_time(seconds);
    }
}

/// `NaturalLanguageSearchModel::…` statics on the manager's model.
struct Nlsm<'a>(&'a Env);

fn nlsm(env: &Env) -> Nlsm<'_> {
    Nlsm(env)
}

/// `{}` response headers.
trait MockHeaders {
    fn headers(self) -> BTreeMap<String, String>;
}
impl MockHeaders for EmptyList {
    fn headers(self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}

impl Nlsm<'_> {
    fn add_mock_response(&self, body: impl AsRef<str>, status: i64, headers: impl MockHeaders) {
        self.0.mgr.nl_search().model.add_mock_response(body.as_ref(), status, headers.headers());
    }
    fn clear_mock_responses(&self) {
        self.0.mgr.nl_search().model.clear_mock_responses();
    }
    fn enable_request_capture(&self) {
        self.0.mgr.nl_search().model.enable_request_capture();
    }
    fn disable_request_capture(&self) {
        self.0.mgr.nl_search().model.disable_request_capture();
    }
    fn get_num_captured_requests(&self) -> usize {
        self.0.mgr.nl_search().model.captured_requests().len()
    }
}

/// The fixture's `create_valid_model_config`.
fn create_valid_model_config() -> Value {
    parse(r#"{"model_name": "openai/gpt-3.5-turbo", "api_key": "YOUR_OPENAI_API_KEY", "max_bytes": 1024, "temperature": 0.0}"#)
}

/// The fixture's `add_valid_model_mock_response`: a chat answer for the validation call.
fn add_valid_model_mock_response(env: &Env) {
    nlsm(env).add_mock_response(
        r#"{"object": "chat.completion", "model": "gpt-3.5-turbo", "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello! How can I help you today?"}, "finish_reason": "stop"}]}"#,
        200,
        EMPTY,
    );
}

/// The fixture's `add_search_params_mock_response(params)`: a chat answer whose content is the params.
fn add_search_params_mock_response(env: &Env, params: Value) {
    let response = json!({"choices": [{"message": {"role": "assistant", "content": ts_json::to_string(&params)}, "finish_reason": "stop"}]});
    nlsm(env).add_mock_response(ts_json::to_string(&response), 200, EMPTY);
}

/// `schema_prompt_params_t::parse(req_params)`.
fn parse_prompt_params(req: &BTreeMap<String, String>) -> Op<SchemaPromptParams> {
    SchemaPromptParams::parse(req).into()
}

/// The fixture's `store`.
struct TestStore<'a>(&'a Env);

impl TestStore<'_> {
    fn insert(&self, key: &str, value: impl AsRef<str>) -> bool {
        self.0.mgr.store().insert(key, value.as_ref()).is_ok()
    }
}

/// The test's `generate_rsa_private_key_pem()`: v31 makes a fresh 2048-bit key with OpenSSL; this is one such
/// key, made once for the tests (it signs nothing anywhere else).
fn generate_rsa_private_key_pem() -> String {
    TEST_RSA_PEM.to_string()
}

const TEST_RSA_PEM: &str = r#"-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQDWa1gB7RaFuyME
3PKcfJu1lejJ1YSWpsK2R6y+U7OijL3dykKM2M97urg8Rkp1EEY8w1eDeGZIObHF
DytIXy9GjJmHvHX0/3HOFsgpiOd2eQV8YJlXrBW7pgd6qpWbjOXEHm0nyqNw5tQH
aRVyPu/LgTonNCS4x4wVLJnUJ3EpbZZBnS2Bj8IfzMtrMRsrlexEPcSeM9AiA0eI
BrwB5INFNViZ6Yq5qUVMa48p4rI/ZA4uhHjTXOv6gZy4EW2lcfG636ODWs+Dihm1
dwViYXlnV0Uh9/0wQ2g3277989gJXJFYh3oIei/lXVWr2tKkXFZFwz/EMM4euA7S
/mYdpk35AgMBAAECggEAFAdHhjkzibRW62UJaHf0l3v0Qv4lz2iuTBaFL+tjnoMP
rSrvwnZHaI2iw0aRkpO9ln7CAEQmfF1J71f2ZAviv5qchg2i5bVYAmHQZUjQzhk0
hk9Y+NPYh9mqCIRB9fCtpFRvP8XxibdAsPHY5f4I/3UHuJJp/Qnur3+mCCd9ri/O
5yiQfNbcPHcJ8JipmQtauVfwtl+RiHUYFXtnKjEWEnDCDjly6X0cP6Bn6kuTYTUT
FaSDFmOnPcwIJhhWlr+Rizofl8gg7HyarSnpASfOy+t1mGOs+N4S2LIrCoEbu3fd
YRYoUTWuQkV33lNb0QhVEsaDgUPthTAqBmev0cWXjQKBgQDrL/VmYLr61yb2h1W0
7alo+Jp0R5OzUXjUy3E6IphoiDdXOmQET2iRwZ9B2IglQXYWnsIQ3z0yN4bPn4Bn
LetOuW+pG+inOejKTf6kwfp3NTIRGa8S84rAV5wFoRsVmm0tKsq1B1DnXAAezHQV
aAZYaw5XzykpkfoGaXmxQ0MBbwKBgQDpZOWWMow4SshwxwhfzNWQaUmYsw+TwoFd
ZiNtQjdA92RidoAxxtMMwJ6ECwWlAUGM5NlyDMs5vF/2eio004U7Bmnvl0jBWJtk
mh2xjpFNnssh1Wh1gzKjjOdYJeB1S6vDUXS6GjXy4UdEg6CxpkU0Ns8EYA26uQcN
pMJ2mAEjFwKBgQCzvVVIxshfiCqo4kkoGzILnWM9Vq6UrsEvr8N68JGV4fSZX3Cs
sptyOY2i3v89qce8Bdy+1D2KsVEAQB/7uuZIpgOmNEQb+W/lnLHt7KmkjS0UUJKy
Yxo5YTtGOhfe7MRfboK40zyLdI5K+2oEKhofXMH7bcFBmeSBHf748DS3VQKBgE42
W6GrqsWqeeUhLbM850yPm/Qp/Uxc4BE2iySwDegdf2xnnaoQoOUjH3vMXcXf1+Gp
Rx0rIGdmsxnb8ozlXT5cdd+uaNkyIlDiPJUl25eRYS0jYPAQWUXpkBVADCoCg7re
byl2YyHTUJirK4yc1ZAb1d/3eGJcYvq1fd1ULv1dAoGAOntxV8PNwLKVKbL114JJ
TXjED0zcVIp5SEiMdCiyjsmDYFUoRxp81fgaOvmKuBWdByEzhf4r2L5aZXEDHgv/
4ZezukfderEqU1O+gQHqSb+6AAlYYNbmnPkLhPRces7ihhRR/uUkPnqQIoFsmwxH
L+pQhhrvszIl1jRq2PhPR+o=
-----END PRIVATE KEY-----
"#;

/// nlohmann `empty()`: null, or an empty object or array.
fn json_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Object(o) => o.is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

/// The fixture's `SetUp` after the collection manager: the models of the store, no mock answers.
fn setup(env: &Env) {
    nlsm(env).clear_mock_responses();
}

