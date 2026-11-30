//! v31 `test/conversation_test.cpp`, ported (see `src/lib.rs`).

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, clippy::all)]

use std::cell::RefCell;
use ts_engine::conversation::{self as conv, Provider, StreamState};
use ts_v31_tests::*;

/// `ConversationManager::get_instance()` on the test's collection manager.
struct Cm<'a>(&'a Env);

fn cmgr(env: &Env) -> Cm<'_> {
    Cm(env)
}

impl Cm<'_> {
    fn add_conversation(&self, conversation: impl Into<Value>, model: impl Into<Value>, id: impl AsRef<str>) -> Op<String> {
        self.0.mgr.conversations().add_conversation(&self.0.mgr, &conversation.into(), &model.into(), id.as_ref(), true).into()
    }
    fn get_conversation(&self, id: impl AsRef<str>, model: &Value) -> Op<Value> {
        self.0.mgr.conversations().get_conversation(&self.0.mgr, id.as_ref(), model).into()
    }
    fn delete_conversation(&self, id: impl AsRef<str>, model_id: impl Into<Value>) -> Op<Value> {
        let model_id = model_id.into();
        self.0.mgr.conversations().delete_conversation(&self.0.mgr, id.as_ref(), model_id.as_str().unwrap_or_default()).into()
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
    fn get_full_conversation(&self, question: impl AsRef<str>, answer: impl AsRef<str>, model: &Value, id: impl AsRef<str>) -> Op<Value> {
        self.0.mgr.conversations().get_full_conversation(&self.0.mgr, question.as_ref(), answer.as_ref(), model, id.as_ref()).into()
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
    let schema = parse(r#"{"name": "conversation_store", "fields": [
        {"name": "conversation_id", "type": "string"}, {"name": "role", "type": "string", "index": false},
        {"name": "message", "type": "string", "index": false}, {"name": "timestamp", "type": "int32", "sort": true},
        {"name": "model_id", "type": "string"}]}"#);
    assert!(env.create_collection_json(schema).ok());
    let model = parse(r#"{"id": "0", "history_collection": "conversation_store", "ttl": 86400}"#);
    env.mgr.conversations().insert_model("0", model.clone());
    model
}

