//! v31 `test/natural_language_search_model_manager_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    non_camel_case_types,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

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
    fn get_schema_prompt(
        &self,
        collection: impl AsRef<str>,
        ttl: u64,
        params: impl Borrow<SchemaPromptParams>,
    ) -> Op<String> {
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
    parse(
        r#"{"model_name": "openai/gpt-3.5-turbo", "api_key": "YOUR_OPENAI_API_KEY", "max_bytes": 1024, "temperature": 0.0}"#,
    )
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

#[test]
fn AddModelSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    add_valid_model_mock_response(&env);

    let mut model_config = create_valid_model_config();
    let mut model_id = ("test_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "");
    assert!(result.ok(), "{}", result.error());
}

#[test]
fn AddModelFailure() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "YOUR_OPENAI_API_KEY",
      "temperature": 0.0
    }"#,
    );
    let mut model_id = ("test_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `max_bytes` is not provided or not a positive integer.");
    assert!(!result.ok());
    let mut model = nlm(&env).get_model(&model_id);
    assert!(!model.ok());
}

#[test]
fn GetModelSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    add_valid_model_mock_response(&env);

    let mut model_config = create_valid_model_config();
    let mut model_id = ("test_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(result.ok(), "{}", result.error());
    let mut model = nlm(&env).get_model(&model_id);
    assert!(model.ok(), "{}", model.error());
    assert_eq!(model.get()["id"], model_id);
}

#[test]
fn GetModelFailure() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut model = nlm(&env).get_model("non_existent_model_id");
    assert!(!model.ok());
    assert_eq!(model.error(), "Model not found");
}

#[test]
fn DeleteModelSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    add_valid_model_mock_response(&env);

    let mut model_config = create_valid_model_config();
    let mut model_id = ("test_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(result.ok(), "{}", result.error());
    let mut model = nlm(&env).get_model(&model_id);
    assert!(model.ok(), "{}", model.error());
    model = nlm(&env).delete_model(&model_id);
    assert!(model.ok(), "{}", model.error());
    assert_eq!(model.get()["id"], model_id);
    model = nlm(&env).get_model(&model_id);
    assert!(!model.ok());
}

#[test]
fn DeleteModelFailure() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut model = nlm(&env).delete_model("non_existent_model_id");
    assert!(!model.ok());
    assert_eq!(model.error(), "Model not found");
}

#[test]
fn AddModelInvalidAPIKeyOpenAI() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock an invalid API key response from OpenAI
    nlsm(&env).add_mock_response(r#"{
      "error": {
        "message": "Incorrect API key provided: YOUR_OPENAI_API_KEY. You can find your API key at https://platform.openai.com/account/api-keys.",
        "type": "invalid_request_error",
        "param": null,
        "code": "invalid_api_key"
      }
    }"#, 401, EMPTY);

    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "YOUR_OPENAI_API_KEY",
      "max_bytes": 1024,
      "temperature": 0.0
    }"#,
    );
    let mut model_id = ("test_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(!result.ok());
    assert_ne!(result.error().find("Incorrect API key provided"), None);
}

#[test]
fn AddModelAPITimeoutOpenAI() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock a timeout response
    nlsm(&env).add_mock_response("", 408, EMPTY);

    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "YOUR_OPENAI_API_KEY",
      "max_bytes": 1024,
      "temperature": 0.0
    }"#,
    );
    let mut model_id = ("test_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(!result.ok());
    assert_eq!(result.error(), "OpenAI API timeout.");
}

#[test]
fn AddModelInvalidAPIKeyCloudflare() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock an invalid API key response from Cloudflare
    nlsm(&env).add_mock_response(
        r#"{
      "errors": [
        {
          "message": "Authentication error: Invalid API key",
          "code": 10000
        }
      ],
      "success": false
    }"#,
        403,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
      "model_name": "cloudflare/@cf/meta/llama-2-7b-chat-int8",
      "api_key": "INVALID_API_KEY",
      "account_id": "test_account",
      "max_bytes": 1024
    }"#,
    );
    let mut model_id = ("test_cf_model").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(!result.ok());
    assert_ne!(result.error().find("Authentication error"), None);
}

#[test]
fn AddModelInvalidCredentialsGCP() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock an invalid credentials response from GCP
    nlsm(&env).add_mock_response(r#"{
      "error": {
        "code": 401,
        "message": "Request had invalid authentication credentials. Expected OAuth 2 access token, login cookie or other valid authentication credential.",
        "status": "UNAUTHENTICATED"
      }
    }"#, 401, EMPTY);

    // Mock failed token refresh
    nlsm(&env).add_mock_response(
        r#"{
      "error": "invalid_grant",
      "error_description": "Token has been expired or revoked."
    }"#,
        400,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
      "model_name": "gcp/gemini-pro",
      "project_id": "test-project",
      "access_token": "expired_token",
      "refresh_token": "invalid_refresh_token",
      "client_id": "test_client_id",
      "client_secret": "test_client_secret",
      "max_bytes": 1024
    }"#,
    );
    let mut model_id = ("test_gcp_model").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(!result.ok());
    // Check that the error message is properly formatted without embedded JSON
    assert_ne!(result.error().find("Failed to refresh GCP access token: GCP OAuth API error: invalid_grant - Token has been expired or revoked."), None);
}

#[test]
fn GetAllModelsSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful validation responses for both models
    nlsm(&env).add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-3.5-turbo",
      "choices": [
        {
          "index": 0,
          "message": {
            "role": "assistant",
            "content": "Hello!"
          },
          "finish_reason": "stop"
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    nlsm(&env).add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-3.5-turbo",
      "choices": [
        {
          "index": 0,
          "message": {
            "role": "assistant",
            "content": "Hello!"
          },
          "finish_reason": "stop"
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "YOUR_OPENAI_API_KEY",
      "max_bytes": 1024,
      "temperature": 0.0
    }"#,
    );
    let mut model_id_1 = ("test_model_id_1").to_string();
    let mut model_id_2 = ("test_model_id_2").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id_1, false);
    assert!(result.ok(), "{}", result.error());
    result = nlm(&env).add_model(&mut model_config, &model_id_2, false);
    assert!(result.ok(), "{}", result.error());
    let mut models = nlm(&env).get_all_models();
    assert!(models.ok(), "{}", models.error());
    assert_eq!(models.get().size(), 2);
    assert_eq!(models.get()[0]["id"], model_id_2);
    assert_eq!(models.get()[0]["model_name"], "openai/gpt-3.5-turbo");
    assert_eq!(models.get()[1]["id"], model_id_1);
    assert_eq!(models.get()[1]["model_name"], "openai/gpt-3.5-turbo");
}

#[test]
fn ReplicationInitDbReloadsNaturalLanguageSearchModelsFromStore() {
    let mut env = Env::new();
    setup(&env);
    add_valid_model_mock_response(&env);
    let mut model_config = create_valid_model_config();
    assert!(nlm(&env).add_model(&mut model_config, "persisted_model", true).ok());
    assert_eq!(nlm(&env).get_all_models().get().as_array().map_or(0, Vec::len), 1);
    nlm(&env).dispose();
    assert!(nlm(&env).get_all_models().get().as_array().is_some_and(Vec::is_empty));
    // `ReplicationState::init_db()` loads the collection manager again from the store.
    env.restart();
    let models = nlm(&env).get_all_models().get();
    assert_eq!(models.as_array().map_or(0, Vec::len), 1);
    assert_eq!(models[0]["id"], "persisted_model");
}

#[test]
fn UpdateModelSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful validation for initial OpenAI model
    nlsm(&env).add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-3.5-turbo",
      "choices": [
        {
          "index": 0,
          "message": {
            "role": "assistant",
            "content": "Hello!"
          },
          "finish_reason": "stop"
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "YOUR_OPENAI_API_KEY",
      "max_bytes": 1024,
      "temperature": 0.0
    }"#,
    );
    let mut model_id = ("test_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(result.ok(), "{}", result.error());

    // Mock successful validation for updated Cloudflare model
    nlsm(&env).add_mock_response(
        r#"{
      "result": {
        "response": "Hello from Cloudflare!"
      },
      "success": true
    }"#,
        200,
        EMPTY,
    );

    model_config["model_name"] = json!("cloudflare/llama-3.2-70b-instruct");
    model_config["account_id"] = json!("YOUR_CLOUDFLARE_ACCOUNT_ID");
    let mut update_result = nlm(&env).update_model(&model_id, model_config.clone());
    assert_eq!(update_result.error(), "");
    assert!(update_result.ok(), "{}", update_result.error());
    let mut model = nlm(&env).get_model(&model_id);
    assert!(model.ok(), "{}", model.error());
    assert_eq!(model.get()["model_name"], "cloudflare/llama-3.2-70b-instruct");
}

#[test]
fn UpdateModelFailure() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful validation for initial model
    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Hello!"
        },
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "YOUR_OPENAI_API_KEY",
    "max_bytes": 1024,
    "temperature": 0.0
  }"#,
    );
    let mut model_id = ("test_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(result.ok(), "{}", result.error());
    model_config["model_name"] = json!("cloudflare/llama-3.2-70b-instruct");
    let mut update_result = nlm(&env).update_model(&model_id, model_config.clone());
    assert_eq!(update_result.error(), "Property `account_id` is missing or is not a non-empty string.");
    assert!(!update_result.ok());
}

#[test]
fn GetSchemaPromptSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "price", "type": "int32"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut insert_doc = json!({});
    let mut docs = strs(&[
        r#"{"title": "Cool trousers", "price": 100, "category": "clothing", "tags": ["trousers", "cool"]}"#,
        r#"{"title": "Expensive trousers", "price": 200, "category": "clothing", "tags": ["trousers", "expensive"]}"#,
        r#"{"title": "Utensils", "price": 10, "category": "home", "tags": ["utensils", "tag1", "tag2", "tag3", "tag4", "tag5", "tag6", "tag7"]}"#,
    ]);
    let mut import_op = coll_create_op.get().add_many(&mut docs, &mut insert_doc, vec![Arg::from((UPSERT).clone())]);
    assert_eq!(import_op["num_imported"], 3);

    let mut schema_prompt = nlm(&env).get_schema_prompt(
        coll_create_op.get().get_name(),
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_eq!(
        schema_prompt.get(),
        r#"You are given the database schema structure below. Your task is to extract relevant SQL-like query parameters from the user's search query.

Database Schema:
Table fields are listed in the format: [Field Name] [Data Type] [Is Indexed] [Is Faceted] [Enum Values]

| Field Name | Data Type | Is Indexed | Is Faceted | Enum Values |
|------------|-----------|------------|------------|-------------|
| price | int32 | Yes | No | N/A |
| category | string | Yes | Yes | [clothing, home] |
| title | string | Yes | No | N/A |
| tags | string[] | Yes | Yes | [trousers, tag7, tag6, tag5, tag4, tag3, tag2, tag1, cool, utensils, ...] |

Instructions:
1. Find all search terms that match fields in the schema.
2. Find filter values for faceted fields. Map user intent to the appropriate value when possible.
3. Ensure that filter terms are properly associated with their fields.
4. For faceted fields, use the example values to interpret user intent even if the exact value isn't specified.
5. Infer query parameters from context, even if not explicitly mentioned.

Typesense Query Syntax:

Filtering:
- Matching values: {fieldName}:{value} or {fieldName}:[value1,value2] for OR conditions
- Numeric filters: {fieldName}:[min..max] for ranges, or {fieldName}:>, {fieldName}:<, {fieldName}:>=, {fieldName}:<=, {fieldName}:=
- Multiple conditions: {condition1} && {condition2}
- OR conditions across fields: {fieldName1}:{value1} || {fieldName2}:{value2}
- Negation: {fieldName}:!= or {fieldName}:!=[value1,value2]
- For values with parentheses, surround with backticks: {fieldName}:`value (with parentheses)`

Sorting:
- Format: {fieldName}:asc or {fieldName}:desc, maximum 3 fields
- Multiple sort fields: {fieldName1}:asc,{fieldName2}:desc

The output should be in JSON format like this:
{
  "q": "Include query only if both filter_by and sort_by are inadequate, remove any other text converted into filter_by or sort_by from the query",
  "filter_by": "typesense filter syntax explained above",
  "sort_by": "typesense sort syntax explained above"
}
"#
    );
}

#[test]
fn SchemaPromptFacetValueCaps() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "category", "type": "string", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    // cat01 gets 12 docs, cat02 gets 11 ... cat12 gets 1, so facet counts order the values deterministically
    let mut docs: Vec<String> = vec![];
    for i in 1..=12 {
        let mut category =
            (format!("{}{}{}", "cat", String::from(if i < 10 { "0" } else { "" }), (i).to_string())).to_string();
        for j in 0..(13 - i) {
            let mut doc = json!({});
            doc["title"] = json!(format!("{}{}{}", category, " doc ", (j).to_string()));
            doc["category"] = json!(category);
            docs.push_back(doc.dump());
        }
    }

    let mut insert_doc = json!({});
    let mut import_op = coll_create_op.get().add_many(&mut docs, &mut insert_doc, vec![Arg::from((UPSERT).clone())]);
    assert_eq!(import_op["num_imported"], 78);

    let mut collection_name = (coll_create_op.get().get_name()).to_string();

    // defaults are unchanged: 20 values fetched, first 10 listed
    let mut schema_prompt = nlm(&env).get_schema_prompt(
        &collection_name,
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_ne!(schema_prompt.get().find("| category | string | Yes | Yes | [cat01, cat02, cat03, cat04, cat05, cat06, cat07, cat08, cat09, cat10, ...] |"),
            None);

    // raising both caps lists every value and drops the truncation marker
    let mut all_values = schema_prompt_params_t::default();
    all_values.max_facet_values = 12;
    all_values.schema_sample_values = 12;
    schema_prompt = nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &all_values);
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_ne!(schema_prompt.get().find("| category | string | Yes | Yes | [cat01, cat02, cat03, cat04, cat05, cat06, cat07, cat08, cat09, cat10, cat11, cat12] |"),
            None);

    // lowering only the display cap still fetches 20, so the marker stays
    let mut fewer_shown = schema_prompt_params_t::default();
    fewer_shown.schema_sample_values = 3;
    schema_prompt = nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &fewer_shown);
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_ne!(schema_prompt.get().find("| category | string | Yes | Yes | [cat01, cat02, cat03, ...] |"), None);

    // the collection cap truncates before the display cap is applied
    let mut fewer_fetched = schema_prompt_params_t::default();
    fewer_fetched.max_facet_values = 2;
    schema_prompt = nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &fewer_fetched);
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_ne!(schema_prompt.get().find("| category | string | Yes | Yes | [cat01, cat02] |"), None);

    // nothing listed, but the field is still flagged as having values
    let mut none_shown = schema_prompt_params_t::default();
    none_shown.schema_sample_values = 0;
    schema_prompt = nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &none_shown);
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_ne!(schema_prompt.get().find("| category | string | Yes | Yes | [...] |"), None);
}

#[test]
fn SchemaPromptFacetFieldsSelection() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true},
      {"name": "price", "type": "int32", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut insert_doc = json!({});
    let mut docs = strs(&[
        r#"{"title": "Cool trousers", "category": "clothing", "tags": ["trousers", "cool"], "price": 100}"#,
        r#"{"title": "Warm trousers", "category": "clothing", "tags": ["trousers", "warm"], "price": 200}"#,
        r#"{"title": "Utensils", "category": "home", "tags": ["utensils"], "price": 10}"#,
    ]);
    let mut import_op = coll_create_op.get().add_many(&mut docs, &mut insert_doc, vec![Arg::from((UPSERT).clone())]);
    assert_eq!(import_op["num_imported"], 3);

    let mut collection_name = (coll_create_op.get().get_name()).to_string();

    // unlisted facet fields stay in the schema table but contribute no values
    let mut only_category = schema_prompt_params_t::default();
    only_category.facet_fields = ["category"].iter().map(|s| s.to_string()).collect();
    let mut schema_prompt =
        nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &only_category);
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_ne!(schema_prompt.get().find("| category | string | Yes | Yes | [clothing, home] |"), None);
    assert_ne!(schema_prompt.get().find("| tags | string[] | Yes | Yes | [Faceted field with unique values] |"), None);

    let mut unknown_field = schema_prompt_params_t::default();
    unknown_field.facet_fields = ["category", "not_a_field"].iter().map(|s| s.to_string()).collect();
    schema_prompt = nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &unknown_field);
    assert!(!schema_prompt.ok());
    assert_eq!(schema_prompt.code(), 400);
    assert_eq!(
        schema_prompt.error(),
        "Field `not_a_field` in `nl_facet_fields` is not a faceted string field in collection `titles`."
    );

    let mut non_faceted_field = schema_prompt_params_t::default();
    non_faceted_field.facet_fields = ["title"].iter().map(|s| s.to_string()).collect();
    schema_prompt =
        nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &non_faceted_field);
    assert!(!schema_prompt.ok());
    assert_eq!(
        schema_prompt.error(),
        "Field `title` in `nl_facet_fields` is not a faceted string field in collection `titles`."
    );

    // faceted, but only string values are enumerated in the prompt
    let mut numeric_facet_field = schema_prompt_params_t::default();
    numeric_facet_field.facet_fields = ["price"].iter().map(|s| s.to_string()).collect();
    schema_prompt =
        nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &numeric_facet_field);
    assert!(!schema_prompt.ok());
    assert_eq!(
        schema_prompt.error(),
        "Field `price` in `nl_facet_fields` is not a faceted string field in collection `titles`."
    );
}

#[test]
fn SchemaPromptCachedPerPromptParams() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut insert_doc = json!({});
    let mut docs = strs(&[
        r#"{"title": "Cool trousers", "category": "clothing", "tags": ["trousers", "cool"]}"#,
        r#"{"title": "Utensils", "category": "home", "tags": ["utensils"]}"#,
    ]);
    let mut import_op = coll_create_op.get().add_many(&mut docs, &mut insert_doc, vec![Arg::from((UPSERT).clone())]);
    assert_eq!(import_op["num_imported"], 2);

    let mut collection_name = (coll_create_op.get().get_name()).to_string();

    let mut only_category = schema_prompt_params_t::default();
    only_category.facet_fields = ["category"].iter().map(|s| s.to_string()).collect();

    let mut default_prompt = nlm(&env).get_schema_prompt(
        &collection_name,
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(default_prompt.ok(), "{}", default_prompt.error());

    let mut scoped_prompt =
        nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &only_category);
    assert!(scoped_prompt.ok(), "{}", scoped_prompt.error());

    // one set of params must not serve another set's cached prompt
    assert_ne!(default_prompt.get(), scoped_prompt.get());
    assert!(nlm(&env).has_cached_schema_prompt(&collection_name));

    let mut update_schema = parse(
        r#"{
    "fields": [
      {"name": "tags", "drop": true}
    ]
  }"#,
    );
    let mut update_op = coll_create_op.get().alter(&mut update_schema);
    assert!(update_op.ok(), "{}", update_op.error());

    // both variants are still served from the cache
    let mut cached_default = nlm(&env).get_schema_prompt(
        &collection_name,
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(cached_default.ok(), "{}", cached_default.error());
    assert_eq!(cached_default.get(), default_prompt.get());

    let mut cached_scoped =
        nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &only_category);
    assert!(cached_scoped.ok(), "{}", cached_scoped.error());
    assert_eq!(cached_scoped.get(), scoped_prompt.get());

    // clearing the collection drops every variant, not just the default one
    nlm(&env).clear_schema_prompt(&collection_name);
    assert!(!nlm(&env).has_cached_schema_prompt(&collection_name));

    cached_default = nlm(&env).get_schema_prompt(
        &collection_name,
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(cached_default.ok(), "{}", cached_default.error());
    assert_eq!(cached_default.get().find("| tags |"), None);

    cached_scoped = nlm(&env).get_schema_prompt(&collection_name, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &only_category);
    assert!(cached_scoped.ok(), "{}", cached_scoped.error());
    assert_eq!(cached_scoped.get().find("| tags |"), None);
}

#[test]
fn SchemaPromptParamsParsing() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut parse_op = parse_prompt_params(&req_params);
    assert!(parse_op.ok(), "{}", parse_op.error());
    assert_eq!(parse_op.get().max_facet_values, 20);
    assert_eq!(parse_op.get().schema_sample_values, 10);
    assert_eq!(parse_op.get().facet_sample_percent, 20);
    assert_eq!(parse_op.get().facet_sample_threshold, 1000);
    assert!(parse_op.get().facet_fields.empty());

    req_params.insert(("nl_max_facet_values").to_string(), ("500").into());
    req_params.insert(("nl_schema_sample_values").to_string(), ("400").into());
    req_params.insert(("nl_facet_sample_percent").to_string(), ("100").into());
    req_params.insert(("nl_facet_sample_threshold").to_string(), ("5000").into());
    req_params.insert(("nl_facet_fields").to_string(), ("category, tags").into());
    parse_op = parse_prompt_params(&req_params);
    assert!(parse_op.ok(), "{}", parse_op.error());
    assert_eq!(parse_op.get().max_facet_values, 500);
    assert_eq!(parse_op.get().schema_sample_values, 400);
    assert_eq!(parse_op.get().facet_sample_percent, 100);
    assert_eq!(parse_op.get().facet_sample_threshold, 5000);
    assert_eq!(parse_op.get().facet_fields, strs(&["category", "tags"]));

    req_params.clear();
    req_params.insert(("nl_max_facet_values").to_string(), ("abc").into());
    parse_op = parse_prompt_params(&req_params);
    assert!(!parse_op.ok());
    assert_eq!(parse_op.code(), 400);
    assert_eq!(parse_op.error(), "Parameter `nl_max_facet_values` must be a positive integer.");

    req_params.clear();
    req_params.insert(("nl_schema_sample_values").to_string(), ("-1").into());
    parse_op = parse_prompt_params(&req_params);
    assert!(!parse_op.ok());
    assert_eq!(parse_op.error(), "Parameter `nl_schema_sample_values` must be a positive integer.");

    req_params.clear();
    req_params.insert(("nl_max_facet_values").to_string(), ("10001").into());
    parse_op = parse_prompt_params(&req_params);
    assert!(!parse_op.ok());
    assert_eq!(parse_op.error(), "Parameter `nl_max_facet_values` cannot exceed 10000.");

    req_params.clear();
    req_params.insert(("nl_schema_sample_values").to_string(), ("10001").into());
    parse_op = parse_prompt_params(&req_params);
    assert!(!parse_op.ok());
    assert_eq!(parse_op.error(), "Parameter `nl_schema_sample_values` cannot exceed 10000.");

    req_params.clear();
    req_params.insert(("nl_facet_sample_percent").to_string(), ("101").into());
    parse_op = parse_prompt_params(&req_params);
    assert!(!parse_op.ok());
    assert_eq!(parse_op.error(), "Parameter `nl_facet_sample_percent` must be between 0 and 100.");

    // empty values fall back to the defaults instead of erroring
    req_params.clear();
    req_params.insert(("nl_max_facet_values").to_string(), ("").into());
    req_params.insert(("nl_facet_fields").to_string(), ("").into());
    parse_op = parse_prompt_params(&req_params);
    assert!(parse_op.ok(), "{}", parse_op.error());
    assert_eq!(parse_op.get().max_facet_values, 20);
    assert!(parse_op.get().facet_fields.empty());
}

#[test]
fn SchemaPromptParamsFromRequestAndPreset() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {"role": "assistant", "content": "Hello!"},
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "YOUR_OPENAI_API_KEY",
    "max_bytes": 1024,
    "temperature": 0.0
  }"#,
    );
    let mut model_id = ("default").to_string();
    let mut add_model_op = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(add_model_op.ok(), "{}", add_model_op.error());

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "category", "type": "string", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("cheap trousers").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());
    req_params.insert(("nl_facet_sample_percent").to_string(), ("101").into());

    let mut nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(!nl_search_op.ok());
    assert_eq!(nl_search_op.code(), 400);
    assert_eq!(nl_search_op.error(), "Parameter `nl_facet_sample_percent` must be between 0 and 100.");
    assert_eq!(req_params["error"], "Parameter `nl_facet_sample_percent` must be between 0 and 100.");
    assert_eq!(req_params["_nl_processing_failed"], "true");
    assert_eq!(req_params["q"], "cheap trousers");

    // the preset API stores the search params object itself, without a `value` wrapper
    let mut preset_value = parse(
        r#"{
    "collection": "titles",
    "nl_query": true,
    "nl_max_facet_values": 500,
    "nl_schema_sample_values": 400,
    "nl_facet_fields": "category"
  }"#,
    );

    let mut preset_op = env.upsert_preset("titles-nl-preset", preset_value);
    assert!(preset_op.ok(), "{}", preset_op.error());

    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "{\n  \"q\": \"trousers\",\n  \"filter_by\": \"category:clothing\",\n  \"sort_by\": \"\"\n}"
        },
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    req_params.clear();
    req_params.insert(("preset").to_string(), ("titles-nl-preset").into());
    req_params.insert(("q").to_string(), ("cheap trousers").into());
    req_params.insert(("query_by").to_string(), ("title").into());

    nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(nl_search_op.ok(), "{}", nl_search_op.error());
    assert_eq!(req_params["collection"], "titles");
    assert_eq!(req_params["nl_max_facet_values"], "500");
    assert_eq!(req_params["nl_schema_sample_values"], "400");
    assert_eq!(req_params["nl_facet_fields"], "category");
    assert_eq!(req_params["filter_by"], "category:clothing");
}

#[test]
fn InvalidPresetFacetLimit() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    for value in [json!(-1), json!(2.5)].iter() {
        let mut preset_value = json!({"nl_query": true, "nl_max_facet_values": value});
        assert!(env.upsert_preset("invalid-nl-preset", preset_value).ok());

        let mut req_params = params(&[
            (&*("preset"), &*("invalid-nl-preset")),
            (&*("collection"), &*("products")),
            (&*("q"), &*("cheap trousers")),
        ]);
        // No model is registered: validation must reject the limit before model processing.
        let mut result = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
        assert!(!result.ok());
        assert_eq!(result.code(), 400);
        assert_eq!(result.error(), "Parameter `nl_max_facet_values` must be a positive integer.");
        assert_eq!(req_params["_nl_processing_failed"], "true");
        assert_eq!(req_params["q"], "cheap trousers");
    }
}

#[test]
fn NonScalarPresetValue() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    for value in [json!([]), json!({}), Value::Null].iter() {
        let mut preset_value = json!({"nl_query": true, "collection": value});
        assert!(env.upsert_preset("non-scalar-nl-preset", preset_value).ok());

        let mut req_params = params(&[(&*("preset"), &*("non-scalar-nl-preset")), (&*("q"), &*("cheap trousers"))]);
        let mut result = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
        assert!(!result.ok());
        assert_eq!(result.code(), 400);
        assert_eq!(result.error(), "Invalid value for `collection` in preset `non-scalar-nl-preset`.");
        assert_eq!(req_params["_nl_processing_failed"], "true");
        assert_eq!(req_params.count("collection"), 0);
    }
}

#[test]
fn MissingCollection() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut req_params = params(&[(&*("nl_query"), &*("true")), (&*("q"), &*("cheap trousers"))]);
    let mut result = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Parameter `collection` is required.");
}

#[test]
fn PresetFacetFieldsMissingFromCollection() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {"role": "assistant", "content": "Hello!"},
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "YOUR_OPENAI_API_KEY",
    "max_bytes": 1024,
    "temperature": 0.0
  }"#,
    );
    let mut model_id = ("default").to_string();
    let mut add_model_op = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(add_model_op.ok(), "{}", add_model_op.error());

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "category", "type": "string", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    // a preset is collection agnostic, so its field list can name a field the target collection does not have
    let mut preset_value = parse(
        r#"{
    "nl_query": true,
    "nl_facet_fields": "brand"
  }"#,
    );

    let mut preset_op = env.upsert_preset("nl-preset", preset_value);
    assert!(preset_op.ok(), "{}", preset_op.error());

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("preset").to_string(), ("nl-preset").into());
    req_params.insert(("q").to_string(), ("cheap trousers").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());

    let mut nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(!nl_search_op.ok());
    assert_eq!(nl_search_op.code(), 400);
    assert_eq!(
        nl_search_op.error(),
        "Error generating schema prompt: Field `brand` in `nl_facet_fields` is not a faceted string field in collection `titles`."
    );

    // the search still runs, with the raw question as the query
    assert_eq!(req_params["q"], "cheap trousers");
    assert_eq!(req_params["_fallback_q_used"], "true");
    assert_eq!(req_params["_nl_processing_failed"], "true");
    assert_eq!(req_params.count("filter_by"), 0);

    let mut results_json = parse(r#"{"found": 0, "hits": []}"#);
    nlm(&env).add_nl_query_data_to_results(&mut results_json, &req_params, 0);
    assert_eq!(
        results_json["parsed_nl_query"]["error"],
        "Error generating schema prompt: Field `brand` in `nl_facet_fields` is not a faceted string field in collection `titles`."
    );
    assert!(results_json["parsed_nl_query"]["generated_params"].empty());
}

#[test]
fn RequestParamsWinOverPreset() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {"role": "assistant", "content": "Hello!"},
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "YOUR_OPENAI_API_KEY",
    "max_bytes": 1024,
    "temperature": 0.0
  }"#,
    );
    let mut model_id = ("default").to_string();
    let mut add_model_op = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(add_model_op.ok(), "{}", add_model_op.error());

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut preset_value = parse(
        r#"{
    "collection": "preset-collection",
    "nl_query": true,
    "q": "preset query",
    "nl_model_id": "preset_model",
    "nl_max_facet_values": 500,
    "nl_schema_sample_values": 400,
    "nl_facet_fields": "category"
  }"#,
    );

    let mut preset_op = env.upsert_preset("titles-nl-preset", preset_value);
    assert!(preset_op.ok(), "{}", preset_op.error());

    // an explicit nl_query=false is not flipped on by the preset
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("preset").to_string(), ("titles-nl-preset").into());
    req_params.insert(("nl_query").to_string(), ("false").into());
    req_params.insert(("q").to_string(), ("request query").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());

    let mut nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(!nl_search_op.ok());
    assert_eq!(nl_search_op.error(), "No nl_query found in either URL parameters or JSON body");
    assert_eq!(req_params["nl_query"], "false");
    assert_eq!(req_params["q"], "request query");

    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "{\n  \"q\": \"trousers\",\n  \"filter_by\": \"category:clothing\",\n  \"sort_by\": \"\"\n}"
        },
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    // every param the request set survives, the preset only fills the rest
    req_params.clear();
    req_params.insert(("preset").to_string(), ("titles-nl-preset").into());
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("request query").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());
    req_params.insert(("nl_model_id").to_string(), ("default").into());
    req_params.insert(("nl_max_facet_values").to_string(), ("30").into());
    req_params.insert(("nl_facet_fields").to_string(), ("tags").into());

    nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(nl_search_op.ok(), "{}", nl_search_op.error());
    assert_eq!(req_params["_original_nl_query"], "request query");
    assert_eq!(req_params["collection"], "titles");
    assert_eq!(req_params["nl_model_id"], "default");
    assert_eq!(req_params["nl_max_facet_values"], "30");
    assert_eq!(req_params["nl_facet_fields"], "tags");
    // unset by the request, so the preset value applies
    assert_eq!(req_params["nl_schema_sample_values"], "400");
}

#[test]
fn SchemaPromptCacheExpiryOnCollectionAlter() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "price", "type": "int32"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true}
    ]
  }"#,
    );

    nlm(&env).set_mock_time_for_testing(std::time::SystemTime::now());
    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut schema_prompt = nlm(&env).get_schema_prompt(
        coll_create_op.get().get_name(),
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_eq!(
        schema_prompt.get(),
        r#"You are given the database schema structure below. Your task is to extract relevant SQL-like query parameters from the user's search query.

Database Schema:
Table fields are listed in the format: [Field Name] [Data Type] [Is Indexed] [Is Faceted] [Enum Values]

| Field Name | Data Type | Is Indexed | Is Faceted | Enum Values |
|------------|-----------|------------|------------|-------------|
| price | int32 | Yes | No | N/A |
| category | string | Yes | Yes | [Faceted field with unique values] |
| title | string | Yes | No | N/A |
| tags | string[] | Yes | Yes | [Faceted field with unique values] |

Instructions:
1. Find all search terms that match fields in the schema.
2. Find filter values for faceted fields. Map user intent to the appropriate value when possible.
3. Ensure that filter terms are properly associated with their fields.
4. For faceted fields, use the example values to interpret user intent even if the exact value isn't specified.
5. Infer query parameters from context, even if not explicitly mentioned.

Typesense Query Syntax:

Filtering:
- Matching values: {fieldName}:{value} or {fieldName}:[value1,value2] for OR conditions
- Numeric filters: {fieldName}:[min..max] for ranges, or {fieldName}:>, {fieldName}:<, {fieldName}:>=, {fieldName}:<=, {fieldName}:=
- Multiple conditions: {condition1} && {condition2}
- OR conditions across fields: {fieldName1}:{value1} || {fieldName2}:{value2}
- Negation: {fieldName}:!= or {fieldName}:!=[value1,value2]
- For values with parentheses, surround with backticks: {fieldName}:`value (with parentheses)`

Sorting:
- Format: {fieldName}:asc or {fieldName}:desc, maximum 3 fields
- Multiple sort fields: {fieldName1}:asc,{fieldName2}:desc

The output should be in JSON format like this:
{
  "q": "Include query only if both filter_by and sort_by are inadequate, remove any other text converted into filter_by or sort_by from the query",
  "filter_by": "typesense filter syntax explained above",
  "sort_by": "typesense sort syntax explained above"
}
"#
    );

    let mut has_cached_schema_prompt = nlm(&env).has_cached_schema_prompt(coll_create_op.get().get_name());
    assert!(has_cached_schema_prompt);

    let mut update_schema = parse(
        r#"{
    "fields": [
      {"name": "tags", "drop": true}
    ]
  }"#,
    );

    let mut update_op = coll_create_op.get().alter(&mut update_schema);
    assert!(update_op.ok(), "{}", update_op.error());

    nlm(&env).clear_schema_prompt(coll_create_op.get().get_name());

    schema_prompt = nlm(&env).get_schema_prompt(
        coll_create_op.get().get_name(),
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_eq!(
        schema_prompt.get(),
        r#"You are given the database schema structure below. Your task is to extract relevant SQL-like query parameters from the user's search query.

Database Schema:
Table fields are listed in the format: [Field Name] [Data Type] [Is Indexed] [Is Faceted] [Enum Values]

| Field Name | Data Type | Is Indexed | Is Faceted | Enum Values |
|------------|-----------|------------|------------|-------------|
| price | int32 | Yes | No | N/A |
| category | string | Yes | Yes | [Faceted field with unique values] |
| title | string | Yes | No | N/A |

Instructions:
1. Find all search terms that match fields in the schema.
2. Find filter values for faceted fields. Map user intent to the appropriate value when possible.
3. Ensure that filter terms are properly associated with their fields.
4. For faceted fields, use the example values to interpret user intent even if the exact value isn't specified.
5. Infer query parameters from context, even if not explicitly mentioned.

Typesense Query Syntax:

Filtering:
- Matching values: {fieldName}:{value} or {fieldName}:[value1,value2] for OR conditions
- Numeric filters: {fieldName}:[min..max] for ranges, or {fieldName}:>, {fieldName}:<, {fieldName}:>=, {fieldName}:<=, {fieldName}:=
- Multiple conditions: {condition1} && {condition2}
- OR conditions across fields: {fieldName1}:{value1} || {fieldName2}:{value2}
- Negation: {fieldName}:!= or {fieldName}:!=[value1,value2]
- For values with parentheses, surround with backticks: {fieldName}:`value (with parentheses)`

Sorting:
- Format: {fieldName}:asc or {fieldName}:desc, maximum 3 fields
- Multiple sort fields: {fieldName1}:asc,{fieldName2}:desc

The output should be in JSON format like this:
{
  "q": "Include query only if both filter_by and sort_by are inadequate, remove any other text converted into filter_by or sort_by from the query",
  "filter_by": "typesense filter syntax explained above",
  "sort_by": "typesense sort syntax explained above"
}
"#
    );
}

#[test]
fn SchemaPromptCacheExpiryOnTTL() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    nlm(&env).set_mock_time_for_testing(std::time::SystemTime::now());

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "price", "type": "int32"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut schema_prompt = nlm(&env).get_schema_prompt(
        coll_create_op.get().get_name(),
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_eq!(
        schema_prompt.get(),
        r#"You are given the database schema structure below. Your task is to extract relevant SQL-like query parameters from the user's search query.

Database Schema:
Table fields are listed in the format: [Field Name] [Data Type] [Is Indexed] [Is Faceted] [Enum Values]

| Field Name | Data Type | Is Indexed | Is Faceted | Enum Values |
|------------|-----------|------------|------------|-------------|
| price | int32 | Yes | No | N/A |
| category | string | Yes | Yes | [Faceted field with unique values] |
| title | string | Yes | No | N/A |
| tags | string[] | Yes | Yes | [Faceted field with unique values] |

Instructions:
1. Find all search terms that match fields in the schema.
2. Find filter values for faceted fields. Map user intent to the appropriate value when possible.
3. Ensure that filter terms are properly associated with their fields.
4. For faceted fields, use the example values to interpret user intent even if the exact value isn't specified.
5. Infer query parameters from context, even if not explicitly mentioned.

Typesense Query Syntax:

Filtering:
- Matching values: {fieldName}:{value} or {fieldName}:[value1,value2] for OR conditions
- Numeric filters: {fieldName}:[min..max] for ranges, or {fieldName}:>, {fieldName}:<, {fieldName}:>=, {fieldName}:<=, {fieldName}:=
- Multiple conditions: {condition1} && {condition2}
- OR conditions across fields: {fieldName1}:{value1} || {fieldName2}:{value2}
- Negation: {fieldName}:!= or {fieldName}:!=[value1,value2]
- For values with parentheses, surround with backticks: {fieldName}:`value (with parentheses)`

Sorting:
- Format: {fieldName}:asc or {fieldName}:desc, maximum 3 fields
- Multiple sort fields: {fieldName1}:asc,{fieldName2}:desc

The output should be in JSON format like this:
{
  "q": "Include query only if both filter_by and sort_by are inadequate, remove any other text converted into filter_by or sort_by from the query",
  "filter_by": "typesense filter syntax explained above",
  "sort_by": "typesense sort syntax explained above"
}
"#
    );
    nlm(&env).advance_mock_time_for_testing(86440);
    let mut insert_doc = json!({});
    let mut docs = strs(&[
        r#"{"title": "Cool trousers", "price": 100, "category": "clothing", "tags": ["trousers", "cool"]}"#,
        r#"{"title": "Expensive trousers", "price": 200, "category": "clothing", "tags": ["trousers", "expensive"]}"#,
        r#"{"title": "Utensils", "price": 10, "category": "home", "tags": ["utensils", "tag1", "tag2", "tag3", "tag4", "tag5", "tag6", "tag7"]}"#,
    ]);
    let mut import_op = coll_create_op.get().add_many(&mut docs, &mut insert_doc, vec![Arg::from((UPSERT).clone())]);
    assert_eq!(import_op["num_imported"], 3);

    schema_prompt = nlm(&env).get_schema_prompt(
        coll_create_op.get().get_name(),
        nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC,
        schema_prompt_params_t::default(),
    );
    assert!(schema_prompt.ok(), "{}", schema_prompt.error());
    assert_eq!(
        schema_prompt.get(),
        r#"You are given the database schema structure below. Your task is to extract relevant SQL-like query parameters from the user's search query.

Database Schema:
Table fields are listed in the format: [Field Name] [Data Type] [Is Indexed] [Is Faceted] [Enum Values]

| Field Name | Data Type | Is Indexed | Is Faceted | Enum Values |
|------------|-----------|------------|------------|-------------|
| price | int32 | Yes | No | N/A |
| category | string | Yes | Yes | [clothing, home] |
| title | string | Yes | No | N/A |
| tags | string[] | Yes | Yes | [trousers, tag7, tag6, tag5, tag4, tag3, tag2, tag1, cool, utensils, ...] |

Instructions:
1. Find all search terms that match fields in the schema.
2. Find filter values for faceted fields. Map user intent to the appropriate value when possible.
3. Ensure that filter terms are properly associated with their fields.
4. For faceted fields, use the example values to interpret user intent even if the exact value isn't specified.
5. Infer query parameters from context, even if not explicitly mentioned.

Typesense Query Syntax:

Filtering:
- Matching values: {fieldName}:{value} or {fieldName}:[value1,value2] for OR conditions
- Numeric filters: {fieldName}:[min..max] for ranges, or {fieldName}:>, {fieldName}:<, {fieldName}:>=, {fieldName}:<=, {fieldName}:=
- Multiple conditions: {condition1} && {condition2}
- OR conditions across fields: {fieldName1}:{value1} || {fieldName2}:{value2}
- Negation: {fieldName}:!= or {fieldName}:!=[value1,value2]
- For values with parentheses, surround with backticks: {fieldName}:`value (with parentheses)`

Sorting:
- Format: {fieldName}:asc or {fieldName}:desc, maximum 3 fields
- Multiple sort fields: {fieldName1}:asc,{fieldName2}:desc

The output should be in JSON format like this:
{
  "q": "Include query only if both filter_by and sort_by are inadequate, remove any other text converted into filter_by or sort_by from the query",
  "filter_by": "typesense filter syntax explained above",
  "sort_by": "typesense sort syntax explained above"
}
"#
    );
}

#[test]
fn AugmentNLQuerySucess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful validation for model creation
    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Hello!"
        },
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    // Mock response for the actual NL query processing
    nlsm(&env).add_mock_response(r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "{\n  \"q\": \"test\",\n  \"filter_by\": \"make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014\",\n  \"sort_by\": \"msrp:desc\"\n}",
          "refusal": null,
          "annotations": []
        },
        "logprobs": null,
        "finish_reason": "stop"
      }
    ],
    "usage": {
      "prompt_tokens": 920,
      "completion_tokens": 58,
      "total_tokens": 978,
      "prompt_tokens_details": {
        "cached_tokens": 0,
        "audio_tokens": 0
      },
      "completion_tokens_details": {
        "reasoning_tokens": 0,
        "audio_tokens": 0,
        "accepted_prediction_tokens": 0,
        "rejected_prediction_tokens": 0
      }
    }
  }"#, 200, EMPTY);

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "price", "type": "int32"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("Find expensive laptops").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());

    let mut model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "YOUR_OPENAI_API_KEY",
    "max_bytes": 1024,
    "temperature": 0.0
  }"#,
    );
    let mut model_id = ("default").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(result.ok(), "{}", result.error());

    let mut nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(nl_search_op.ok(), "{}", nl_search_op.error());
    assert_eq!(
        req_params["filter_by"],
        "make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(req_params["sort_by"], "msrp:desc");
    assert_eq!(req_params["q"], "test");
    assert_eq!(req_params["processed_by_nl_model"], "true");
    assert_eq!(req_params["_llm_generated_params"], r#"["filter_by","q","sort_by"]"#);
    assert_eq!(
        req_params["_original_llm_filter_by"],
        "make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(
        req_params["llm_generated_filter_by"],
        "make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );

    req_params.insert(("filter_by").to_string(), ("engine_hp:>=300").into());

    // Add another mock response for the second call
    nlsm(&env).add_mock_response(r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "{\n  \"q\": \"test\",\n  \"filter_by\": \"make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014\",\n  \"sort_by\": \"msrp:desc\"\n}",
          "refusal": null,
          "annotations": []
        },
        "logprobs": null,
        "finish_reason": "stop"
      }
    ],
    "usage": {
      "prompt_tokens": 920,
      "completion_tokens": 58,
      "total_tokens": 978
    }
  }"#, 200, EMPTY);

    nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(nl_search_op.ok(), "{}", nl_search_op.error());
    assert_eq!(
        req_params["filter_by"],
        "engine_hp:>=300 && make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(req_params["sort_by"], "msrp:desc");
    assert_eq!(req_params["q"], "test");
    assert_eq!(req_params["processed_by_nl_model"], "true");
    assert_eq!(req_params["_llm_generated_params"], r#"["filter_by","q","sort_by"]"#);
    assert_eq!(
        req_params["_original_llm_filter_by"],
        "make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(
        req_params["llm_generated_filter_by"],
        "make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
}

#[test]
fn AugmentNLQueryFailureInvalidModel() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "price", "type": "int32"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("Find expensive laptops").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());

    let mut nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(!nl_search_op.ok());
    assert_eq!(nl_search_op.error(), "Error getting natural language search model: Model not found");
    assert_eq!(req_params["_nl_processing_failed"], "true");
}

#[test]
fn AugmentNLQueryFailureInvalidCollection() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful validation for model creation
    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Hello!"
        },
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("Find expensive laptops").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());

    let mut model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "YOUR_OPENAI_API_KEY",
    "max_bytes": 1024,
    "temperature": 0.0
  }"#,
    );
    let mut model_id = ("default").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(result.ok(), "{}", result.error());

    let mut nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(!nl_search_op.ok());
    assert_eq!(nl_search_op.error(), "Error generating schema prompt: Collection not found");
    assert_eq!(req_params["_nl_processing_failed"], "true");
}

#[test]
fn AugmentNLQueryFailureInvalidResponse() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful validation for model creation
    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Hello!"
        },
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    // Mock invalid response for the actual query
    nlsm(&env).add_mock_response("", 200, EMPTY);

    let mut titles_schema = parse(
        r#"{
    "name": "titles",
    "fields": [
      {"name": "title", "type": "string"},
      {"name": "price", "type": "int32"},
      {"name": "category", "type": "string", "facet": true},
      {"name": "tags", "type": "string[]", "facet": true}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(titles_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("Find expensive laptops").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());

    let mut model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "YOUR_OPENAI_API_KEY",
    "max_bytes": 1024,
    "temperature": 0.0
  }"#,
    );
    let mut model_id = ("default").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(result.ok(), "{}", result.error());

    let mut nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(!nl_search_op.ok());
    assert_eq!(
        nl_search_op.error(),
        "Error generating search parameters: Failed to parse OpenAI response: Invalid JSON"
    );
    assert_eq!(req_params["_nl_processing_failed"], "true");
    assert_eq!(
        req_params["error"],
        "Error generating search parameters: Failed to parse OpenAI response: Invalid JSON"
    );

    nlsm(&env).add_mock_response("", 400, EMPTY);
    nl_search_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(!nl_search_op.ok());
    assert_eq!(nl_search_op.error(), "Error generating search parameters: Failed to get response from OpenAI: 400");
    assert_eq!(req_params["_nl_processing_failed"], "true");
    assert_eq!(req_params["error"], "Error generating search parameters: Failed to get response from OpenAI: 400");
}

#[test]
fn AddNLQueryDataToResultsSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("Find expensive laptops").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());
    req_params.insert(("filter_by").to_string(), ("engine_hp:>=300 && make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014").into());
    req_params.insert(("sort_by").to_string(), ("msrp:desc").into());
    req_params.insert(("q").to_string(), ("test").into());
    req_params.insert(("processed_by_nl_model").to_string(), ("true").into());
    req_params.insert(("_llm_generated_params").to_string(), (r#"["filter_by","q","sort_by"]"#).into());
    req_params.insert(("_original_llm_filter_by").to_string(), ("make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014").into());
    req_params.insert(("_original_nl_query").to_string(), ("Find expensive laptops").into());
    req_params.insert(("llm_generated_filter_by").to_string(), ("make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014").into());

    let mut results_json = json!({});
    nlm(&env).add_nl_query_data_to_results(&mut results_json, &req_params, 1);
    assert_eq!(
        results_json["parsed_nl_query"]["augmented_params"]["filter_by"],
        "engine_hp:>=300 && make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(results_json["parsed_nl_query"]["augmented_params"]["sort_by"], "msrp:desc");
    assert_eq!(results_json["parsed_nl_query"]["augmented_params"]["q"], "test");

    assert_eq!(
        results_json["parsed_nl_query"]["generated_params"]["filter_by"],
        "make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(results_json["parsed_nl_query"]["generated_params"]["sort_by"], "msrp:desc");
    assert_eq!(results_json["parsed_nl_query"]["generated_params"]["q"], "test");

    assert_eq!(results_json["parsed_nl_query"]["parse_time_ms"], 1);
}

#[test]
fn AddNLQueryDataToResultsFailure() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("Find expensive laptops").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());
    req_params.insert(("filter_by").to_string(), ("engine_hp:>=300").into());
    req_params.insert(("sort_by").to_string(), ("").into());
    req_params.insert(("error").to_string(), ("Error generating schema prompt: Collection not found").into());
    req_params.insert(("_nl_processing_failed").to_string(), ("true").into());
    req_params.insert(("_fallback_q_used").to_string(), ("true").into());
    let mut results_json = json!({});
    nlm(&env).add_nl_query_data_to_results(&mut results_json, &req_params, 1);
    assert_eq!(results_json["parsed_nl_query"]["augmented_params"]["filter_by"], "engine_hp:>=300");
    assert_eq!(results_json["parsed_nl_query"]["augmented_params"]["q"], "Find expensive laptops");

    assert_eq!(results_json["parsed_nl_query"]["parse_time_ms"], 1);

    assert_eq!(results_json["parsed_nl_query"]["error"], "Error generating schema prompt: Collection not found");
    assert_eq!(results_json["parsed_nl_query"]["generated_params"], json!({}));
}

#[test]
fn ExcludeParsedNLQuery() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("nl_query").to_string(), ("true").into());
    req_params.insert(("q").to_string(), ("Find expensive laptops").into());
    req_params.insert(("collection").to_string(), ("titles").into());
    req_params.insert(("query_by").to_string(), ("title").into());
    req_params.insert(("filter_by").to_string(), ("engine_hp:>=300").into());
    req_params.insert(("sort_by").to_string(), ("").into());
    req_params.insert(("error").to_string(), ("Error generating schema prompt: Collection not found").into());
    req_params.insert(("_nl_processing_failed").to_string(), ("true").into());
    req_params.insert(("_fallback_q_used").to_string(), ("true").into());
    req_params.insert(("exclude_fields").to_string(), ("parsed_nl_query,found").into());
    let mut results_json = json!({});
    nlm(&env).add_nl_query_data_to_results(&mut results_json, &req_params, 1);
    assert_eq!(results_json.contains("parsed_nl_query"), false);
    req_params.insert(("exclude_fields").to_string(), ("parsed_nl_query").into());
    results_json.clear();
    nlm(&env).add_nl_query_data_to_results(&mut results_json, &req_params, 1);
    assert_eq!(results_json.contains("parsed_nl_query"), false);
}

#[test]
fn AddGoogleModelSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful Google Gemini validation
    nlsm(&env).add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "Hello from Gemini!"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP"
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
      "model_name": "google/gemini-2.5-flash",
      "api_key": "YOUR_GOOGLE_API_KEY",
      "max_bytes": 1024,
      "temperature": 0.0
    }"#,
    );
    let mut model_id = ("test_google_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "");
    assert!(result.ok(), "{}", result.error());
}

#[test]
fn AddGoogleModelWithOptionalParams() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful Google Gemini validation
    nlsm(&env).add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "Hello from Gemini Pro!"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP"
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
      "model_name": "google/gemini-2.5-pro",
      "api_key": "YOUR_GOOGLE_API_KEY",
      "max_bytes": 2048,
      "temperature": 0.7,
      "top_p": 0.95,
      "top_k": 40,
      "stop_sequences": ["END", "STOP"],
      "api_version": "v1",
      "system_prompt": "You are a helpful assistant"
    }"#,
    );
    let mut model_id = ("test_google_model_advanced").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "");
    assert!(result.ok(), "{}", result.error());
}

#[test]
fn GoogleModelValidationFailures() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Test missing API key
    let mut model_config = parse(
        r#"{
      "model_name": "google/gemini-2.5-flash",
      "max_bytes": 1024
    }"#,
    );
    let mut model_id = ("test_google_invalid").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `api_key` is missing or is not a non-empty string.");
    assert!(!result.ok());

    // Test invalid temperature
    model_config = parse(
        r#"{
      "model_name": "google/gemini-2.5-flash",
      "api_key": "YOUR_GOOGLE_API_KEY",
      "max_bytes": 1024,
      "temperature": 3.0
    }"#,
    );
    result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `temperature` must be a number between 0 and 2.");
    assert!(!result.ok());

    // Test invalid top_p
    model_config = parse(
        r#"{
      "model_name": "google/gemini-2.5-flash",
      "api_key": "YOUR_GOOGLE_API_KEY",
      "max_bytes": 1024,
      "top_p": 1.5
    }"#,
    );
    result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `top_p` must be a number between 0 and 1.");
    assert!(!result.ok());

    // Test invalid top_k
    model_config = parse(
        r#"{
      "model_name": "google/gemini-2.5-flash",
      "api_key": "YOUR_GOOGLE_API_KEY",
      "max_bytes": 1024,
      "top_k": -5
    }"#,
    );
    result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `top_k` must be a non-negative integer.");
    assert!(!result.ok());

    // Test invalid stop_sequences
    model_config = parse(
        r#"{
      "model_name": "google/gemini-2.5-flash",
      "api_key": "YOUR_GOOGLE_API_KEY",
      "max_bytes": 1024,
      "stop_sequences": "not an array"
    }"#,
    );
    result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `stop_sequences` must be an array of strings.");
    assert!(!result.ok());
}

#[test]
fn AddGCPModelSuccess() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful GCP Vertex AI validation
    nlsm(&env).add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "Hello from Vertex AI!"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP"
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
      "model_name": "gcp/gemini-2.5-flash",
      "project_id": "my-gcp-project",
      "access_token": "initial-access-token",
      "refresh_token": "refresh-token",
      "client_id": "client-id",
      "client_secret": "client-secret",
      "max_bytes": 1024,
      "temperature": 0.0
    }"#,
    );
    let mut model_id = ("test_gcp_model_id").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "");
    assert!(result.ok(), "{}", result.error());
}

#[test]
fn AddGCPModelWithOptionalParams() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Mock successful GCP Vertex AI validation
    nlsm(&env).add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "Hello from Vertex AI Pro!"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP"
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
      "model_name": "gcp/gemini-2.5-pro",
      "project_id": "my-gcp-project",
      "access_token": "initial-access-token",
      "refresh_token": "refresh-token",
      "client_id": "client-id",
      "client_secret": "client-secret",
      "max_bytes": 2048,
      "region": "europe-west1",
      "temperature": 0.7,
      "top_p": 0.95,
      "top_k": 40,
      "max_output_tokens": 4096,
      "system_prompt": "You are a helpful search assistant"
    }"#,
    );
    let mut model_id = ("test_gcp_model_advanced").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "");
    assert!(result.ok(), "{}", result.error());
}

#[test]
fn GCPModelValidationFailures() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    // Test missing project_id
    let mut model_config = parse(
        r#"{
      "model_name": "gcp/gemini-2.5-flash",
      "access_token": "token",
      "refresh_token": "refresh",
      "client_id": "id",
      "client_secret": "secret",
      "max_bytes": 1024
    }"#,
    );
    let mut model_id = ("test_gcp_invalid").to_string();
    let mut result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `project_id` is missing or is not a non-empty string.");
    assert!(!result.ok());

    // Test missing access_token
    model_config = parse(
        r#"{
      "model_name": "gcp/gemini-2.5-flash",
      "project_id": "my-project",
      "refresh_token": "refresh",
      "client_id": "id",
      "client_secret": "secret",
      "max_bytes": 1024
    }"#,
    );
    result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `access_token` is missing or is not a non-empty string.");
    assert!(!result.ok());

    // Test invalid temperature
    model_config = parse(
        r#"{
      "model_name": "gcp/gemini-2.5-flash",
      "project_id": "my-project",
      "access_token": "token",
      "refresh_token": "refresh",
      "client_id": "id",
      "client_secret": "secret",
      "max_bytes": 1024,
      "temperature": 3.0
    }"#,
    );
    result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `temperature` must be a number between 0 and 2.");
    assert!(!result.ok());

    // Test invalid max_output_tokens
    model_config = parse(
        r#"{
      "model_name": "gcp/gemini-2.5-flash",
      "project_id": "my-project",
      "access_token": "token",
      "refresh_token": "refresh",
      "client_id": "id",
      "client_secret": "secret",
      "max_bytes": 1024,
      "max_output_tokens": -100
    }"#,
    );
    result = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert_eq!(result.error(), "Property `max_output_tokens` must be a positive integer.");
    assert!(!result.ok());
}

#[test]
fn GetNLQueryParamsFromPreset() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    nlsm(&env).add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Hello! How can I help you today?"
        },
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    nlsm(&env).add_mock_response(r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "{\n  \"q\": \"test\",\n  \"filter_by\": \"make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014\",\n  \"sort_by\": \"msrp:desc\"\n}",
          "refusal": null,
          "annotations": []
        },
        "logprobs": null,
        "finish_reason": "stop"
      }
    ],
    "usage": {
      "prompt_tokens": 920,
      "completion_tokens": 58,
      "total_tokens": 978,
      "prompt_tokens_details": {
        "cached_tokens": 0,
        "audio_tokens": 0
      },
      "completion_tokens_details": {
        "reasoning_tokens": 0,
        "audio_tokens": 0,
        "accepted_prediction_tokens": 0,
        "rejected_prediction_tokens": 0
      }
    }
  }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "YOUR_OPENAI_API_KEY",
    "max_bytes": 1024,
    "temperature": 0.0
  }"#,
    );
    let mut model_id = ("test_model_id").to_string();
    let mut add_model_op = nlm(&env).add_model(&mut model_config, &model_id, false);
    assert!(add_model_op.ok(), "{}", add_model_op.error());

    let mut collection_schema = parse(
        r#"{
    "name": "companies",
    "fields": [
      {"name": "name", "type": "string"},
      {"name": "industry", "type": "string", "facet": true},
      {"name": "location", "type": "string", "facet": true},
      {"name": "employee_count", "type": "int32"}
    ]
  }"#,
    );

    let mut coll_create_op = env.create_collection_json(collection_schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    // the preset API stores the search params object itself, without a `value` wrapper
    let mut preset_value = parse(
        r#"{
    "nl_model_id": "test_model_id",
    "nl_query": true
  }"#,
    );

    let mut preset_op = env.upsert_preset("companies-search-preset", preset_value);
    assert!(preset_op.ok(), "{}", preset_op.error());

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("preset").to_string(), ("companies-search-preset").into());
    req_params.insert(("q").to_string(), ("test query").into());
    req_params.insert(("collection").to_string(), ("companies").into());

    let mut process_op = nlm(&env).process_nl_query_and_augment_params(&mut req_params);
    assert!(process_op.ok(), "{}", process_op.error());

    assert_eq!(req_params["nl_query"], "true");
    assert_eq!(req_params["q"], "test");
    assert_eq!(req_params["nl_model_id"], model_id);
}

#[test]
fn FilterOnlyQueryHighlightsOriginalText() {
    let env = Env::new();
    setup(&env);
    add_valid_model_mock_response(&env);
    let mut config = create_valid_model_config();
    assert!(nlm(&env).add_model(&mut config, "default", false).ok());
    let schema = parse(
        r#"{"name": "titles", "enable_nested_fields": true, "fields": [
        {"name": "title", "type": "string"}, {"name": "tags", "type": "string[]"},
        {"name": "details", "type": "object"}, {"name": "points", "type": "int32"}]}"#,
    );
    let create_op = env.create_collection_json(schema);
    assert!(create_op.ok(), "{}", create_op.error());
    let coll = create_op.get();
    assert!(
        coll.add(r#"{"id":"foo", "title":"Foo", "tags":["Foo", "Other"], "details":{"name":"Foo"}, "points":150}"#)
            .ok()
    );
    assert!(coll.add(r#"{"id":"bar", "title":"Bar", "tags":["Bar"], "details":{"name":"Bar"}, "points":120}"#).ok());
    assert!(
        coll.add(r#"{"id":"excluded", "title":"Foo", "tags":["Foo"], "details":{"name":"Foo"}, "points":50}"#).ok()
    );
    for query in ["*", ""] {
        for union_search in [false, true] {
            add_search_params_mock_response(
                &env,
                json!({"q": query, "filter_by": "points:>100", "sort_by": "points:desc"}),
            );
            let mut params = params(&[
                ("collection", "titles"),
                ("query_by", "title"),
                ("nl_query", "true"),
                ("q", "Foo over 100 points"),
                ("highlight_fields", "title,tags,details.name"),
                ("highlight_full_fields", "title,tags,details.name"),
            ]);
            let nl_op = nlm(&env).process_nl_query_and_augment_params(&mut params);
            assert!(nl_op.ok(), "{}", nl_op.error());
            assert_eq!(query, params["q"]);
            assert_eq!("Foo over 100 points", params["_original_nl_query"]);
            let mut results = json!({});
            if union_search {
                let embedded = vec![json!({})];
                let op = env.do_union(&mut params, &embedded, &json!([{"collection": "titles"}]), &mut results, true);
                assert!(op.ok(), "{}", op.error());
            } else {
                let mut response = String::new();
                let op = env.do_search_into(&mut params, &json!(null), &mut response);
                assert!(op.ok(), "{}", op.error());
                results = parse(&response);
                assert_eq!(query, results["request_params"]["q"]);
            }
            assert_eq!(2, results["found"], "{query} {union_search} {results}");
            let hit = &results["hits"][0];
            assert_eq!("foo", hit["document"]["id"]);
            assert_eq!("<mark>Foo</mark>", hit["highlight"]["title"]["snippet"], "{query} {union_search} {hit}");
            assert_eq!("<mark>Foo</mark>", hit["highlight"]["title"]["value"]);
            assert_eq!("<mark>Foo</mark>", hit["highlight"]["tags"][0]["snippet"]);
            assert_eq!("<mark>Foo</mark>", hit["highlight"]["details"]["name"]["snippet"]);
            assert!(!json_empty(&hit["highlights"]));
            assert_eq!("bar", results["hits"][1]["document"]["id"]);
            assert!(json_empty(&results["hits"][1]["highlight"]));
        }
    }
}

#[test]
fn GeneratedQueryControlsRetrievalAndHighlightExpansion() {
    let env = Env::new();
    setup(&env);
    add_valid_model_mock_response(&env);
    let mut config = create_valid_model_config();
    assert!(nlm(&env).add_model(&mut config, "default", false).ok());
    let create_op = env.create_collection_json(parse(
        r#"{"name":"titles", "fields":[{"name":"title", "type":"string"}, {"name":"points", "type":"int32"}]}"#,
    ));
    assert!(create_op.ok(), "{}", create_op.error());
    let coll = create_op.get();
    assert!(coll.add(r#"{"id":"foo", "title":"Foo", "points":150}"#).ok());
    assert!(coll.add(r#"{"id":"barrel", "title":"Barrel Foo", "points":120}"#).ok());
    for (q, snippet) in
        [("bar", "<mark>Bar</mark>rel <mark>Foo</mark>"), ("barrelx", "<mark>Barrel</mark> <mark>Foo</mark>")]
    {
        add_search_params_mock_response(&env, json!({"q": q, "filter_by": "points:>100"}));
        let mut params = params(&[
            ("collection", "titles"),
            ("query_by", "title"),
            ("nl_query", "true"),
            ("q", "Foo over 100 points"),
            ("drop_tokens_threshold", "0"),
        ]);
        let nl_op = nlm(&env).process_nl_query_and_augment_params(&mut params);
        assert!(nl_op.ok(), "{}", nl_op.error());
        // A stale raw_query parameter must never override the generated query.
        let original = params["_original_nl_query"].clone();
        params.insert("raw_query".into(), original);
        let mut response = String::new();
        let op = env.do_search_into(&mut params, &json!(null), &mut response);
        assert!(op.ok(), "{}", op.error());
        let results = parse(&response);
        assert_eq!(1, results["found"], "{q}");
        assert_eq!("barrel", results["hits"][0]["document"]["id"]);
        assert_eq!(snippet, results["hits"][0]["highlight"]["title"]["snippet"], "{q}");
        assert_eq!(snippet, results["hits"][0]["highlights"][0]["snippet"], "{q}");
        assert_eq!(q, results["request_params"]["q"]);
    }
}

#[test]
fn WildcardGeneratedQueryReturnsFilteredBooks() {
    let env = Env::new();
    setup(&env);
    add_valid_model_mock_response(&env);
    let mut config = create_valid_model_config();
    assert!(nlm(&env).add_model(&mut config, "default", false).ok());
    let create_op = env.create_collection_json(parse(r#"{"name":"books", "fields":[{"name":"title", "type":"string"}, {"name":"category", "type":"string", "facet":true}]}"#));
    assert!(create_op.ok(), "{}", create_op.error());
    let coll = create_op.get();
    assert!(coll.add(r#"{"title":"Dune", "category":"fiction"}"#).ok());
    assert!(coll.add(r#"{"title":"Foundation", "category":"fiction"}"#).ok());
    assert!(coll.add(r#"{"title":"A Brief History of Time", "category":"non-fiction"}"#).ok());
    add_search_params_mock_response(&env, json!({"q": "*", "filter_by": "category:[`fiction`]"}));
    let mut params = params(&[
        ("collection", "books"),
        ("query_by", "title"),
        ("nl_query", "true"),
        ("q", "show me fiction books please"),
    ]);
    assert!(nlm(&env).process_nl_query_and_augment_params(&mut params).ok());
    let mut response = String::new();
    assert!(env.do_search_into(&mut params, &json!(null), &mut response).ok());
    let results = parse(&response);
    assert_eq!(2, results["found"]);
    assert_eq!("*", results["request_params"]["q"]);
    for hit in results["hits"].as_array().into_iter().flatten() {
        assert_eq!("fiction", hit["document"]["category"]);
        assert!(json_empty(&hit["highlight"]));
        assert!(json_empty(&hit["highlights"]));
    }
}

#[test]
fn InitLoadsStoredModelsWithoutApiCall() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut openai_model = parse(
        r#"{
      "id": "openai_model",
      "model_name": "openai/gpt-6-luna",
      "api_key": "sk-test",
      "max_bytes": 1024
    }"#,
    );
    assert!(store.insert("$NLSP_openai_model", openai_model.dump()));

    let mut azure_model = parse(
        r#"{
      "id": "azure_model",
      "model_name": "azure/gpt-41-mini",
      "api_key": "test-azure-key",
      "url": "https://test.openai.azure.com/openai/deployments/gpt-41-mini/chat/completions?api-version=2024-02-15-preview",
      "max_bytes": 1024,
      "temperature": 0.4
    }"#,
    );
    assert!(store.insert("$NLSP_azure_model", azure_model.dump()));

    let mut vllm_model = parse(
        r#"{
      "id": "vllm_model",
      "model_name": "vllm/qwen2.5-7b",
      "api_url": "http://localhost:8000/v1/chat/completions",
      "max_bytes": 1024
    }"#,
    );
    assert!(store.insert("$NLSP_vllm_model", vllm_model.dump()));

    let mut cloudflare_model = parse(
        r#"{
      "id": "cloudflare_model",
      "model_name": "cloudflare/@cf/meta/llama-2-7b-chat-int8",
      "api_key": "cf-test",
      "account_id": "test-account",
      "max_bytes": 1024
    }"#,
    );
    assert!(store.insert("$NLSP_cloudflare_model", cloudflare_model.dump()));

    let mut google_model = parse(
        r#"{
      "id": "google_model",
      "model_name": "google/gemini-2.5-flash",
      "api_key": "google-test",
      "max_bytes": 1024
    }"#,
    );
    assert!(store.insert("$NLSP_google_model", google_model.dump()));

    let mut gcp_model = parse(
        r#"{
      "id": "gcp_model",
      "model_name": "gcp/gemini-2.5-flash",
      "project_id": "test-project",
      "access_token": "test-access-token",
      "refresh_token": "test-refresh-token",
      "client_id": "test-client-id",
      "client_secret": "test-client-secret",
      "max_bytes": 1024
    }"#,
    );
    assert!(store.insert("$NLSP_gcp_model", gcp_model.dump()));

    let mut gcp_sa_model = parse(
        r#"{
      "id": "gcp_sa_model",
      "model_name": "gcp/gemini-2.5-flash",
      "project_id": "test-project",
      "service_account": {"client_email": "sa@test-project.iam.gserviceaccount.com"},
      "max_bytes": 1024
    }"#,
    );
    gcp_sa_model["service_account"]["private_key"] = json!(generate_rsa_private_key_pem());
    assert!(!gcp_sa_model["service_account"]["private_key"].s().empty());
    assert!(store.insert("$NLSP_gcp_sa_model", gcp_sa_model.dump()));

    nlm(&env).dispose();
    nlsm(&env).clear_mock_responses();
    nlsm(&env).add_mock_response(
        r#"{
      "error": {"message": "Incorrect API key provided.", "type": "invalid_request_error", "code": "invalid_api_key"}
    }"#,
        401,
        EMPTY,
    );
    nlsm(&env).enable_request_capture();

    let mut init_result = nlm(&env).init(store);
    assert!(init_result.ok(), "{}", init_result.error());
    assert_eq!(init_result.get(), 7);
    assert_eq!(nlsm(&env).get_num_captured_requests(), 0);
    assert!(nlm(&env).get_model("openai_model").ok());
    assert!(nlm(&env).get_model("azure_model").ok());
    assert!(nlm(&env).get_model("vllm_model").ok());
    assert!(nlm(&env).get_model("cloudflare_model").ok());
    assert!(nlm(&env).get_model("google_model").ok());
    assert!(nlm(&env).get_model("gcp_model").ok());
    assert!(nlm(&env).get_model("gcp_sa_model").ok());

    let mut new_model = parse(
        r#"{
      "model_name": "openai/gpt-6-luna",
      "api_key": "sk-test",
      "max_bytes": 1024
    }"#,
    );
    let mut add_result = nlm(&env).add_model(&mut new_model, "new_model", true);
    assert!(!add_result.ok());
    assert_eq!(add_result.error(), "OpenAI API error: Incorrect API key provided.");
    assert_eq!(nlsm(&env).get_num_captured_requests(), 1);
    assert!(!nlm(&env).get_model("new_model").ok());

    nlsm(&env).disable_request_capture();
}

#[test]
fn InitSkipsStoredModelWithInvalidConfig() {
    let env = Env::new();
    setup(&env);
    let store = TestStore(&env);

    let mut valid_model = parse(
        r#"{
      "id": "valid_model",
      "model_name": "openai/gpt-4.1",
      "api_key": "sk-test",
      "max_bytes": 1024
    }"#,
    );
    assert!(store.insert("$NLSP_valid_model", valid_model.dump()));

    let mut missing_url_model = parse(
        r#"{
      "id": "missing_url_model",
      "model_name": "azure/gpt-41-mini",
      "api_key": "test-azure-key",
      "max_bytes": 1024
    }"#,
    );
    assert!(store.insert("$NLSP_missing_url_model", missing_url_model.dump()));

    let mut bad_temperature_model = parse(
        r#"{
      "id": "bad_temperature_model",
      "model_name": "openai/gpt-4.1",
      "api_key": "sk-test",
      "max_bytes": 1024,
      "temperature": 3
    }"#,
    );
    assert!(store.insert("$NLSP_bad_temperature_model", bad_temperature_model.dump()));

    let mut bad_private_key_model = parse(
        r#"{
      "id": "bad_private_key_model",
      "model_name": "gcp/gemini-2.5-flash",
      "project_id": "test-project",
      "service_account": {"client_email": "sa@test-project.iam.gserviceaccount.com", "private_key": "test-private-key"},
      "max_bytes": 1024
    }"#,
    );
    assert!(store.insert("$NLSP_bad_private_key_model", bad_private_key_model.dump()));

    nlm(&env).dispose();
    nlsm(&env).clear_mock_responses();
    nlsm(&env).enable_request_capture();

    let mut init_result = nlm(&env).init(store);
    assert!(init_result.ok(), "{}", init_result.error());
    assert_eq!(init_result.get(), 1);
    assert_eq!(nlsm(&env).get_num_captured_requests(), 0);
    assert!(nlm(&env).get_model("valid_model").ok());
    assert_eq!(nlm(&env).get_model("missing_url_model").code(), 404);
    assert_eq!(nlm(&env).get_model("bad_temperature_model").code(), 404);
    assert_eq!(nlm(&env).get_model("bad_private_key_model").code(), 404);

    nlsm(&env).disable_request_capture();
}
