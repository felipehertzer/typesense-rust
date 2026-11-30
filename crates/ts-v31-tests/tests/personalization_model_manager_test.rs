//! v31 `test/personalization_model_manager_test.cpp`, ported (see `src/lib.rs`): the manager is
//! `env.personalization_manager()`, the tyrec archive is `get_onnx_model_archive()`.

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

/// The fixture's `SetUp`: the `companies` collection; one personalization test at a time.
fn setup(env: &Env) -> std::sync::MutexGuard<'static, ()> {
    let serial = personalization_test_lock();
    env.use_fresh_model_dir();
    let op = env.create_collection_json(json!({"name": "companies", "fields": [{"name": "name", "type": "string"}]}));
    assert!(op.ok(), "{}", op.error());
    serial
}

/// The fixture's `create_valid_model(id)`.
fn create_valid_model(id: &str) -> Value {
    json!({"id": id, "name": "ts/tyrec-1", "type": "recommendation", "collection": "companies"})
}
#[test]
fn AddModelSuccess() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model = create_valid_model("test_id");
    let mut model_data = get_onnx_model_archive();
    let mut result = env.personalization_manager().add_model(&mut model, "test_id", true, model_data);
    assert!(result.ok(), "{}", result.error());
    assert!(!result.get().empty());
}

#[test]
fn AddModelDuplicate() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model = create_valid_model("test_id");
    let mut model_data = get_onnx_model_archive();
    let mut result = env.personalization_manager().add_model(&mut model, "test_id", true, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut result1 = env.personalization_manager().add_model(&mut model, "test_id", true, "");
    assert!(!result1.ok());
    assert_eq!(result1.code(), 409);
    assert_eq!(result1.error(), "Model id already exists");
}

#[test]
fn GetModelSuccess() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model = create_valid_model("test_id");
    let mut model_data = get_onnx_model_archive();
    let mut result = env.personalization_manager().add_model(&mut model, "test_id", true, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut get_result = env.personalization_manager().get_model("test_id");
    assert!(get_result.ok(), "{}", get_result.error());
    assert_eq!(get_result.get()["id"], "test_id");
    assert_eq!(get_result.get()["name"], "ts/tyrec-1");
    assert_eq!(get_result.get()["type"], "recommendation");
    assert_eq!(get_result.get()["num_dim"], 256);
}

#[test]
fn GetModelNotFound() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut result = env.personalization_manager().get_model("nonexistent");
    assert!(!result.ok());
    assert_eq!(result.code(), 404);
    assert_eq!(result.error(), "Model not found");
}

#[test]
fn DeleteModelSuccess() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model = create_valid_model("test_id");
    let mut model_data = get_onnx_model_archive();
    let mut result = env.personalization_manager().add_model(&mut model, "test_id", true, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut delete_result = env.personalization_manager().delete_model("test_id");
    assert!(delete_result.ok(), "{}", delete_result.error());
    assert_eq!(delete_result.get()["id"], "test_id");
    assert_eq!(delete_result.get()["name"], "ts/tyrec-1");
    assert_eq!(delete_result.get()["type"], "recommendation");
    assert_eq!(delete_result.get()["num_dim"], 256);

    let mut get_result = env.personalization_manager().get_model("test_id");
    assert!(!get_result.ok());
    assert_eq!(get_result.code(), 404);
    assert_eq!(get_result.error(), "Model not found");
}

#[test]
fn DeleteModelNotFound() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut result = env.personalization_manager().delete_model("nonexistent");
    assert!(!result.ok());
    assert_eq!(result.code(), 404);
    assert_eq!(result.error(), "Model not found");
}

#[test]
fn GetAllModelsEmpty() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut result = env.personalization_manager().get_all_models();
    assert!(result.ok(), "{}", result.error());
    assert!(result.get().empty());
}

#[test]
fn GetAllModelsWithData() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model1 = create_valid_model("test_id1");
    let mut model2 = create_valid_model("test_id2");

    env.personalization_manager().add_model(&mut model1, "test_id1", true, get_onnx_model_archive());
    env.personalization_manager().add_model(&mut model2, "test_id2", true, get_onnx_model_archive());

    let mut result = env.personalization_manager().get_all_models();
    assert!(result.ok(), "{}", result.error());
    assert_eq!(result.get().size(), 2);
}

#[test]
fn UpdateModelSuccess() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model = create_valid_model("test_id");
    let mut add_result = env.personalization_manager().add_model(&mut model, "test_id", true, get_onnx_model_archive());
    assert!(add_result.ok(), "{}", add_result.error());

    let mut update = json!({});
    update["name"] = json!("ts/tyrec-1");
    let mut update_result = env.personalization_manager().update_model("test_id", update, "");
    assert!(update_result.ok(), "{}", update_result.error());
    assert_eq!(update_result.get()["name"], "ts/tyrec-1");
    assert_eq!(update_result.get()["type"], "recommendation");
    assert_eq!(update_result.get()["num_dim"], 256);
}

#[test]
fn UpdateModelNotFound() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut update = json!({});
    update["name"] = json!("ts/tyrec-1");
    let mut result = env.personalization_manager().update_model("nonexistent", update, "");
    assert!(!result.ok());
    assert_eq!(result.code(), 404);
    assert_eq!(result.error(), "Model not found");
}

#[test]
fn UpdateModelInvalidData() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model = create_valid_model("test_id");
    let mut model_data = get_onnx_model_archive();
    let mut result = env.personalization_manager().add_model(&mut model, "test_id", true, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut update = json!({});
    update["name"] = json!("invalid/name");
    let mut update_result = env.personalization_manager().update_model("test_id", update, "");
    assert!(!update_result.ok());
    assert_eq!(update_result.code(), 400);
    assert_eq!(update_result.error(), "Model namespace must be 'ts'.");
}
