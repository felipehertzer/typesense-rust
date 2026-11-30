//! v31 `test/natural_language_search_model_test.cpp`, ported (see `src/lib.rs`).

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
        self.as_object()
            .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect())
            .unwrap_or_default()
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

#[test]
fn GenerateSearchParamsOpenAISuccess() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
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

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-3.5-turbo",
        "api_key": "sk-test",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(
        params["filter_by"],
        "make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(params["q"], "test");
    assert_eq!(params["sort_by"], "msrp:desc");
}

#[test]
fn GenerateSearchParamsOpenAIRegexJSONSuccess() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Here is the search params that you should use requested in SQL type:\n{\n  \"q\": \"test\",\n  \"filter_by\": \"make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014\",\n  \"sort_by\": \"msrp:desc\"\n}",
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

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "sk-test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(
        params["filter_by"],
        "make:[Honda,BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(params["q"], "test");
    assert_eq!(params["sort_by"], "msrp:desc");
}

#[test]
fn GenerateSearchParamsOpenAIFailure() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response("No response", 400, EMPTY);

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "sk-test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Failed to get response from OpenAI: 400");
}

#[test]
fn GenerateSearchParamsOpenAIInvalidJSON() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response("Invalid JSON", 200, EMPTY);

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "sk-test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Failed to parse OpenAI response: Invalid JSON");
}

#[test]
fn GenerateSearchParamsOpenAIInvalidResponse() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-3.5-turbo",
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
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "sk-test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "No valid response from OpenAI");
}

#[test]
fn GenerateSearchParamsOpenAIInvalidContentResponse() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-3.5-turbo",
      "choices": [
        {
          "index": 0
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
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "sk-test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "No valid response content from OpenAI");
}

#[test]
fn GenerateSearchParamsCloudflareSuccess() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
      "result": {
        "response": "To extract the relevant SQL-like query parameters from the user's search query, let's analyze the given information:\n\n- The make can be Honda or BMW.\n- The engine_hp should be at least 200.\n- The driven_wheels should be rear wheel drive.\n- The price range (msrp) is from 20K to 50K.\n- The year should be newer than 2014.\n\nBased on the provided database schema and the Typesense Query Syntax, here's how we can map the user's search query:\n\n### Query Parameters:\n\n- **Make**: Honda or BMW\n- **Engine HP**: at least 200\n- **Driven Wheels**: rear-wheel drive\n- **Price Range (MSRP)**: 20K to 50K\n- **Year**: newer than 2014\n\n### Typesense Query:\n\n```json\n{\n  \"q\": \"test\",\n  \"filter_by\": \"make:[Honda, BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014\",\n  \"sort_by\": \"\"\n}\n```\n\n### Explanation:\n\n- **Make**: We use `make:[Honda, BMW]` to filter by Honda or BMW.\n- **Engine HP**: We use `engine_hp:>=200` to filter by at least 200hp.\n- **Driven Wheels**: We use `driven_wheels:rear wheel drive` to filter by rear-wheel drive.\n- **Price Range (MSRP)**: We assume `20K` and `50K` are in dollars and map them to `msrp:[20000..50000]`.\n- **Year**: We use `year:>2014` to filter by cars newer than 2014.\n\nSince there are no specific sorting criteria mentioned in the query, we leave `sort_by` empty. The query string `q` is also left empty as the user's query can be adequately represented using `filter_by`. \n\nThis query will return results that match the specified criteria.",
        "tool_calls": [],
        "usage": {
          "prompt_tokens": 912,
          "completion_tokens": 415,
          "total_tokens": 1327
        }
      },
      "success": true,
      "errors": [],
      "messages": []
    }"#, 200, EMPTY);

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "cloudflare/@cf/meta/llama-4-scout-17b-16e-instruct",
        "api_key": "sk-test",
        "account_id": "test",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(
        params["filter_by"],
        "make:[Honda, BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014"
    );
    assert_eq!(params["q"], "test");
}

#[test]
fn GenerateSearchParamsCloudflareResponseFailure() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response("No response", 200, EMPTY);

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "cloudflare/@cf/meta/llama-4-scout-17b-16e-instruct",
        "api_key": "sk-test",
        "account_id": "test",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Cloudflare API response JSON parse error: Invalid JSON");
}

#[test]
fn GenerateSearchParamsCloudflareInvalidResponse() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
    "result": {
      "response1": "To extract the relevant SQL-like query parameters from the user's search query, let's analyze the given information:\n\n- The make can be Honda or BMW.\n- The engine_hp should be at least 200.\n- The driven_wheels should be rear wheel drive.\n- The price range (msrp) is from 20K to 50K.\n- The year should be newer than 2014.\n\nBased on the provided database schema and the Typesense Query Syntax, here's how we can map the user's search query:\n\n### Query Parameters:\n\n- **Make**: Honda or BMW\n- **Engine HP**: at least 200\n- **Driven Wheels**: rear-wheel drive\n- **Price Range (MSRP)**: 20K to 50K\n- **Year**: newer than 2014\n\n### Typesense Query:\n\n```json\n{\n  \"q\": \"test\",\n  \"filter_by\": \"make:[Honda, BMW] && engine_hp:>=200 && driven_wheels:`rear wheel drive` && msrp:[20000..50000] && year:>2014\",\n  \"sort_by\": \"\"\n}\n```\n\n### Explanation:\n\n- **Make**: We use `make:[Honda, BMW]` to filter by Honda or BMW.\n- **Engine HP**: We use `engine_hp:>=200` to filter by at least 200hp.\n- **Driven Wheels**: We use `driven_wheels:rear wheel drive` to filter by rear-wheel drive.\n- **Price Range (MSRP)**: We assume `20K` and `50K` are in dollars and map them to `msrp:[20000..50000]`.\n- **Year**: We use `year:>2014` to filter by cars newer than 2014.\n\nSince there are no specific sorting criteria mentioned in the query, we leave `sort_by` empty. The query string `q` is also left empty as the user's query can be adequately represented using `filter_by`. \n\nThis query will return results that match the specified criteria.",
      "tool_calls": [],
      "usage": {
        "prompt_tokens": 912,
        "completion_tokens": 415,
        "total_tokens": 1327
      }
    },
    "success": true,
    "errors": [],
    "messages": []
  }"#, 200, EMPTY);

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "cloudflare/@cf/meta/llama-4-scout-17b-16e-instruct",
      "api_key": "sk-test",
      "account_id": "test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Invalid format from Cloudflare API");
}

#[test]
fn GenerateSearchParamsCloudflareFailure() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response("No response", 400, EMPTY);

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "cloudflare/@cf/meta/llama-4-scout-17b-16e-instruct",
      "api_key": "sk-test",
      "account_id": "test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Cloudflare API error: HTTP 400");
}

#[test]
fn GenerateSearchParamsJSONFailure() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Here is the search params that you should use requested in SQL type:",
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
  }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "sk-test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Could not extract search parameters");
}

#[test]
fn GenerateSearchParamsRegexJSONFailure() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "gpt-3.5-turbo",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Here is the search params that you should use requested in SQL type: { \"q\": \"test\", }",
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
  }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, ...").to_string();
    let mut model_config = parse(
        r#"{
      "model_name": "openai/gpt-3.5-turbo",
      "api_key": "sk-test",
      "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Regex JSON parse failed on content");
}

#[test]
fn ValidateModelSuccess() {
    let env = Env::new();
    let nlsm = setup();

    // Mock successful OpenAI validation
    nlsm.add_mock_response(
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
    "api_key": "sk-test",
    "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Mock successful Cloudflare validation
    nlsm.add_mock_response(
        r#"{
    "result": {
      "response": "Hello from Cloudflare!"
    },
    "success": true
  }"#,
        200,
        EMPTY,
    );

    model_config = parse(
        r#"{
    "model_name": "cloudflare/@cf/meta/llama-2-7b-chat-int8",
    "api_key": "YOUR_CLOUDFLARE_API_KEY",
    "account_id": "YOUR_CLOUDFLARE_ACCOUNT_ID",
    "max_bytes": 16000
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Mock successful vLLM validation
    nlsm.add_mock_response(
        r#"{
    "object": "chat.completion",
    "model": "mistral-7b-instruct",
    "choices": [
      {
        "index": 0,
        "message": {
          "role": "assistant",
          "content": "Hello from vLLM!"
        },
        "finish_reason": "stop"
      }
    ]
  }"#,
        200,
        EMPTY,
    );

    model_config = parse(
        r#"{
    "model_name": "vllm/mistral-7b-instruct",
    "api_url": "http://your-vllm-server:8000/generate",
    "max_bytes": 16000,
    "temperature": 0.0
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());
}

#[test]
fn ValidateModelFailure() {
    let env = Env::new();
    let nlsm = setup();

    let mut model_config = parse(
        r#"{
    "api_key": "sk-test",
    "max_bytes": 1024
  }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `model_name` is not provided or not a string.");

    model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "max_bytes": 1024
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `api_key` is missing or is not a non-empty string.");

    model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "sk-test",
    "max_bytes": -1
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `max_bytes` is not provided or not a positive integer.");

    model_config = parse(
        r#"{
    "model_name": "openai/gpt-3.5-turbo",
    "api_key": "sk-test",
    "max_bytes": 1024,
    "temperature": -1.0
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `temperature` must be a number between 0 and 2.");

    model_config = parse(
        r#"{
    "model_name": "cloudflare/@cf/meta/llama-2-7b-chat-int8",
    "api_key": "YOUR_CLOUDFLARE_API_KEY",
    "max_bytes": 16000
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `account_id` is missing or is not a non-empty string.");

    model_config = parse(
        r#"{
    "model_name": "cloudflare/@cf/meta/llama-2-7b-chat-int8",
    "account_id": "YOUR_CLOUDFLARE_ACCOUNT_ID",
    "max_bytes": 16000
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `api_key` is missing or is not a non-empty string.");

    model_config = parse(
        r#"{
    "model_name": "cloudflare/@cf/meta/llama-2-7b-chat-int8",
    "api_key": "YOUR_CLOUDFLARE_API_KEY",
    "account_id": "YOUR_CLOUDFLARE_ACCOUNT_ID"
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `max_bytes` is not provided or not a positive integer.");

    model_config = parse(
        r#"{
    "model_name": "vllm/mistral-7b-instruct",
    "max_bytes": 16000,
    "temperature": 0.0
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `api_url` is missing or is not a non-empty string.");

    model_config = parse(
        r#"{
    "model_name": "vllm/mistral-7b-instruct",
    "api_url": "http://your-vllm-server:8000/generate",
    "temperature": -1.0,
    "max_bytes": 16000
  }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `temperature` must be a number between 0 and 2.");
}

#[test]
fn GenerateSearchParamsGoogleSuccess() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "{\n  \"q\": \"laptops\",\n  \"filter_by\": \"price:>1000\",\n  \"sort_by\": \"price:desc\"\n}"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP",
          "index": 0
        }
      ],
      "promptFeedback": {
      }
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, category...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "google/gemini-2.5-flash",
        "api_key": "test-api-key",
        "max_bytes": 1024,
        "temperature": 0.0
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(params["q"], "laptops");
    assert_eq!(params["filter_by"], "price:>1000");
    assert_eq!(params["sort_by"], "price:desc");
}

#[test]
fn GenerateSearchParamsGoogleRequestBody() {
    let env = Env::new();
    let nlsm = setup();

    // Test that Google API request is properly constructed
    nlsm.add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "{\n  \"q\": \"test\",\n  \"filter_by\": \"\",\n  \"sort_by\": \"\"\n}"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP",
          "index": 0
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find products").to_string();
    let mut collection_schema_prompt = ("Schema information").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "google/gemini-2.5-flash",
        "api_key": "test-api-key",
        "max_bytes": 1024,
        "temperature": 0.5,
        "top_p": 0.9,
        "top_k": 30,
        "stop_sequences": ["STOP", "END"],
        "api_version": "v1beta",
        "system_prompt": "Custom instructions"
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify URL construction
    let mut url = (nlsm.get_last_request_url()).to_string();
    assert_eq!(
        url,
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key=test-api-key"
    );

    // Verify request body
    let mut request_body_str = (nlsm.get_last_request_body()).to_string();
    let mut request_body = parse(&request_body_str);

    // Check system instruction
    assert!(request_body.contains("systemInstruction"));
    assert_eq!(request_body["systemInstruction"]["parts"][0]["text"], "Custom instructions\n\nSchema information");

    // Check generation config
    assert!(request_body.contains("generationConfig"));
    let mut gen_config = request_body["generationConfig"].clone();
    assert_eq!(gen_config["temperature"], 0.5);
    assert_float_eq(gen_config["topP"].f(), 0.9);
    assert_eq!(gen_config["topK"], 30);
    assert_eq!(gen_config["maxOutputTokens"], 1024);
    assert_eq!(gen_config["stopSequences"], parse(&r#"["STOP", "END"]"#));

    // Check contents
    assert!(request_body.contains("contents"));
    assert_eq!(request_body["contents"][0]["parts"][0]["text"], "Find products");

    // Verify headers
    let mut headers = nlsm.get_last_request_headers();
    assert_eq!(headers["Content-Type"], "application/json");
}

#[test]
fn GenerateSearchParamsGoogleWithOptionalParams() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "{\n  \"q\": \"*\",\n  \"filter_by\": \"category:electronics && price:[500..2000]\",\n  \"sort_by\": \"rating:desc\"\n}"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP",
          "index": 0
        }
      ]
    }"#, 200, EMPTY);

    let mut query = ("Best electronics between $500 and $2000").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, category, rating...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "google/gemini-2.5-pro",
        "api_key": "test-api-key",
        "max_bytes": 2048,
        "temperature": 0.7,
        "top_p": 0.95,
        "top_k": 40,
        "stop_sequences": ["END", "STOP"],
        "api_version": "v1",
        "system_prompt": "You are a helpful search assistant"
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(params["q"], "*");
    assert_eq!(params["filter_by"], "category:electronics && price:[500..2000]");
    assert_eq!(params["sort_by"], "rating:desc");
}

#[test]
fn GenerateSearchParamsGoogleFailure() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response("Internal Server Error", 500, EMPTY);

    let mut query = ("Find laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "google/gemini-2.5-flash",
        "api_key": "test-api-key",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Failed to get response from Google Gemini: Google Gemini API error: HTTP 500");
}

#[test]
fn GenerateSearchParamsGoogleInvalidResponse() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "error": {
        "code": 400,
        "message": "Invalid request",
        "status": "INVALID_ARGUMENT"
      }
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "google/gemini-2.5-flash",
        "api_key": "test-api-key",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "No valid candidates in Google Gemini response");
}

#[test]
fn GenerateSearchParamsGCPSuccess() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "{\n  \"q\": \"electronics\",\n  \"filter_by\": \"category:laptops && price:[1000..3000]\",\n  \"sort_by\": \"rating:desc\"\n}"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP",
          "index": 0,
          "safetyRatings": [
            {
              "category": "HARM_CATEGORY_SEXUALLY_EXPLICIT",
              "probability": "NEGLIGIBLE"
            }
          ]
        }
      ],
      "promptFeedback": {
        "safetyRatings": [
          {
            "category": "HARM_CATEGORY_SEXUALLY_EXPLICIT",
            "probability": "NEGLIGIBLE"
          }
        ]
      }
    }"#, 200, EMPTY);

    let mut query = ("Find good laptops between $1000 and $3000").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, category, rating...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "gcp/gemini-2.5-flash",
        "project_id": "test-project",
        "access_token": "test-access-token",
        "refresh_token": "test-refresh-token",
        "client_id": "test-client-id",
        "client_secret": "test-client-secret",
        "max_bytes": 1024,
        "temperature": 0.0
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(params["q"], "electronics");
    assert_eq!(params["filter_by"], "category:laptops && price:[1000..3000]");
    assert_eq!(params["sort_by"], "rating:desc");
}

#[test]
fn GenerateSearchParamsGCPTokenRefresh() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.clear_mock_responses();

    // 1. First API call returns 401
    nlsm.add_mock_response("Unauthorized", 401, EMPTY);

    // 2. Token refresh call returns new token
    nlsm.add_mock_response(
        r#"{
        "access_token": "new-access-token",
        "expires_in": 3600,
        "token_type": "Bearer"
    }"#,
        200,
        EMPTY,
    );

    // 3. Retry API call with new token succeeds
    nlsm.add_mock_response(
        r#"{
        "candidates": [
            {
                "content": {
                    "parts": [
                        {
                            "text": "{\n  \"q\": \"products\",\n  \"filter_by\": \"\",\n  \"sort_by\": \"\"\n}"
                        }
                    ],
                    "role": "model"
                },
                "finishReason": "STOP",
                "index": 0
            }
        ]
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find products").to_string();
    let mut collection_schema_prompt = ("Fields: name, price...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "gcp/gemini-2.5-flash",
        "project_id": "test-project",
        "access_token": "expired-token",
        "refresh_token": "test-refresh-token",
        "client_id": "test-client-id",
        "client_secret": "test-client-secret",
        "max_bytes": 1024
    }"#,
    );

    // This should trigger the full flow: 401 . token refresh . retry
    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(params["q"], "products");

    // Verify all three requests were made
    assert_eq!(nlsm.get_num_captured_requests(), 3);

    // First request: Initial API call that gets 401
    let mut first_request = nlsm.get_captured_request(0);
    assert!(first_request.url.contains("https://us-central1-aiplatform.googleapis.com"));
    assert!(first_request.url.contains("gemini-2.5-flash:generateContent"));
    assert_eq!(first_request.headers["Authorization"], "Bearer expired-token");

    // Second request: Token refresh
    let mut token_request = nlsm.get_captured_request(1);
    assert_eq!(token_request.url, "https://oauth2.googleapis.com/token");
    assert!(token_request.body.contains("grant_type=refresh_token"));
    assert!(token_request.body.contains("refresh_token=test-refresh-token"));
    assert!(token_request.body.contains("client_id=test-client-id"));
    assert!(token_request.body.contains("client_secret=test-client-secret"));

    // Third request: Retry with new token
    let mut retry_request = nlsm.get_captured_request(2);
    assert_eq!(retry_request.url, first_request.url); // Same URL as first request
    assert_eq!(retry_request.body, first_request.body); // Same body as first request
    assert_eq!(retry_request.headers["Authorization"], "Bearer new-access-token"); // New token!
}

#[test]
fn GenerateSearchParamsGCPTokenRefreshFailure() {
    let env = Env::new();
    let nlsm = setup();

    // Test token refresh failure
    nlsm.add_mock_response(
        r#"{
      "error": {
        "message": "The refresh token is invalid"
      }
    }"#,
        400,
        EMPTY,
    );

    let mut token_result =
        nlsm.generate_gcp_access_token("invalid-refresh-token", "test-client-id", "test-client-secret");

    assert!(!token_result.ok());
    assert_eq!(token_result.error(), "GCP OAuth API error: The refresh token is invalid");
}

#[test]
fn GenerateSearchParamsGCPRequestBody() {
    let env = Env::new();
    let nlsm = setup();

    // Test that request body is properly constructed with all parameters
    nlsm.add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "{\n  \"q\": \"test\",\n  \"filter_by\": \"\",\n  \"sort_by\": \"\"\n}"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP",
          "index": 0
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find products").to_string();
    let mut collection_schema_prompt = ("Schema information").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "gcp/gemini-2.5-pro",
        "project_id": "test-project",
        "access_token": "test-token",
        "refresh_token": "refresh-token",
        "client_id": "client-id",
        "client_secret": "client-secret",
        "max_bytes": 2048,
        "temperature": 0.7,
        "top_p": 0.95,
        "top_k": 40,
        "max_output_tokens": 4096
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify request body
    let mut request_body_str = (nlsm.get_last_request_body()).to_string();
    let mut request_body = parse(&request_body_str);

    // Check generation config
    assert!(request_body.contains("generationConfig"));
    let mut gen_config = request_body["generationConfig"].clone();
    assert_float_eq(gen_config["temperature"].f(), 0.7);
    assert_float_eq(gen_config["topP"].f(), 0.95);
    assert_eq!(gen_config["topK"], 40);
    assert_eq!(gen_config["maxOutputTokens"], 4096);

    // Check contents
    assert!(request_body.contains("contents"));
    assert!(request_body["contents"].is_array());
    assert_eq!(request_body["contents"].size(), 1);

    // Verify headers
    let mut headers = nlsm.get_last_request_headers();
    assert_eq!(headers["Authorization"], "Bearer test-token");
    assert_eq!(headers["Content-Type"], "application/json");
}

#[test]
fn ValidateOpenAIModelWithValidAPIKey() {
    let env = Env::new();
    let nlsm = setup();

    // Test successful API key validation
    nlsm.add_mock_response(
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

    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-3.5-turbo",
        "api_key": "sk-test-valid-key",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify validation API call was made
    assert_eq!(nlsm.get_num_captured_requests(), 1);
    let mut url = (nlsm.get_last_request_url()).to_string();
    assert_eq!(url, "https://api.openai.com/v1/chat/completions");

    let mut request_body_str = (nlsm.get_last_request_body()).to_string();
    let mut request_body = parse(&request_body_str);
    assert_eq!(request_body["model"], "gpt-3.5-turbo");
    assert_eq!(request_body["messages"], parse(r#"[{"role":"user","content":"hello"}]"#));
    assert_eq!(request_body["max_completion_tokens"], 10);
    assert!(!request_body.contains("max_tokens"));
    assert_eq!(request_body["temperature"], 0.0);
}

#[test]
fn ValidateOpenAIModelWithInvalidAPIKey() {
    let env = Env::new();
    let nlsm = setup();

    // Test API key validation failure
    nlsm.add_mock_response(r#"{
      "error": {
        "message": "Incorrect API key provided: sk-test-invalid. You can find your API key at https://platform.openai.com/account/api-keys.",
        "type": "invalid_request_error",
        "param": null,
        "code": "invalid_api_key"
      }
    }"#, 401, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-3.5-turbo",
        "api_key": "sk-test-invalid-key",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_ne!(result.error().find("Incorrect API key provided"), None);
}

#[test]
fn ValidateCloudflareModelWithValidCredentials() {
    let env = Env::new();
    let nlsm = setup();

    // Test successful Cloudflare validation
    nlsm.add_mock_response(
        r#"{
      "result": {
        "response": "Hello! I'm here to help."
      },
      "success": true
    }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
        "model_name": "cloudflare/@cf/meta/llama-2-7b-chat-int8",
        "api_key": "valid-cf-key",
        "account_id": "valid-account-id",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify validation API call
    let mut url = (nlsm.get_last_request_url()).to_string();
    assert_eq!(
        url,
        "https://api.cloudflare.com/client/v4/accounts/valid-account-id/ai/run/@cf/meta/llama-2-7b-chat-int8"
    );
}

#[test]
fn ValidateVLLMModelWithAPIUrl() {
    let env = Env::new();
    let nlsm = setup();

    // Test successful vLLM validation
    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "custom-model",
      "choices": [
        {
          "index": 0,
          "message": {
            "role": "assistant",
            "content": "Hello from vLLM!"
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
        "model_name": "vllm/custom-model",
        "api_url": "http://localhost:8000/v1/chat/completions",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify validation API call
    let mut url = (nlsm.get_last_request_url()).to_string();
    assert_eq!(url, "http://localhost:8000/v1/chat/completions");
}

#[test]
fn ValidateGoogleModelWithValidAPIKey() {
    let env = Env::new();
    let nlsm = setup();

    // Test successful Google Gemini validation
    nlsm.add_mock_response(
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
        "model_name": "google/gemini-pro",
        "api_key": "valid-google-api-key",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify validation API call
    let mut url = (nlsm.get_last_request_url()).to_string();
    assert!(url.contains(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-pro:generateContent?key=valid-google-api-key"
    ));
}

#[test]
fn ValidateGCPModelWithTokenRefresh() {
    let env = Env::new();
    let nlsm = setup();

    // Test GCP validation with token refresh
    // First call returns 401
    nlsm.add_mock_response(
        r#"{
      "error": {
        "code": 401,
        "message": "Request had invalid authentication credentials.",
        "status": "UNAUTHENTICATED"
      }
    }"#,
        401,
        EMPTY,
    );

    // Token refresh succeeds
    nlsm.add_mock_response(
        r#"{
      "access_token": "new-access-token",
      "token_type": "Bearer",
      "expires_in": 3600
    }"#,
        200,
        EMPTY,
    );

    // Retry with new token succeeds
    nlsm.add_mock_response(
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
        "model_name": "gcp/gemini-pro",
        "project_id": "test-project",
        "access_token": "expired-token",
        "refresh_token": "valid-refresh-token",
        "client_id": "test-client-id",
        "client_secret": "test-client-secret",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify 3 API calls were made (initial, refresh, retry)
    assert_eq!(nlsm.get_num_captured_requests(), 3);
}

#[test]
fn GenerateSearchParamsGCPDifferentRegions() {
    let env = Env::new();
    let nlsm = setup();

    // Test that different regions are properly reflected in the URL
    nlsm.add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "{\n  \"q\": \"test\",\n  \"filter_by\": \"\",\n  \"sort_by\": \"\"\n}"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP",
          "index": 0
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("test query").to_string();
    let mut collection_schema_prompt = ("Fields: name...").to_string();

    // Test with default region (us-central1)
    let mut model_config = parse(
        r#"{
        "model_name": "gcp/gemini-2.5-flash",
        "project_id": "test-project",
        "access_token": "test-token",
        "refresh_token": "refresh-token",
        "client_id": "client-id",
        "client_secret": "client-secret",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify default region URL
    let mut url = (nlsm.get_last_request_url()).to_string();
    assert!(url.contains("https://us-central1-aiplatform.googleapis.com/v1/projects/test-project/locations/us-central1/publishers/google/models/gemini-2.5-flash:generateContent"));

    // Test with custom region
    model_config["region"] = json!("europe-west1");

    // Add another mock response for the second call
    nlsm.add_mock_response(
        r#"{
      "candidates": [
        {
          "content": {
            "parts": [
              {
                "text": "{\n  \"q\": \"test\",\n  \"filter_by\": \"\",\n  \"sort_by\": \"\"\n}"
              }
            ],
            "role": "model"
          },
          "finishReason": "STOP",
          "index": 0
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());
    assert!(result.ok(), "{}", result.error());

    // Verify custom region URL
    url = nlsm.get_last_request_url();
    assert!(url.contains("https://europe-west1-aiplatform.googleapis.com/v1/projects/test-project/locations/europe-west1/publishers/google/models/gemini-2.5-flash:generateContent"));
}

#[test]
fn GenerateSearchParamsAzureSuccess() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "gpt-35-turbo",
      "choices": [
        {
          "index": 0,
          "message": {
            "role": "assistant",
            "content": "{\n  \"q\": \"laptops\",\n  \"filter_by\": \"price:>1000 && category:electronics\",\n  \"sort_by\": \"price:desc\"\n}",
            "refusal": null
          },
          "logprobs": null,
          "finish_reason": "stop"
        }
      ],
      "usage": {
        "prompt_tokens": 850,
        "completion_tokens": 45,
        "total_tokens": 895
      }
    }"#, 200, EMPTY);

    let mut query = ("Find expensive laptops").to_string();
    let mut collection_schema_prompt = ("Fields: price, name, category...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "azure/gpt-35-turbo",
        "api_key": "test-azure-api-key",
        "url": "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview",
        "max_bytes": 1024,
        "temperature": 0.0
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(params["q"], "laptops");
    assert_eq!(params["filter_by"], "price:>1000 && category:electronics");
    assert_eq!(params["sort_by"], "price:desc");

    let mut url = (nlsm.get_last_request_url()).to_string();
    assert_eq!(
        url,
        "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview"
    );

    let mut headers = nlsm.get_last_request_headers();
    assert_eq!(headers["api-key"], "test-azure-api-key");
    assert_eq!(headers["Content-Type"], "application/json");

    let mut request_body_str = (nlsm.get_last_request_body()).to_string();
    let mut request_body = parse(&request_body_str);
    assert_eq!(request_body["model"], "gpt-35-turbo");
    assert_eq!(request_body["temperature"], 0.0);
    assert_eq!(request_body["max_tokens"], 1024);
    assert!(request_body.contains("messages"));
    assert_eq!(request_body["messages"].size(), 2);
    assert_eq!(request_body["messages"][0]["role"], "system");
    assert_eq!(request_body["messages"][1]["role"], "user");
    assert_eq!(request_body["messages"][1]["content"], "Find expensive laptops");
}

#[test]
fn GenerateSearchParamsAzureRegexExtraction() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "gpt-4",
      "choices": [
        {
          "index": 0,
          "message": {
            "role": "assistant",
            "content": "Based on your query, here are the search parameters:\n\n{\n  \"q\": \"smartphones\",\n  \"filter_by\": \"brand:[Apple,Samsung] && price:[500..1500]\",\n  \"sort_by\": \"rating:desc\"\n}\n\nThis will find smartphones from Apple or Samsung priced between $500-$1500, sorted by rating.",
            "refusal": null
          },
          "finish_reason": "stop"
        }
      ]
    }"#, 200, EMPTY);

    let mut query = ("Find good smartphones from Apple or Samsung under $1500").to_string();
    let mut collection_schema_prompt = ("Fields: brand, price, rating...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "azure/gpt-4",
        "api_key": "test-key",
        "url": "https://myresource.openai.azure.com/openai/deployments/gpt-4/chat/completions?api-version=2024-02-15-preview",
        "max_bytes": 2048
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(result.ok(), "{}", result.error());
    let mut params = result.get();
    assert_eq!(params["q"], "smartphones");
    assert_eq!(params["filter_by"], "brand:[Apple,Samsung] && price:[500..1500]");
    assert_eq!(params["sort_by"], "rating:desc");

    assert!(params.contains("llm_response"));
    assert!(params["llm_response"].contains("extraction_method"));
    assert_eq!(params["llm_response"]["extraction_method"], "regex");
}

#[test]
fn GenerateSearchParamsAzureFailure() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "error": {
        "message": "The API deployment for this resource does not exist.",
        "type": "invalid_request_error",
        "param": null,
        "code": "DeploymentNotFound"
      }
    }"#,
        404,
        EMPTY,
    );

    let mut query = ("Find products").to_string();
    let mut collection_schema_prompt = ("Fields: name, price...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "azure/nonexistent-model",
        "api_key": "test-key",
        "url": "https://test.openai.azure.com/openai/deployments/nonexistent-model/chat/completions?api-version=2024-02-15-preview",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(
        result.error(),
        "Failed to get response from Azure OpenAI: Azure OpenAI API error: The API deployment for this resource does not exist."
    );
}

#[test]
fn GenerateSearchParamsAzureTimeout() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response("", 408, EMPTY);

    let mut query = ("Find products").to_string();
    let mut collection_schema_prompt = ("Fields: name, price...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "azure/gpt-35-turbo",
        "api_key": "test-key",
        "url": "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "Failed to get response from Azure OpenAI: Azure OpenAI API timeout.");
}

#[test]
fn GenerateSearchParamsAzureInvalidResponse() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-35-turbo",
      "usage": {
        "prompt_tokens": 100,
        "completion_tokens": 0,
        "total_tokens": 100
      }
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find products").to_string();
    let mut collection_schema_prompt = ("Fields: name, price...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "azure/gpt-35-turbo",
        "api_key": "test-key",
        "url": "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "No valid choices in Azure OpenAI response");
}

#[test]
fn GenerateSearchParamsAzureInvalidContent() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-35-turbo",
      "choices": [
        {
          "index": 0,
          "finish_reason": "stop"
        }
      ]
    }"#,
        200,
        EMPTY,
    );

    let mut query = ("Find products").to_string();
    let mut collection_schema_prompt = ("Fields: name, price...").to_string();
    let mut model_config = parse(
        r#"{
        "model_name": "azure/gpt-35-turbo",
        "api_key": "test-key",
        "url": "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview",
        "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.generate_search_params(&query, &collection_schema_prompt, model_config.clone());

    assert!(!result.ok());
    assert_eq!(result.code(), 500);
    assert_eq!(result.error(), "No valid content in Azure OpenAI response");
}

#[test]
fn ValidateAzureModelSuccess() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-35-turbo",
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
      "model_name": "azure/gpt-35-turbo",
      "api_key": "test-azure-key",
      "url": "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview",
      "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());

    assert_eq!(nlsm.get_num_captured_requests(), 1);
    let mut url = (nlsm.get_last_request_url()).to_string();
    assert_eq!(
        url,
        "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview"
    );

    let mut request_body_str = (nlsm.get_last_request_body()).to_string();
    let mut request_body = parse(&request_body_str);
    assert_eq!(request_body["model"], "gpt-35-turbo");
    assert_eq!(request_body["messages"], parse(r#"[{"role":"user","content":"hello"}]"#));
    assert_eq!(request_body["max_tokens"], 10);
    assert_eq!(request_body["temperature"], 0.0);

    let mut headers = nlsm.get_last_request_headers();
    assert_eq!(headers["api-key"], "test-azure-key");
    assert_eq!(headers["Content-Type"], "application/json");
}

#[test]
fn ValidateAzureModelFailureInvalidKey() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
      "error": {
        "message": "Access denied due to invalid subscription key or wrong API endpoint. Make sure to provide a valid key for an active subscription and use a correct regional API endpoint for your resource.",
        "type": "invalid_request_error",
        "param": null,
        "code": "invalid_api_key"
      }
    }"#, 401, EMPTY);

    let mut model_config = parse(
        r#"{
      "model_name": "azure/gpt-35-turbo",
      "api_key": "invalid-azure-key",
      "url": "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview",
      "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_ne!(result.error().find("Access denied due to invalid subscription key"), None);
}

#[test]
fn ValidateAzureModelFailureMissingAPIKey() {
    let env = Env::new();
    let nlsm = setup();

    let mut model_config = parse(
        r#"{
      "model_name": "azure/gpt-35-turbo",
      "url": "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview",
      "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `api_key` is missing or is not a non-empty string.");
}

#[test]
fn ValidateAzureModelFailureMissingURL() {
    let env = Env::new();
    let nlsm = setup();

    let mut model_config = parse(
        r#"{
      "model_name": "azure/gpt-35-turbo",
      "api_key": "test-key",
      "max_bytes": 1024
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `url` is missing or is not a non-empty string.");
}

#[test]
fn ValidateAzureModelFailureInvalidTemperature() {
    let env = Env::new();
    let nlsm = setup();

    let mut model_config = parse(
        r#"{
      "model_name": "azure/gpt-35-turbo",
      "api_key": "test-key",
      "url": "https://test.openai.azure.com/openai/deployments/gpt-35-turbo/chat/completions?api-version=2024-02-15-preview",
      "max_bytes": 1024,
      "temperature": 3.0
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Property `temperature` must be a number between 0 and 2.");
}

#[test]
fn ValidateAzureModelWithOptionalParameters() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-4",
      "choices": [
        {
          "index": 0,
          "message": {
            "role": "assistant",
            "content": "Hello with temperature!"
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
      "model_name": "azure/gpt-4",
      "api_key": "test-azure-key",
      "url": "https://test.openai.azure.com/openai/deployments/gpt-4/chat/completions?api-version=2024-02-15-preview",
      "max_bytes": 2048,
      "temperature": 1.5
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());
}

#[test]
fn ReasoningModelNameRule() {
    let env = Env::new();
    let nlsm = setup();

    for name in [
        "gpt-5",
        "gpt-5-mini",
        "gpt-5-nano-2025-08-07",
        "gpt-5.1",
        "gpt-5.2-2025-12-11",
        "gpt-5.4-mini",
        "gpt-5.5",
        "gpt-5.6-luna",
        "gpt-6-luna",
        "gpt-6-astra",
        "gpt-6-sol",
        "gpt-7",
        "my-gpt-6-deployment",
        "gpt-eastus-gpt-5-mini",
        "o1",
        "o1-2024-12-17",
        "o3",
        "o3-mini",
        "o3mini",
        "o4-mini-2025-04-16",
        "prod-o3-mini",
        "ft:o4-mini-2025-04-16:org::abc",
        "team/o1-deployment",
        "openai/o3:online",
        "prod-o3/eastus",
        "ft:gpt-5-mini-2025-08-07:acme::abc123",
    ] {
        assert!(nlsm.is_reasoning_model_name(name));
    }
    for name in [
        "gpt-3.5-turbo",
        "gpt-4",
        "gpt-4-0613",
        "gpt-4-turbo",
        "gpt-4.1",
        "gpt-4.1-mini",
        "gpt-4o",
        "gpt-4o-mini-2024-07-18",
        "gpt-35-turbo",
        "gpt-35-turbo-16k",
        "gpt-41-mini",
        "gpt-45-preview",
        "EleutherAI/gpt-j-6b",
        "gpt-oss-120b",
        "gpt-",
        "gpt",
        "omni",
        "nemo-12b",
        "olmo2:7b",
        "contoso-o365-gpt4o",
        "ft:gpt-4o-mini-2024-07-18:acme::o7Gh2kLm",
        "ft:gpt-4.1-mini-2025-04-14:acme:o3-distill:Ab12Cd34",
        "mistral-7b-instruct",
        "chat-latest",
        "",
    ] {
        assert!(!nlsm.is_reasoning_model_name(name));
    }
}

#[test]
fn OpenAIApiHostRule() {
    let env = Env::new();
    let nlsm = setup();

    for url in [
        "https://api.openai.com/v1/chat/completions",
        "https://eu.api.openai.com/v1/chat/completions",
        "https://us.api.openai.com/v1/chat/completions",
        "HTTPS://API.OPENAI.COM/v1/chat/completions",
        "https://api.openai.com:443/v1/chat/completions",
        "https://user:pass@api.openai.com/v1/chat/completions",
    ] {
        assert!(nlsm.is_openai_api_host(url));
    }
    for url in [
        "https://proxy.example.com/api.openai.com/v1",
        "https://openrouter.ai/api/v1/chat/completions",
        "https://api.openai.com.evil.example/v1",
        "https://notapi.openai.com/v1",
        "http://localhost:8000/v1/chat/completions",
        "https://api.openai.com.proxy.internal/v1",
        "",
    ] {
        assert!(!nlsm.is_openai_api_host(url));
    }
}

#[test]
fn OpenAIGpt6RequestUsesMaxCompletionTokens() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-6-luna",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );
    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "gpt-6-luna",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\", \"filter_by\": \"price:>1000\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-6-luna",
        "api_key": "sk-test",
        "max_bytes": 1024
    }"#,
    );

    let mut validate = nlsm.validate_model(model_config.clone());
    assert!(validate.ok(), "{}", validate.error());
    assert_eq!(nlsm.get_num_captured_requests(), 1);
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["model"], "gpt-6-luna");
    assert_eq!(body["max_completion_tokens"], 10);
    assert!(!body.contains("max_tokens"));
    assert!(!body.contains("temperature"));

    let mut result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    assert_eq!(result.get()["q"], "laptop");
    assert_eq!(nlsm.get_num_captured_requests(), 2);
    body = parse(&nlsm.get_captured_request(1).body);
    assert_eq!(body["model"], "gpt-6-luna");
    assert_eq!(body["max_completion_tokens"], 1024);
    assert!(!body.contains("max_tokens"));
    assert!(!body.contains("temperature"));
}

#[test]
fn OpenAIReasoningModelValidationTemperature() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-5.1",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );

    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-5.1",
        "api_key": "sk-test",
        "max_bytes": 1024,
        "temperature": 0.7
    }"#,
    );

    let mut result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());
    assert_eq!(nlsm.get_num_captured_requests(), 1);
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["max_completion_tokens"], 10);
    assert!(!body.contains("max_tokens"));
    assert_float_eq(body["temperature"].f(), 0.7);

    nlsm.add_mock_response(r#"{
      "error": {
        "message": "Unsupported value: 'temperature' does not support 0.5 with this model. Only the default (1) value is supported.",
        "type": "invalid_request_error",
        "param": "temperature",
        "code": "unsupported_value"
      }
    }"#, 400, EMPTY);

    model_config = parse(
        r#"{
        "model_name": "openai/gpt-6-luna",
        "api_key": "sk-test",
        "max_bytes": 1024,
        "temperature": 0.5
    }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(
        result.error(),
        "OpenAI API error: Unsupported value: 'temperature' does not support 0.5 with this model. Only the default (1) value is supported."
    );
    assert_eq!(nlsm.get_num_captured_requests(), 2);
    body = parse(&nlsm.get_captured_request(1).body);
    assert_eq!(body["max_completion_tokens"], 10);
    assert_float_eq(body["temperature"].f(), 0.5);

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "openai/o3-mini",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );

    model_config = parse(
        r#"{
        "model_name": "openai/openai/o3-mini",
        "api_key": "sk-test",
        "api_url": "https://openrouter.ai/api/v1/chat/completions",
        "max_bytes": 1024,
        "temperature": 0.7
    }"#,
    );

    result = nlsm.validate_model(model_config.clone());
    assert!(result.ok(), "{}", result.error());
    assert_eq!(nlsm.get_num_captured_requests(), 3);
    body = parse(&nlsm.get_captured_request(2).body);
    assert_eq!(body["max_completion_tokens"], 10);
    assert_eq!(body["temperature"], 0.0);
}

#[test]
fn OpenAIHostAlwaysUsesMaxCompletionTokens() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-4.1",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );
    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "gpt-4.1",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-4.1",
        "api_key": "sk-test",
        "api_url": "https://eu.api.openai.com/v1/chat/completions",
        "max_bytes": 1024,
        "temperature": 0.3
    }"#,
    );

    let mut validate = nlsm.validate_model(model_config.clone());
    assert!(validate.ok(), "{}", validate.error());
    assert_eq!(nlsm.get_captured_request(0).url, "https://eu.api.openai.com/v1/chat/completions");
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["max_completion_tokens"], 10);
    assert_eq!(body["temperature"], 0.0);
    assert!(!body.contains("max_tokens"));

    let mut result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    body = parse(&nlsm.get_captured_request(1).body);
    assert_eq!(body["max_completion_tokens"], 1024);
    assert_float_eq(body["temperature"].f(), 0.3);
    assert!(!body.contains("max_tokens"));
}

#[test]
fn OpenAICustomUrlKeepsMaxTokens() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-4.1",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );
    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "gpt-4.1",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-4.1",
        "api_key": "sk-test",
        "api_url": "https://proxy.example.com/api.openai.com/v1/chat/completions",
        "max_bytes": 1024,
        "temperature": 0.3
    }"#,
    );

    let mut validate = nlsm.validate_model(model_config.clone());
    assert!(validate.ok(), "{}", validate.error());
    assert_eq!(nlsm.get_captured_request(0).url, "https://proxy.example.com/api.openai.com/v1/chat/completions");
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["max_tokens"], 10);
    assert_eq!(body["temperature"], 0.0);
    assert!(!body.contains("max_completion_tokens"));

    let mut result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    body = parse(&nlsm.get_captured_request(1).body);
    assert_eq!(body["max_tokens"], 1024);
    assert_float_eq(body["temperature"].f(), 0.3);
    assert!(!body.contains("max_completion_tokens"));
}

#[test]
fn OpenAICustomUrlReasoningNameUsesMaxCompletionTokens() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-5",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );
    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "gpt-5",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "openai/gpt-5",
        "api_key": "sk-test",
        "api_url": "https://openrouter.ai/api/v1/chat/completions",
        "max_bytes": 1024
    }"#,
    );

    let mut validate = nlsm.validate_model(model_config.clone());
    assert!(validate.ok(), "{}", validate.error());
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["max_completion_tokens"], 10);
    assert!(!body.contains("max_tokens"));
    assert!(!body.contains("temperature"));

    let mut result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    body = parse(&nlsm.get_captured_request(1).body);
    assert_eq!(body["max_completion_tokens"], 1024);
    assert!(!body.contains("max_tokens"));
    assert!(!body.contains("temperature"));
}

#[test]
fn VllmSearchSendsValidationParams() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "custom-gpt-13b",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );
    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "custom-gpt-13b",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "vllm/custom-gpt-13b",
        "api_url": "http://localhost:8000/v1/chat/completions",
        "max_bytes": 1024,
        "temperature": 0.2
    }"#,
    );

    let mut validate = nlsm.validate_model(model_config.clone());
    assert!(validate.ok(), "{}", validate.error());
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["max_tokens"], 10);
    assert_eq!(body["temperature"], 0.0);
    assert!(!body.contains("max_completion_tokens"));

    let mut result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    body = parse(&nlsm.get_captured_request(1).body);
    assert_eq!(body["max_tokens"], 1024);
    assert_float_eq(body["temperature"].f(), 0.2);
    assert!(!body.contains("max_completion_tokens"));

    model_config["model_name"] = json!("vllm/o3-mini");
    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "o3-mini",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);
    result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    body = parse(&nlsm.get_captured_request(2).body);
    assert_eq!(body["max_tokens"], 1024);
    assert_float_eq(body["temperature"].f(), 0.2);
    assert!(!body.contains("max_completion_tokens"));
}

#[test]
fn AzureGpt6RequestUsesMaxCompletionTokens() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "gpt-6-luna",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "azure/gpt-6-luna",
        "api_key": "test-azure-key",
        "url": "https://test.openai.azure.com/openai/deployments/gpt-6-luna/chat/completions?api-version=2024-12-01-preview",
        "max_bytes": 2048
    }"#,
    );

    let mut result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    assert_eq!(nlsm.get_num_captured_requests(), 1);
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["max_completion_tokens"], 2048);
    assert!(!body.contains("max_tokens"));
    assert!(!body.contains("temperature"));
}

#[test]
fn AzureGpt41MiniWithTemperatureKeepsMaxTokens() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "gpt-41-mini",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );
    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "gpt-41-mini",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "azure/gpt-41-mini",
        "api_key": "test-azure-key",
        "url": "https://test.openai.azure.com/openai/deployments/gpt-41-mini/chat/completions?api-version=2024-02-15-preview",
        "max_bytes": 2048,
        "temperature": 0.4
    }"#,
    );

    let mut validate = nlsm.validate_model(model_config.clone());
    assert!(validate.ok(), "{}", validate.error());
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["max_tokens"], 10);
    assert_eq!(body["temperature"], 0.0);
    assert!(!body.contains("max_completion_tokens"));

    let mut result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    body = parse(&nlsm.get_captured_request(1).body);
    assert_eq!(body["max_tokens"], 2048);
    assert_float_eq(body["temperature"].f(), 0.4);
    assert!(!body.contains("max_completion_tokens"));
}

#[test]
fn AzureProdO3MiniUsesMaxCompletionTokens() {
    let env = Env::new();
    let nlsm = setup();

    nlsm.add_mock_response(
        r#"{
      "object": "chat.completion",
      "model": "prod-o3-mini",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hello!"}, "finish_reason": "stop"}]
    }"#,
        200,
        EMPTY,
    );
    nlsm.add_mock_response(r#"{
      "object": "chat.completion",
      "model": "prod-o3-mini",
      "choices": [{"index": 0, "message": {"role": "assistant", "content": "{\"q\": \"laptop\"}"}, "finish_reason": "stop"}]
    }"#, 200, EMPTY);

    let mut model_config = parse(
        r#"{
        "model_name": "azure/prod-o3-mini",
        "api_key": "test-azure-key",
        "url": "https://test.openai.azure.com/openai/deployments/prod-o3-mini/chat/completions?api-version=2024-12-01-preview",
        "max_bytes": 2048
    }"#,
    );

    let mut validate = nlsm.validate_model(model_config.clone());
    assert!(validate.ok(), "{}", validate.error());
    let mut body = parse(&nlsm.get_captured_request(0).body);
    assert_eq!(body["max_completion_tokens"], 10);
    assert!(!body.contains("max_tokens"));
    assert!(!body.contains("temperature"));

    let mut result = nlsm.generate_search_params(&"expensive laptops", &"Fields: price", model_config.clone());
    assert!(result.ok(), "{}", result.error());
    body = parse(&nlsm.get_captured_request(1).body);
    assert_eq!(body["max_completion_tokens"], 2048);
    assert!(!body.contains("max_tokens"));
    assert!(!body.contains("temperature"));
}
