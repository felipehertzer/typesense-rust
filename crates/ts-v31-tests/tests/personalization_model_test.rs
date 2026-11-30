//! v31 `test/personalization_model_test.cpp`, ported (see `src/lib.rs`): `PersonalizationModel::…` is
//! `personalization_model(&env)`, the tyrec archive is `get_onnx_model_archive()`.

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

/// The fixture's `get_invalid_onnx_model_archive()`: `tar -czf` of a `model.txt`.
fn get_invalid_onnx_model_archive() -> Vec<u8> {
    let dir =
        std::path::PathBuf::from(test_tmp_path(&format!("/personalization_model_test/invalid-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("model.txt"), "This is an invalid ONNX model content").expect("model.txt");
    let st = std::process::Command::new("tar")
        .arg("-czf")
        .arg(dir.join("model.tar.gz"))
        .arg("-C")
        .arg(&dir)
        .arg("model.txt")
        .status()
        .expect("tar");
    assert!(st.success());
    let data = std::fs::read(dir.join("model.tar.gz")).expect("archive");
    let _ = std::fs::remove_dir_all(&dir);
    data
}
#[test]
fn ValidateModelBasic() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut valid_model =
        json!({"id": "test-model", "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});

    let mut result = personalization_model(&env).validate_model(valid_model);
    assert_eq!(result.error(), "");
    assert!(result.ok(), "{}", result.error());
}

#[test]
fn ValidateModelMissingFields() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut invalid_model = json!({"name": "ts/tyrec-1", "collection": "companies"});

    let mut result = personalization_model(&env).validate_model(invalid_model);
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Missing or invalid 'id' field.");
}

#[test]
fn ValidateModelInvalidName() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut invalid_model =
        json!({"id": "test-model", "name": "invalid/tyrec-1", "collection": "companies", "type": "recommendation"});

    let mut result = personalization_model(&env).validate_model(invalid_model);
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Model namespace must be 'ts'.");
}

#[test]
fn ValidateModelInvalidType() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut invalid_model =
        json!({"id": "test-model", "name": "ts/tyrec-1", "collection": "companies", "type": "invalid"});

    let mut result = personalization_model(&env).validate_model(invalid_model);
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Invalid type. Must be either 'recommendation' or 'search'.");
}

#[test]
fn ValidateModelInvalidModelName() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut invalid_model =
        json!({"id": "test-model", "name": "ts/invalid-model", "collection": "companies", "type": "recommendation"});

    let mut result = personalization_model(&env).validate_model(invalid_model);
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(
        result.error(),
        "Invalid model name for type. Use 'tyrec-1' for recommendation and 'tyrec-2' for search."
    );
}

#[test]
fn GetModelSubdir() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut expected_path = (format!("{}{}{}", env.get_model_dir(), "/per_", model_id)).to_string();

    let mut result = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    assert_eq!(result, expected_path);
    assert!(path_exists(&result));
}

#[test]
fn DeleteModel() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();

    // Create a dummy file in the model directory
    std::fs::write(format!("{}{}", model_path, "/test.txt"), "").expect("file");

    let mut result = personalization_model(&env).delete_model(&model_id);
    assert!(result.ok(), "{}", result.error());
    assert!(!path_exists(&model_path));
}

#[test]
fn CreateModel() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    let mut model_data = get_onnx_model_archive();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});

    let mut result = personalization_model(&env).create_model(&model_id, model_json, model_data);
    assert!(result.ok(), "{}", result.error());
    assert!(path_exists(&model_path));
}

#[test]
fn CreateModelFailsWithInvalidArchive() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    let mut invalid_model_data = get_invalid_onnx_model_archive();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});

    let mut result = personalization_model(&env).create_model(&model_id, model_json, invalid_model_data);
    assert!(!result.ok());
    assert_eq!(result.code(), 400);
    assert_eq!(result.error(), "Missing the required model files in archive");
}

#[test]
fn UpdateModel() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    let mut model_data = get_onnx_model_archive();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});

    let mut updated_model_data = get_onnx_model_archive();
    let mut update_result = personalization_model(&env).update_model(&model_id, model_json, updated_model_data);
    assert!(update_result.ok(), "{}", update_result.error());
    assert!(path_exists(&model_path));
}

#[test]
fn EmbedRecommendations() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});
    let mut model_data = get_onnx_model_archive();
    let mut result = personalization_model(&env).create_model(&model_id, model_json, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    assert!(path_exists(&model_path));
    let mut model = personalization_model(&env).load(&model_id);
    let input_vector = vec![vec![1.0f32; 256]; 8];

    let user_mask = vec![1i64; 8];
    let embedding = model.embed_recommendations(&input_vector, &user_mask);
    assert!(embedding.success);
    assert_model_float(embedding.embedding[0], -0.10328025);
    assert_model_float(embedding.embedding[1], -0.10312808);
    assert_model_float(embedding.embedding[2], -0.088352792);
    assert_model_float(embedding.embedding[3], -0.045160018);
    assert_model_float(embedding.embedding[255], -0.050552275);
    assert_eq!(embedding.embedding.size(), 256);
}

#[test]
fn BatchEmbedRecommendations() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});
    let mut model_data = get_onnx_model_archive();
    let mut result = personalization_model(&env).create_model(&model_id, model_json, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    assert!(path_exists(&model_path));
    let mut model = personalization_model(&env).load(&model_id);
    let input_vector = vec![vec![vec![1.0f32; 256]; 8]; 2];

    let user_mask = vec![vec![1i64; 8]; 2];
    let embeddings = model.batch_embed_recommendations(&input_vector, &user_mask);
    assert_eq!(embeddings.size(), 2);
    assert!(embeddings[0].success);
    assert_model_float(embeddings[0].embedding[0], -0.10328025);
    assert_model_float(embeddings[0].embedding[1], -0.10312808);
    assert_model_float(embeddings[0].embedding[2], -0.088352792);
    assert_model_float(embeddings[0].embedding[3], -0.045160018);
    assert_model_float(embeddings[0].embedding[255], -0.050552275);
    assert_eq!(embeddings[0].embedding.size(), 256);
    assert!(embeddings[1].success);
    assert_model_float(embeddings[1].embedding[0], -0.10328025);
    assert_model_float(embeddings[1].embedding[1], -0.10312808);
    assert_model_float(embeddings[1].embedding[2], -0.088352792);
    assert_model_float(embeddings[1].embedding[3], -0.045160018);
    assert_model_float(embeddings[1].embedding[255], -0.050552275);
    assert_eq!(embeddings[1].embedding.size(), 256);
}

#[test]
fn EmbedUsers() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});
    let mut model_data = get_onnx_model_archive();
    let mut result = personalization_model(&env).create_model(&model_id, model_json, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    assert!(path_exists(&model_path));
    let mut model = personalization_model(&env).load(&model_id);
    let input_vector = vec!["Hello world".to_string(); 4];
    let embedding = model.embed_user(&input_vector);
    assert!(embedding.success);
    assert_eq!(embedding.embedding.size(), 256);
    assert_model_float(embedding.embedding[0], 0.0054538441);
    assert_model_float(embedding.embedding[1], 0.044301841);
    assert_model_float(embedding.embedding[2], -0.091164835);
    assert_model_float(embedding.embedding[3], -0.076299265);
    assert_model_float(embedding.embedding[255], 0.092341594);
}

#[test]
fn BatchEmbedUsers() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});
    let mut model_data = get_onnx_model_archive();
    let mut result = personalization_model(&env).create_model(&model_id, model_json, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    assert!(path_exists(&model_path));
    let mut model = personalization_model(&env).load(&model_id);
    let input_vector = vec![vec!["Hello world".to_string(); 4]; 2];
    let embeddings = model.batch_embed_users(&input_vector);
    assert_eq!(embeddings.size(), 2);
    assert!(embeddings[0].success);
    assert_eq!(embeddings[0].embedding.size(), 256);
    assert_model_float(embeddings[0].embedding[0], 0.0054538441);
    assert_model_float(embeddings[0].embedding[1], 0.044301841);
    assert_model_float(embeddings[0].embedding[2], -0.091164835);
    assert_model_float(embeddings[0].embedding[3], -0.076299265);
    assert_model_float(embeddings[0].embedding[255], 0.092341594);
    assert!(embeddings[1].success);
    assert_eq!(embeddings[1].embedding.size(), 256);
    assert_model_float(embeddings[1].embedding[0], 0.0054538441);
    assert_model_float(embeddings[1].embedding[1], 0.044301841);
    assert_model_float(embeddings[1].embedding[2], -0.091164835);
    assert_model_float(embeddings[1].embedding[3], -0.076299265);
    assert_model_float(embeddings[1].embedding[255], 0.092341594);
}

#[test]
fn EmbedItem() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});
    let mut model_data = get_onnx_model_archive();
    let mut result = personalization_model(&env).create_model(&model_id, model_json, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    assert!(path_exists(&model_path));
    let mut model = personalization_model(&env).load(&model_id);
    let input_vector = vec!["Hello world".to_string(); 4];
    let embedding = model.embed_item(&input_vector);
    assert!(embedding.success);
    assert_eq!(embedding.embedding.size(), 256);
    assert_model_float(embedding.embedding[0], 0.020180844);
    assert_model_float(embedding.embedding[1], 0.016092315);
    assert_model_float(embedding.embedding[2], -0.02253399);
    assert_model_float(embedding.embedding[3], 0.073433787);
    assert_model_float(embedding.embedding[255], 0.058315977);
}

#[test]
fn BatchEmbedItems() {
    let env = Env::new();
    let _serial = setup(&env);
    let store = ();

    let mut model_id = ("test-model").to_string();
    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "companies", "type": "recommendation"});
    let mut model_data = get_onnx_model_archive();
    let mut result = personalization_model(&env).create_model(&model_id, model_json, model_data);
    assert!(result.ok(), "{}", result.error());
    let mut model_path = (personalization_model(&env).get_model_subdir(&model_id)).to_string();
    assert!(path_exists(&model_path));
    let mut model = personalization_model(&env).load(&model_id);
    let input_vector = vec![vec!["Hello world".to_string(); 4]; 2];
    let embeddings = model.batch_embed_items(&input_vector);
    assert_eq!(embeddings.size(), 2);
    assert!(embeddings[0].success);
    assert_eq!(embeddings[0].embedding.size(), 256);
    assert_model_float(embeddings[0].embedding[0], 0.020180844);
    assert_model_float(embeddings[0].embedding[1], 0.016092315);
    assert_model_float(embeddings[0].embedding[2], -0.02253399);
    assert_model_float(embeddings[0].embedding[3], 0.073433787);
    assert_model_float(embeddings[0].embedding[255], 0.058315977);
    assert!(embeddings[1].success);
    assert_eq!(embeddings[1].embedding.size(), 256);
    assert_model_float(embeddings[1].embedding[0], 0.020180844);
    assert_model_float(embeddings[1].embedding[1], 0.016092315);
    assert_model_float(embeddings[1].embedding[2], -0.02253399);
    assert_model_float(embeddings[1].embedding[3], 0.073433787);
    assert_model_float(embeddings[1].embedding[255], 0.058315977);
}
