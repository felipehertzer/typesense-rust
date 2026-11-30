//! v31 `test/personalization_search_test.cpp`, ported (see `src/lib.rs`).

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

const MOVIES: &str = r#"{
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
}"#;

/// The fixture's `SetUp`: the model `test_model`, the `movies` collection with two movies, the `test_event`
/// log rule and two clicks of `user123`; one personalization test at a time.
fn setup(env: &Env) -> (std::sync::MutexGuard<'static, ()>, Coll<'_>) {
    let serial = personalization_test_lock();
    env.use_fresh_model_dir();
    env.analytics().init(Some(env.analytics_events_store()), 5);
    env.analytics().set_rate_limit_enabled(false);
    let mut model_json =
        json!({"id": "test_model", "name": "ts/tyrec-1", "collection": "movies", "type": "recommendation"});
    let add = env.personalization_manager().add_model(&mut model_json, "test_model", true, get_onnx_model_archive());
    assert_eq!(add.error(), "");
    let op = env.create_collection_json(parse(MOVIES));
    assert!(op.ok(), "{}", op.error());
    let collection = env.get_collection("movies").expect("movies");
    let mut lines = vec![
        r#"{"title": "Inception", "description": "A thief who steals corporate secrets through the use of dream-sharing technology is given the inverse task of planting an idea into the mind of a CEO.", "genres": ["Action", "Adventure", "Sci-Fi"], "cast": ["Leonardo DiCaprio", "Joseph Gordon-Levitt", "Ellen Page"], "directors": ["Christopher Nolan"], "id": "0"}"#.to_string(),
        r#"{"title": "The Dark Knight", "description": "When the menace known as the Joker wreaks havoc and chaos on the people of Gotham, Batman must accept one of the greatest psychological and physical tests of his ability to fight injustice.", "genres": ["Action", "Crime", "Drama"], "cast": ["Christian Bale", "Heath Ledger", "Aaron Eckhart"], "directors": ["Christopher Nolan"], "id": "1"}"#.to_string(),
    ];
    let mut document = json!(null);
    let import = collection.add_many(&mut lines, &mut document, vec![Arg::from(UPSERT)]);
    assert_eq!(import["success"], json!(true), "{import}");
    let mut rule = json!({"name": "test_event", "type": "log", "collection": "movies", "event_type": "click"});
    let exists = |n: &str| env.mgr.get(n).is_some();
    let created = env.analytics().create_rule(&mut rule, false, true, Some(&exists));
    assert!(created.is_ok(), "{:?}", created.err());
    for doc_id in ["0", "1"] {
        let event =
            json!({"event_type": "click", "name": "test_event", "data": {"doc_id": doc_id, "user_id": "user123"}});
        env.analytics().add_external_event("127.0.0.1", &event).expect("event");
    }
    (serial, collection)
}
#[test]
fn ParseAndValidatePersonalizationQuery() {
    let env = Env::new();
    let (_serial, collection) = setup(&env);
    let model_id = "test_model";
    let store = ();

    let mut vector_query = vector_query_t::default();
    let mut filter_query = String::new();
    let mut is_wildcard_query = true;
    let mut personalization_user_id = ("user123").to_string();
    let mut personalization_model_id = ("test_model").to_string();
    let mut personalization_type = ("recommendation").to_string();
    let mut personalization_user_field = ("user_embedding").to_string();
    let mut personalization_item_field = ("item_embedding").to_string();
    let mut personalization_n_events = 10;
    let mut personalization_event_name = ("test_event").to_string();

    let mut result = collection.parse_and_validate_personalization_query(
        &personalization_user_id,
        &personalization_model_id,
        &personalization_type,
        &personalization_user_field,
        &personalization_item_field,
        personalization_n_events,
        &personalization_event_name,
        &mut vector_query,
        &mut filter_query,
        &mut is_wildcard_query,
    );
    assert_eq!(result.error(), "");
    assert!(result.ok(), "{}", result.error());
    assert_eq!(vector_query.values.size(), 256);
    assert_eq!(vector_query.field_name, personalization_item_field);
    assert_eq!(filter_query, "id:!=[1,0]");

    result = collection.parse_and_validate_personalization_query(
        "123",
        &personalization_model_id,
        &personalization_type,
        &personalization_user_field,
        &personalization_item_field,
        personalization_n_events,
        &personalization_event_name,
        &mut vector_query,
        &mut filter_query,
        &mut is_wildcard_query,
    );
    assert_eq!(result.error(), "No events found for the user.");
    assert!(!result.ok());

    result = collection.parse_and_validate_personalization_query(
        &personalization_user_id,
        &personalization_model_id,
        &personalization_type,
        &personalization_user_field,
        &personalization_item_field,
        personalization_n_events,
        "event_doesnt_exist",
        &mut vector_query,
        &mut filter_query,
        &mut is_wildcard_query,
    );
    assert_eq!(result.error(), "Rule not found");
    assert!(!result.ok());

    result = collection.parse_and_validate_personalization_query(
        &personalization_user_id,
        &personalization_model_id,
        &personalization_type,
        "does_not_exist",
        &personalization_item_field,
        personalization_n_events,
        &personalization_event_name,
        &mut vector_query,
        &mut filter_query,
        &mut is_wildcard_query,
    );
    assert_eq!(result.error(), "Document referenced in event does not contain a valid vector field.");
    assert!(!result.ok());
}
