//! v31 `test/personalization_auto_embedding_test.cpp`, ported (see `src/lib.rs`): the manager is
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

#[test]
fn TestAutoEmbeddingFields() {
    let env = Env::new();
    let _serial = personalization_test_lock();
    env.use_fresh_model_dir();
    let store = ();
    let model_id = "test_model";

    env.personalization_manager().init(store);

    let mut model_json =
        json!({"id": model_id, "name": "ts/tyrec-1", "collection": "movies", "type": "recommendation"});

    let mut model_data = get_onnx_model_archive();

    let mut add_result = env.personalization_manager().add_model(&mut model_json, model_id, true, model_data);
    assert!(add_result.ok(), "{}", add_result.error());

    let mut collection_schema = parse(
        r#"{
        "name": "movies",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "description", "type": "string"},
            {"name": "genres", "type": "string[]"},
            {"name": "cast", "type": "string[]"},
            {"name": "directors", "type": "string[]"},
            {"name": "user_embedding", "type": "float[]", "embed": {
                "from": ["genres", "title", "cast", "directors"],
                "mapping": ["movie_genres", "movie_title", "actors", "directors"],
                "model_config": {
                    "model_name": "ts/tyrec-1",
                    "personalization_type": "recommendation",
                    "personalization_model_id": "test_model",
                    "personalization_embedding_type": "user"
                }
            }},
            {"name": "item_embedding", "type": "float[]", "embed": {
                "from": ["genres", "title", "cast", "directors"],
                "mapping": ["movie_genres", "movie_title", "actors", "directors"],
                "model_config": {
                    "model_name": "ts/tyrec-1",
                    "personalization_type": "recommendation",
                    "personalization_model_id": "test_model",
                    "personalization_embedding_type": "item"
                }
            }}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(collection_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut collection = env.get_collection("movies").unwrap();

    let mut fields = collection.get_fields();
    let mut has_user_embedding = false;
    let mut has_item_embedding = false;

    for field in fields.iter() {
        if field.name == "user_embedding" {
            has_user_embedding = true.clone();
            assert_eq!(field.embed["model_config"]["personalization_model_id"], model_id);
            assert_eq!(field.embed["model_config"]["personalization_embedding_type"], "user");
        }
        if field.name == "item_embedding" {
            has_item_embedding = true.clone();
            assert_eq!(field.embed["model_config"]["personalization_model_id"], model_id);
            assert_eq!(field.embed["model_config"]["personalization_embedding_type"], "item");
        }
    }

    assert!(has_user_embedding);
    assert!(has_item_embedding);

    let mut document = json!({});
    let mut json_lines: Vec<String> = strs(&[
        r#"{"title": "Inception", "description": "A thief who steals corporate secrets through the use of dream-sharing technology is given the inverse task of planting an idea into the mind of a CEO.", "genres": ["Action", "Adventure", "Sci-Fi"], "cast": ["Leonardo DiCaprio", "Joseph Gordon-Levitt", "Ellen Page"], "directors": ["Christopher Nolan"], "id": "0"}"#,
        r#"{"title": "The Dark Knight", "description": "When the menace known as the Joker wreaks havoc and chaos on the people of Gotham, Batman must accept one of the greatest psychological and physical tests of his ability to fight injustice.", "genres": ["Action", "Crime", "Drama"], "cast": ["Christian Bale", "Heath Ledger", "Aaron Eckhart"], "directors": ["Christopher Nolan"], "id": "1"}"#,
    ]);
    let mut import_op = collection.add_many(&mut json_lines, &mut document, vec![Arg::from((CREATE).clone())]);
    assert_eq!(import_op["success"], true);
    assert_eq!(import_op["num_imported"], 2);

    let mut id0_op = collection.doc_id_to_seq_id("0");
    assert!(id0_op.ok(), "{}", id0_op.error());
    let mut id1_op = collection.doc_id_to_seq_id("1");
    assert!(id1_op.ok(), "{}", id1_op.error());

    let mut document0 = json!({});
    let mut document1 = json!({});
    let mut doc_op = collection.get_document_from_store(id0_op.get(), &mut document0, false);
    assert!(doc_op.ok(), "{}", doc_op.error());
    assert_eq!(document0["user_embedding"].size(), 256);
    assert_eq!(document0["item_embedding"].size(), 256);

    doc_op = collection.get_document_from_store(id1_op.get(), &mut document1, false);
    assert!(doc_op.ok(), "{}", doc_op.error());
    assert_eq!(document1["user_embedding"].size(), 256);
    assert_eq!(document1["item_embedding"].size(), 256);

    let mut json_lines_updated: Vec<String> =
        strs(&[r#"{"title": "Changed Title", "id": "0"}"#, r#"{"title": "Changed Title", "id": "1"}"#]);

    let mut import_op_updated =
        collection.add_many(&mut json_lines_updated, &mut document, vec![Arg::from((UPDATE).clone())]);
    assert_eq!(import_op_updated["success"], true);
    assert_eq!(import_op_updated["num_imported"], 2);

    let mut id0_op_updated = collection.doc_id_to_seq_id("0");
    assert!(id0_op_updated.ok(), "{}", id0_op_updated.error());
    let mut id1_op_updated = collection.doc_id_to_seq_id("1");
    assert!(id1_op_updated.ok(), "{}", id1_op_updated.error());

    let mut document0_updated = json!({});
    let mut document1_updated = json!({});
    let mut doc_op_updated = collection.get_document_from_store(id0_op_updated.get(), &mut document0_updated, false);

    assert!(doc_op_updated.ok(), "{}", doc_op_updated.error());
    assert_eq!(document0_updated["user_embedding"].size(), 256);
    assert_eq!(document0_updated["item_embedding"].size(), 256);

    doc_op_updated = collection.get_document_from_store(id1_op_updated.get(), &mut document1_updated, false);
    assert!(doc_op_updated.ok(), "{}", doc_op_updated.error());
    assert_eq!(document1_updated["user_embedding"].size(), 256);
    assert_eq!(document1_updated["item_embedding"].size(), 256);

    let mut user_embeddings_different = false;
    for i in 0..document0["user_embedding"].size() {
        if document0["user_embedding"][i] != document0_updated["user_embedding"][i] {
            user_embeddings_different = true.clone();
            break;
        }
    }
    assert!(user_embeddings_different);

    // Compare item embeddings
    let mut item_embeddings_different = false;
    for i in 0..document0["item_embedding"].size() {
        if document0["item_embedding"][i] != document0_updated["item_embedding"][i] {
            item_embeddings_different = true.clone();
            break;
        }
    }
    assert!(item_embeddings_different);

    user_embeddings_different = false.clone();
    for i in 0..document1["user_embedding"].size() {
        if document1["user_embedding"][i] != document1_updated["user_embedding"][i] {
            user_embeddings_different = true.clone();
            break;
        }
    }
    assert!(user_embeddings_different);

    item_embeddings_different = false.clone();
    for i in 0..document1["item_embedding"].size() {
        if document1["item_embedding"][i] != document1_updated["item_embedding"][i] {
            item_embeddings_different = true.clone();
            break;
        }
    }
    assert!(item_embeddings_different);
}
