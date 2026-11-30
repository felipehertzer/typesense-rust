//! v31 `test/conversation_test.cpp`, ported (see `src/lib.rs`).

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

use std::cell::RefCell;
use ts_engine::conversation::{self as conv, Provider, StreamState};
use ts_v31_tests::*;

/// `ConversationManager::get_instance()` on the test's collection manager.
struct Cm<'a>(&'a Env);

fn cmgr(env: &Env) -> Cm<'_> {
    Cm(env)
}

impl Cm<'_> {
    fn add_conversation(
        &self,
        conversation: impl Into<Value>,
        model: impl Into<Value>,
        id: impl AsRef<str>,
    ) -> Op<String> {
        self.0
            .mgr
            .conversations()
            .add_conversation(&self.0.mgr, &conversation.into(), &model.into(), id.as_ref(), true)
            .into()
    }
    fn get_conversation(&self, id: impl AsRef<str>, model: &Value) -> Op<Value> {
        self.0.mgr.conversations().get_conversation(&self.0.mgr, id.as_ref(), model).into()
    }
    fn delete_conversation(&self, id: impl AsRef<str>, model_id: impl Into<Value>) -> Op<Value> {
        let model_id = model_id.into();
        self.0
            .mgr
            .conversations()
            .delete_conversation(&self.0.mgr, id.as_ref(), model_id.as_str().unwrap_or_default())
            .into()
    }
    fn truncate_conversation(&self, conversation: Value, limit: usize) -> Op<Value> {
        conv::truncate_conversation(conversation, limit).into()
    }
    fn clear_expired_conversations(&self) {
        self.0.mgr.conversations().clear_expired_conversations(&self.0.mgr);
    }
    fn _set_ttl_offset(&self, offset: u64) {
        self.0.mgr.conversations().set_ttl_offset(offset);
    }
    fn validate_conversation_store_schema(&self, c: Coll<'_>) -> Op<bool> {
        conv::validate_conversation_store_schema(&c.c).map(|()| true).into()
    }
    fn get_full_conversation(
        &self,
        question: impl AsRef<str>,
        answer: impl AsRef<str>,
        model: &Value,
        id: impl AsRef<str>,
    ) -> Op<Value> {
        self.0
            .mgr
            .conversations()
            .get_full_conversation(&self.0.mgr, question.as_ref(), answer.as_ref(), model, id.as_ref())
            .into()
    }
}

/// An `http_req` with its `async_conversation_t` (`_add_async_conversation(req, "test")`).
type Ctx = RefCell<StreamState>;

fn new_ctx() -> Ctx {
    RefCell::new(StreamState::default())
}

/// The fixture's `make_async_context()`.
fn make_async_context() -> (Ctx, ()) {
    let ctx = new_ctx();
    ctx.borrow_mut().conversation_id = "test".into();
    (ctx, ())
}

/// The fixture's `expect_stream_output(callback, input, expected, req, res)`.
fn expect_stream_output(provider: Provider, input: impl AsRef<str>, expected: impl AsRef<str>, req: &Ctx, _res: &()) {
    let out = conv::model::write_callback(provider, &mut req.borrow_mut(), input.as_ref());
    assert_eq!(out, expected.as_ref());
}

/// The fixture's `SetUp`: the `conversation_store` collection and model `0` (its history, a day's `ttl`).
fn setup(env: &Env) -> Value {
    let schema = parse(
        r#"{"name": "conversation_store", "fields": [
        {"name": "conversation_id", "type": "string"}, {"name": "role", "type": "string", "index": false},
        {"name": "message", "type": "string", "index": false}, {"name": "timestamp", "type": "int32", "sort": true},
        {"name": "model_id", "type": "string"}]}"#,
    );
    assert!(env.create_collection_json(schema).ok());
    let model = parse(r#"{"id": "0", "history_collection": "conversation_store", "ttl": 86400}"#);
    env.mgr.conversations().insert_model("0", model.clone());
    model
}

#[test]
fn CreateConversation() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!([]);
    let mut create_res = cmgr(&env).add_conversation(conversation.clone(), model.clone(), "");
    assert!(create_res.ok(), "{}", create_res.error());
}

#[test]
fn CreateConversationInvalidType() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!({});
    let mut create_res = cmgr(&env).add_conversation(conversation.clone(), "conversation_store".clone(), "");
    assert!(!create_res.ok());
    assert_eq!(create_res.code(), 400);
    assert_eq!(create_res.error(), "Conversation is not an array");
}

#[test]
fn GetInvalidConversation() {
    let env = Env::new();
    let model = setup(&env);

    let mut get_res = cmgr(&env).get_conversation("qwerty", &model);
    assert!(!get_res.ok());
    assert_eq!(get_res.code(), 404);
    assert_eq!(get_res.error(), "Conversation not found");
}

#[test]
fn AppendConversation() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!([]);
    let mut message = json!({});
    message["user"] = json!("Hello");
    conversation.push_back(message.clone());
    let mut create_res = cmgr(&env).add_conversation(conversation.clone(), model.clone(), "");

    assert!(create_res.ok(), "{}", create_res.error());
    let mut conversation_id = (create_res.get()).to_string();

    let mut append_res = cmgr(&env).add_conversation(conversation.clone(), model.clone(), &conversation_id);
    assert!(append_res.ok(), "{}", append_res.error());
    assert_eq!(append_res.get(), conversation_id);

    let mut get_res = cmgr(&env).get_conversation(&conversation_id, &model);

    assert!(get_res.ok(), "{}", get_res.error());
    assert!(get_res.get()["conversation"].is_array());
    assert_eq!(get_res.get()["id"], conversation_id);
    assert_eq!(get_res.get()["conversation"].size(), 2);
    assert_eq!(get_res.get()["conversation"][0]["user"], "Hello");
    assert_eq!(get_res.get()["conversation"][1]["user"], "Hello");
}

#[test]
fn AppendInvalidConversation() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!([]);
    let mut message = json!({});
    message["user"] = json!("Hello");
    let mut create_res = cmgr(&env).add_conversation(conversation.clone(), model.clone(), "");

    assert!(create_res.ok(), "{}", create_res.error());
    let mut conversation_id = (create_res.get()).to_string();

    message = json!("invalid");

    let mut append_res = cmgr(&env).add_conversation(message.clone(), model.clone(), &conversation_id);
    assert!(!append_res.ok());
    assert_eq!(append_res.code(), 400);
    assert_eq!(append_res.error(), "Conversation is not an array");
}

#[test]
fn DeleteConversation() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!([]);
    let mut message = json!({});
    message["user"] = json!("Hello");
    conversation.push_back(message.clone());
    let mut create_res = cmgr(&env).add_conversation(conversation.clone(), model.clone(), "");
    assert!(create_res.ok(), "{}", create_res.error());
    let mut conversation_id = (create_res.get()).to_string();

    let mut delete_res = cmgr(&env).delete_conversation(&conversation_id, model["id"].clone());

    assert!(delete_res.ok(), "{}", delete_res.error());

    let mut delete_res_json = delete_res.get();

    assert_eq!(delete_res_json["id"], conversation_id);

    let mut get_res = cmgr(&env).get_conversation(&conversation_id, &model);
    assert!(!get_res.ok());
    assert_eq!(get_res.code(), 404);
    assert_eq!(get_res.error(), "Conversation not found");
}

#[test]
fn DeleteInvalidConversation() {
    let env = Env::new();
    let model = setup(&env);

    let mut delete_res = cmgr(&env).delete_conversation("qwerty", model["id"].clone());
    assert!(!delete_res.ok());
    assert_eq!(delete_res.code(), 404);
    assert_eq!(delete_res.error(), "Conversation not found");
}

#[test]
fn TruncateConversation() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!([]);
    let mut message = json!({});
    message["user"] = json!("Hello");
    for i in 0..1000 {
        conversation.push_back(message.clone());
    }

    let mut truncated = cmgr(&env).truncate_conversation(conversation.clone(), 100);
    assert!(truncated.ok(), "{}", truncated.error());
    assert!(truncated.get().size() < conversation.size());
    assert!(conv::model::dump0(&truncated.get()).len() < 100);
}

#[test]
fn TruncateConversationEmpty() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!([]);
    let mut truncated = cmgr(&env).truncate_conversation(conversation.clone(), 100);
    assert!(truncated.ok(), "{}", truncated.error());
    assert!(truncated.get().size() == 0);
}

#[test]
fn TruncateConversationInvalidType() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!({});
    let mut truncated = cmgr(&env).truncate_conversation(conversation.clone(), 100);
    assert!(!truncated.ok());
    assert_eq!(truncated.code(), 400);
    assert_eq!(truncated.error(), "Conversation history is not an array");
}

#[test]
fn TruncateConversationInvalidLimit() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!([]);
    let mut truncated = cmgr(&env).truncate_conversation(conversation.clone(), 0);
    assert!(!truncated.ok());
    assert_eq!(truncated.code(), 400);
    assert_eq!(truncated.error(), "Limit must be positive integer");
}

#[test]
fn TestConversationExpire() {
    let env = Env::new();
    let model = setup(&env);

    let mut conversation = json!([]);
    let mut message = json!({});
    message["user"] = json!("Hello");
    conversation.push_back(message.clone());
    let mut create_res = cmgr(&env).add_conversation(conversation.clone(), model.clone(), "");

    assert!(create_res.ok(), "{}", create_res.error());
    let mut conversation_id = (create_res.get()).to_string();

    cmgr(&env).clear_expired_conversations();

    let mut get_res = cmgr(&env).get_conversation(&conversation_id, &model);
    assert!(get_res.ok(), "{}", get_res.error());
    assert!(get_res.get()["conversation"].is_array());
    assert_eq!(get_res.get()["id"], conversation_id);
    assert_eq!(get_res.get()["conversation"].size(), 1);

    cmgr(&env)._set_ttl_offset(24 * 60 * 60 * 2);

    cmgr(&env).clear_expired_conversations();

    get_res = cmgr(&env).get_conversation(&conversation_id, &model);
    assert!(!get_res.ok());
    assert_eq!(get_res.code(), 404);
    assert_eq!(get_res.error(), "Conversation not found");

    cmgr(&env)._set_ttl_offset(0);
}

#[test]
fn TestInvalidConversationCollection() {
    let env = Env::new();
    let model = setup(&env);

    let mut schema_json = parse(
        r#"{
        "name": "conversation_store2",
        "fields": [
            {
                "name": "lorem",
                "type": "string"
            }
        ]
    }"#,
    );

    let mut coll = env.create_collection_json(schema_json.clone()).get();
    let mut res = cmgr(&env).validate_conversation_store_schema(coll);
    assert!(!res.ok());
    assert_eq!(res.code(), 400);
    assert_eq!(res.error(), "Schema is missing `conversation_id` field");
}

#[test]
fn TestGettingFullConversation() {
    let env = Env::new();
    let model = setup(&env);

    let mut dummy_model = json!({});
    dummy_model["model_name"] = json!("openai/gpt-4-turbo");
    dummy_model["history_collection"] = json!("conversation_store");
    dummy_model["id"] = json!("1");

    let mut question = ("What is the capital of France?").to_string();
    let mut answer = ("The capital of France is Paris.").to_string();

    let mut conversation_history_op = cmgr(&env).get_full_conversation(&question, &answer, &dummy_model, "");
    assert!(conversation_history_op.ok(), "{}", conversation_history_op.error());

    let mut conversation_history = conversation_history_op.get();
    assert!(conversation_history["conversation"].is_array());
    assert_eq!(conversation_history["conversation"].size(), 2);
    assert_eq!(conversation_history["conversation"][0]["user"], question);
    assert_eq!(conversation_history["conversation"][1]["assistant"], answer);
    assert!(conversation_history["last_updated"].is_number());

    let mut dummy_history = json!([]);
    dummy_history.push_back(conversation_history["conversation"][0].clone());
    dummy_history.push_back(conversation_history["conversation"][1].clone());

    let mut add_conversation_op = cmgr(&env).add_conversation(dummy_history.clone(), model.clone(), "");
    assert!(add_conversation_op.ok(), "{}", add_conversation_op.error());
    let mut conversation_id = (add_conversation_op.get()).to_string();

    question = "What is the capital of Germany?".to_string();
    answer = "The capital of Germany is Berlin.".to_string();

    conversation_history_op = cmgr(&env).get_full_conversation(&question, &answer, &dummy_model, &conversation_id);
    assert!(conversation_history_op.ok(), "{}", conversation_history_op.error());

    conversation_history = conversation_history_op.get();
    assert!(conversation_history["conversation"].is_array());
    assert_eq!(conversation_history["conversation"].size(), 4);
    assert_eq!(conversation_history["conversation"][0]["user"], "What is the capital of France?");
    assert_eq!(conversation_history["conversation"][1]["assistant"], "The capital of France is Paris.");
    assert_eq!(conversation_history["conversation"][2]["user"], "What is the capital of Germany?");
    assert_eq!(conversation_history["conversation"][3]["assistant"], "The capital of Germany is Berlin.");
}

#[test]
fn TestGeminiStreamManipulation() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();
    // test JSON to SSE
    let mut test = (r#"[
    {
        "candidates": [
            {
                "content": {
                    "parts": [
                        {
                            "text": "Hello"
                        }
                    ],
                    "role": "model"
                }
            }
        ],
        "usageMetadata": {
            "promptTokenCount": 1,
            "totalTokenCount": 1,
            "promptTokensDetails": [
                {
                    "modality": "TEXT",
                    "tokenCount": 1
                }
            ]
        },
        "modelVersion": "gemini-2.0-flash"
    }"#)
    .to_string();

    let mut expected = ("data: {\"conversation_id\":\"test\",\"message\":\"Hello\"}\n\n").to_string();
    expect_stream_output(Provider::Gemini, &test, &expected, &req, &res);

    test = r#",{
        "candidates": [
            {
                "content": {
                    "parts": [
                        {
                            "text": "! How can"
                        }
                    ],
                    "role": "model"
                }
            }
        ],
        "usageMetadata": {
            "promptTokenCount": 1,
            "totalTokenCount": 1,
            "promptTokensDetails": [
                {
                    "modality": "TEXT",
                    "tokenCount": 1
                }
            ]
        },
        "modelVersion": "gemini-2.0-flash"
    }"#
    .to_string();

    expected = "data: {\"conversation_id\":\"test\",\"message\":\"! How can\"}\n\n".to_string();
    expect_stream_output(Provider::Gemini, &test, &expected, &req, &res);

    test = r#",
        {
            "candidates": [
                {
                    "content": {
                        "parts": [
                            {
                                "text": " I help you today?\n"
                            }
                        ],
                        "role": "model"
                    },
                    "finishReason": "STOP"
                }
            ],
            "usageMetadata": {
                "promptTokenCount": 1,
                "candidatesTokenCount": 10,
                "totalTokenCount": 11,
                "promptTokensDetails": [
                    {
                        "modality": "TEXT",
                        "tokenCount": 1
                    }
                ],
                "candidatesTokensDetails": [
                    {
                        "modality": "TEXT",
                        "tokenCount": 10
                    }
                ]
            },
            "modelVersion": "gemini-2.0-flash"
        }
    ]"#
    .to_string();

    expected = "data: {\"conversation_id\":\"test\",\"message\":\" I help you today?\\n\"}\n\n".to_string();
    expected.push_str(&("data: [DONE]\n\n"));
    expect_stream_output(Provider::Gemini, &test, &expected, &req, &res);
}

#[test]
fn TestOpenAIStreamSplitEventAcrossCallbacks() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    let mut test = (format!(
        "{}{}{}",
        r#"data: {"choices":[{"delta":{"content":"You"}}]}"#, "\n\n", r#"data: {"choices":[{"delta":{"content":" can"#
    ))
    .to_string();
    let mut expected = (format!("{}{}", r#"data: {"conversation_id":"test","message":"You"}"#, "\n\n")).to_string();
    expect_stream_output(Provider::OpenAi, &test, &expected, &req, &res);

    test = format!("{}{}{}", r#" define"}}]}"#, "\n\n", "data: [DONE]\n\n");
    expected =
        format!("{}{}{}", r#"data: {"conversation_id":"test","message":" can define"}"#, "\n\n", "data: [DONE]\n\n");
    expect_stream_output(Provider::OpenAi, &test, &expected, &req, &res);
}

#[test]
fn TestCFStreamSplitEventAcrossCallbacks() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    let mut test =
        (format!("{}{}{}", r#"data: {"response":"Hello"}"#, "\n\n", r#"data: {"response":" Wor"#)).to_string();
    let mut expected = (format!("{}{}", r#"data: {"conversation_id":"test","message":"Hello"}"#, "\n\n")).to_string();
    expect_stream_output(Provider::Cloudflare, &test, &expected, &req, &res);

    test = format!("{}{}{}", r#"ld"}"#, "\n\n", "data: [DONE]\n\n");
    expected = format!("{}{}{}", r#"data: {"conversation_id":"test","message":" World"}"#, "\n\n", "data: [DONE]\n\n");
    expect_stream_output(Provider::Cloudflare, &test, &expected, &req, &res);
}

#[test]
fn TestVLLMStreamSplitEventAcrossCallbacks() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    let mut test = (format!(
        "{}{}{}",
        r#"data: {"choices":[{"delta":{"content":"Hi"}}]}"#, "\n\n", r#"data: {"choices":[{"delta":{"content":" ther"#
    ))
    .to_string();
    let mut expected = (format!("{}{}", r#"data: {"conversation_id":"test","message":"Hi"}"#, "\n\n")).to_string();
    expect_stream_output(Provider::Vllm, &test, &expected, &req, &res);

    test = format!("{}{}{}", r#"e"}}]}"#, "\n\n", "data: [DONE]\n\n");
    expected = format!("{}{}{}", r#"data: {"conversation_id":"test","message":" there"}"#, "\n\n", "data: [DONE]\n\n");
    expect_stream_output(Provider::Vllm, &test, &expected, &req, &res);
}

#[test]
fn TestGeminiStreamSplitObjectAcrossCallbacks() {
    let env = Env::new();
    let model = setup(&env);

    let mut req = new_ctx();
    let mut res = ();
    req.borrow_mut().conversation_id = "test".into();

    let mut test = (r#"[
    {
        "candidates": [
            {
                "content": {
                    "parts": [
                        {
                            "text": "Hel"#)
        .to_string();
    let mut expected = ("").to_string();
    test = conv::model::write_callback(Provider::Gemini, &mut req.borrow_mut(), &test);
    assert_eq!(test, expected);

    test = r#"lo"
                        }
                    ],
                    "role": "model"
                }
            }
        ],
        "modelVersion": "gemini-2.0-flash"
    }"#
    .to_string();
    expected = "data: {\"conversation_id\":\"test\",\"message\":\"Hello\"}\n\n".to_string();
    test = conv::model::write_callback(Provider::Gemini, &mut req.borrow_mut(), &test);
    assert_eq!(test, expected);

    test = r#",
    {
        "candidates": [
            {
                "content": {
                    "parts": [
                        {
                            "text": " world"
                        }
                    ],
                    "role": "model"
                },
                "finishReason": "STOP"
            }
        ],
        "modelVersion": "gemini-2.0-flash"
    }
]"#
    .to_string();
    expected = "data: {\"conversation_id\":\"test\",\"message\":\" world\"}\n\n".to_string();
    expected.push_str(&("data: [DONE]\n\n"));
    test = conv::model::write_callback(Provider::Gemini, &mut req.borrow_mut(), &test);
    assert_eq!(test, expected);
}

#[test]
fn TestGeminiStreamSplitArrayDelimitersAcrossCallbacks() {
    let env = Env::new();
    let model = setup(&env);

    let mut req = new_ctx();
    let mut res = ();
    req.borrow_mut().conversation_id = "test".into();

    let mut test = (r#"[
    {
        "candidates": [
            {
                "content": {
                    "parts": [
                        {
                            "text": "One"
                        }
                    ],
                    "role": "model"
                }
            }
        ],
        "modelVersion": "gemini-2.0-flash"
    }"#)
    .to_string();
    let mut expected = ("data: {\"conversation_id\":\"test\",\"message\":\"One\"}\n\n").to_string();
    test = conv::model::write_callback(Provider::Gemini, &mut req.borrow_mut(), &test);
    assert_eq!(test, expected);

    test = ",".to_string();
    expected = "".to_string();
    test = conv::model::write_callback(Provider::Gemini, &mut req.borrow_mut(), &test);
    assert_eq!(test, expected);

    test = r#"
    {
        "candidates": [
            {
                "content": {
                    "parts": [
                        {
                            "text": "Two"
                        }
                    ],
                    "role": "model"
                },
                "finishReason": "STOP"
            }
        ],
        "modelVersion": "gemini-2.0-flash"
    }"#
    .to_string();
    expected = "data: {\"conversation_id\":\"test\",\"message\":\"Two\"}\n\n".to_string();
    expected.push_str(&("data: [DONE]\n\n"));
    test = conv::model::write_callback(Provider::Gemini, &mut req.borrow_mut(), &test);
    assert_eq!(test, expected);

    test = "]".to_string();
    expected = "".to_string();
    test = conv::model::write_callback(Provider::Gemini, &mut req.borrow_mut(), &test);
    assert_eq!(test, expected);
}

#[test]
fn TestAzureStreamManipulation() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    // Test initial prompt filter results
    let mut test = ("{\"choices\":[],\"created\":0,\"id\":\"\",\"model\":\"\",\"object\":\"\",\"prompt_filter_results\":[{\"prompt_index\":0,\"content_filter_results\":{\"hate\":{\"filtered\":false,\"severity\":\"safe\"},\"jailbreak\":{\"filtered\":false,\"detected\":false},\"self_harm\":{\"filtered\":false,\"severity\":\"safe\"},\"sexual\":{\"filtered\":false,\"severity\":\"safe\"},\"violence\":{\"filtered\":false,\"severity\":\"safe\"}}}]}").to_string();

    // This should be ignored as it has no content
    let mut expected = ("").to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}

#[test]
fn TestAzureStreamBasicContent() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    // Test basic content streaming
    let mut test =
        (format!("{}{}", r#"data: {"choices":[{"delta":{"content":"Hello"},"finish_reason":null}]}"#, "\n\n"))
            .to_string();
    let mut expected = (format!("{}{}", r#"data: {"conversation_id":"test","message":"Hello"}"#, "\n\n")).to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}

#[test]
fn TestAzureStreamSplitEventAcrossCallbacks() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    let mut test = (r#"data: {"choices":[{"delta":{"content":"Hel"#).to_string();
    let mut expected = ("").to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);

    test = format!("{}{}", r#"lo"},"finish_reason":"stop"}]}"#, "\n\n");
    expected = format!("{}{}{}", r#"data: {"conversation_id":"test","message":"Hello"}"#, "\n\n", "data: [DONE]\n\n");
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}

#[test]
fn TestAzureStreamEmptyMessages() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    // Test empty messages
    let mut test = (format!("{}{}", r#"data: {"choices":[]}"#, "\n\n")).to_string();
    let mut expected = ("").to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);

    // Test empty JSON object
    test = format!("{}{}", r#"data: {}"#, "\n\n");
    expected = "".to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}

#[test]
fn TestAzureStreamDoneWithoutContent() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    let mut test = ("data: [DONE]\n\n").to_string();
    let mut expected = ("data: [DONE]\n\n").to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}

#[test]
fn TestAzureStreamRoleAssignment() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    // Test role assignment message
    let mut test =
        (format!("{}{}", r#"data: {"choices":[{"delta":{"role":"assistant"},"finish_reason":null}]}"#, "\n\n"))
            .to_string();
    let mut expected = ("").to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}

#[test]
fn TestAzureStreamFinishReason() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    // Test finish reason with content
    let mut test =
        (format!("{}{}", r#"data: {"choices":[{"delta":{"content":"Goodbye"},"finish_reason":"stop"}]}"#, "\n\n"))
            .to_string();
    let mut expected =
        (format!("{}{}{}", r#"data: {"conversation_id":"test","message":"Goodbye"}"#, "\n\n", "data: [DONE]\n\n"))
            .to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}

#[test]
fn TestAzureStreamMultipleChunks() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    // Test multiple content chunks
    let mut test =
        (format!("{}{}", r#"data: {"choices":[{"delta":{"content":"Hello "},"finish_reason":null}]}"#, "\n\n"))
            .to_string();
    let mut expected = (format!("{}{}", r#"data: {"conversation_id":"test","message":"Hello "}"#, "\n\n")).to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);

    test = format!("{}{}", r#"data: {"choices":[{"delta":{"content":"World"},"finish_reason":"stop"}]}"#, "\n\n");
    expected = format!("{}{}{}", r#"data: {"conversation_id":"test","message":"World"}"#, "\n\n", "data: [DONE]\n\n");
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}

#[test]
fn TestAzureStreamErrorHandling() {
    let env = Env::new();
    let model = setup(&env);

    let (req, res) = make_async_context();

    // Test invalid JSON
    let mut test = (format!("{}{}", r#"data: {invalid json}"#, "\n\n")).to_string();
    let mut expected = ("").to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);

    // Test malformed content
    test = format!("{}{}", r#"data: {"choices":[{"delta":{},"finish_reason":null}]}"#, "\n\n");
    expected = "".to_string();
    expect_stream_output(Provider::Azure, &test, &expected, &req, &res);
}
