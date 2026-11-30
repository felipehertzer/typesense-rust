//! v31 `test/collection_manager_test.cpp`, ported (see `src/lib.rs`).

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

use ts_v31_tests::analytics_api::*;
use ts_v31_tests::*;

/// `CollectionManagerTest::setupCollection`: the synonym and curation sets `index`, then `collection1` from the
/// fixture's schema (returned with it).
fn setup(env: &Env) -> (Value, Coll<'_>) {
    env.synonym_manager().add_synonym_index("index", env.synonym_index("index"));
    env.curation_manager().add_curation_index("index", env.curation_index("index"));
    let schema = parse(
        r#"{
            "name": "collection1",
            "enable_nested_fields": true,
            "fields": [
                {"name": "title", "type": "string", "locale": "en"},
                {"name": "starring", "type": "string", "infix": true},
                {"name": "cast", "type": "string[]", "facet": true, "optional": true},
                {"name": ".*_year", "type": "int32", "facet": true, "optional": true},
                {"name": "location", "type": "geopoint", "optional": true, "track_missing_values": true},
                {"name": "not_stored", "type": "string", "optional": true, "index": false},
                {"name": "points", "type": "int32"},
                {"name": "person", "type": "object", "optional": true},
                {"name": "vec", "type": "float[]", "num_dim": 128, "optional": true},
                {"name": "product_id", "type": "string", "reference": "Products.product_id", "optional": true, "async_reference": true}
            ],
            "default_sorting_field": "points",
            "symbols_to_index":["+"],
            "token_separators":["-"],
            "synonym_sets": ["index"],
            "curation_sets": ["index"]
        }"#,
    );
    let op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    (schema, op.get())
}
#[test]
fn CollectionCreation() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    collection1 = env.get_collection("collection1").unwrap();
    assert!(collection1.is_some());

    let mut schema = collection1.get_schema();
    let mut facet_fields_expected: Vec<String> = strs(&["cast"]);

    assert_eq!(0, collection1.get_collection_id());
    assert_eq!(0, collection1.get_next_seq_id());
    assert_eq!(facet_fields_expected, collection1.get_facet_fields());
    // product_id_sequence_id is also included
    assert_eq!(3 as usize, collection1.get_sort_fields().size());
    assert_eq!("location", collection1.get_sort_fields()[0].name);
    assert_eq!("product_id_sequence_id", collection1.get_sort_fields()[1].name);
    assert_eq!("points", collection1.get_sort_fields()[2].name);
    assert_eq!(schema.size(), collection1.get_schema().size());
    assert_eq!("points", collection1.get_default_sorting_field());
    assert_eq!(false, schema["not_stored"].index);

    assert_eq!(1 as usize, collection1.get_reference_fields().size());
    assert_eq!("Products", collection1.get_reference_fields()["product_id"].collection);
    assert_eq!("product_id", collection1.get_reference_fields()["product_id"].field);

    // check storage as well
    let mut num_keys = 0;

    let mut expected: Vec<String> =
        strs(&["$CI", "$CM_collection1", "$CS_collection1", "$OISET_index", "$REFERENCED_INS", "$SI_index"]);
    for key in env.store_keys() {
        assert_eq!(expected[num_keys], key);
        num_keys += 1;
    }

    let mut collection_meta_json = String::new();
    let mut collection_meta = json!({});
    let mut next_seq_id = String::new();
    let mut next_collection_id = String::new();

    collection_meta_json = env.collection_meta("collection1");
    env.store_get(Collection::get_next_seq_id_key("collection1"), &mut next_seq_id);
    env.store_get(CollectionManager::NEXT_COLLECTION_ID_KEY, &mut next_collection_id);

    assert_eq!(6, num_keys);
    // we already call `collection1.get_next_seq_id` above, which is side-effecting
    assert_eq!(1, deserialize_uint32_t(next_seq_id));

    let mut expected_meta_json = parse(
        r#"
        {
          "created_at":1663234047,
          "default_sorting_field":"points",
          "enable_nested_fields":true,
          "fallback_field_type":"",
          "fields":[
            {
              "facet":false,
              "index":true,
              "infix":false,
              "locale":"en",
              "name":"title",
              "nested":false,
              "optional":false,
              "track_missing_values":false,
              "sort":false,
              "store":true,
              "type":"string",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":false,
              "index":true,
              "infix":true,
              "locale":"",
              "name":"starring",
              "nested":false,
              "optional":false,
              "track_missing_values":false,
              "sort":false,
              "store":true,
              "type":"string",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":true,
              "index":true,
              "infix":false,
              "locale":"",
              "name":"cast",
              "nested":false,
              "optional":true,
              "track_missing_values":false,
              "sort":false,
              "store":true,
              "type":"string[]",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":true,
              "index":true,
              "infix":false,
              "locale":"",
              "name":".*_year",
              "nested":false,
              "optional":true,
              "track_missing_values":false,
              "sort":true,
              "store":true,
              "type":"int32",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":false,
              "index":true,
              "infix":false,
              "locale":"",
              "name":"location",
              "nested":false,
              "optional":true,
              "track_missing_values":true,
              "sort":true,
              "store":true,
              "type":"geopoint",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":false,
              "index":false,
              "infix":false,
              "locale":"",
              "name":"not_stored",
              "nested":false,
              "optional":true,
              "track_missing_values":false,
              "sort":false,
              "store":true,
              "type":"string",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":false,
              "index":true,
              "infix":false,
              "locale":"",
              "name":"points",
              "nested":false,
              "optional":false,
              "track_missing_values":false,
              "sort":true,
              "store":true,
              "type":"int32",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":false,
              "index":true,
              "infix":false,
              "locale":"",
              "name":"person",
              "nested":true,
              "nested_array":2,
              "optional":true,
              "track_missing_values":false,
              "sort":false,
              "store":true,
              "type":"object",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":false,
              "hnsw_params": {"M": 16, "ef_construction": 200},
              "index":true,
              "infix":false,
              "locale":"",
              "name":"vec",
              "nested":false,
              "num_dim":128,
              "optional":true,
              "track_missing_values":false,
              "sort":false,
              "store":true,
              "type":"float[]",
              "vec_dist":"cosine",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "async_reference":true,
              "cascade_delete":true,
              "facet":false,
              "index":true,
              "infix":false,
              "locale":"",
              "name":"product_id",
              "nested":false,
              "optional":true,
              "track_missing_values":false,
              "sort":false,
              "store":true,
              "type":"string",
              "reference":"Products.product_id",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            },
            {
              "facet":false,
              "index":true,
              "infix":false,
              "locale":"",
              "name":"product_id_sequence_id",
              "nested":false,
              "optional":true,
              "track_missing_values":false,
              "sort":true,
              "store":true,
              "type":"int64",
              "range_index":false,
              "stem":false,
              "stem_dictionary": "",
              "truncate_len": 100
            }
          ],
          "id":0,
          "name":"collection1",
          "num_memory_shards":4,
          "symbols_to_index":[
            "+"
          ],
          "synonym_sets": ["index"],
          "curation_sets": ["index"],
          "token_separators":[
            "-"
          ]
        }
    "#,
    );

    let mut actual_json = parse(&collection_meta_json);
    expected_meta_json["created_at"] = json!(actual_json["created_at"]);

    assert_eq!(expected_meta_json.dump(), actual_json.dump());
    assert_eq!("1", next_collection_id);
}

#[test]
fn ParallelCollectionCreation() {
    let env = Env::new();
    let _ = setup(&env);
    std::thread::scope(|s| {
        for i in 0..10 {
            let env = &env;
            s.spawn(move || {
                let coll_json =
                    json!({"name": format!("parcoll{}", i + 1), "fields": [{"name": "title", "type": "string"}]});
                let coll_op = env.create_collection_json(coll_json);
                assert!(coll_op.ok(), "{}", coll_op.error());
            });
        }
    });
    let mut prev_id = i32::MAX as i64;
    for coll in env.get_collections().get() {
        // collections are sorted by ID, in descending order
        assert!((coll.get_collection_id() as i64) < prev_id);
        prev_id = coll.get_collection_id() as i64;
    }
}

#[test]
fn GCPEmbedderIsKeyedByRegion() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    // init_collection skips remote validation, so no network is needed
    let mut central_meta = parse(
        r#"{
        "name": "gcp_central", "id": 201, "created_at": 0, "default_sorting_field": "",
        "fields": [
            {"name": "title", "type": "string", "facet": false},
            {"name": "embedding", "type": "float[]", "facet": false, "num_dim": 768, "embed": {
                "from": ["title"],
                "model_config": {
                    "model_name": "gcp/gemini-embedding-001",
                    "project_id": "test-project",
                    "service_account": {"client_email": "sa@test-project.iam.gserviceaccount.com", "private_key": "dummy"}
                }
            }}
        ]
    }"#,
    );

    let mut west_meta = central_meta.clone();
    west_meta["name"] = json!("gcp_west");
    west_meta["id"] = json!(202);
    cxx_at(&mut west_meta["fields"], 1)["embed"]["model_config"]["region"] = json!("us-west1");

    let mut central_op = env.init_collection(&central_meta, 0);
    assert!(central_op.ok(), "{}", central_op.error());
    env.add_to_collections(central_op.get());

    let mut west_op = env.init_collection(&west_meta, 0);
    assert!(west_op.ok(), "{}", west_op.error());
    env.add_to_collections(west_op.get());

    let mut embedder_manager = env.embedder_manager();
    let mut central_config = central_meta["fields"][1]["embed"]["model_config"].clone();
    let mut west_config = west_meta["fields"][1]["embed"]["model_config"].clone();

    let mut central_embedder_op = embedder_manager.get_text_embedder_dims(&central_config, 768);
    let mut west_embedder_op = embedder_manager.get_text_embedder_dims(&west_config, 768);
    assert!(central_embedder_op.ok(), "{}", central_embedder_op.error());
    assert!(west_embedder_op.ok(), "{}", west_embedder_op.error());
    assert_ne!(central_embedder_op.get(), west_embedder_op.get());

    // no region and the default region share an embedder
    let mut explicit_central_config = central_config.clone();
    explicit_central_config["region"] = json!("us-central1");
    let mut explicit_central_embedder_op = embedder_manager.get_text_embedder_dims(&explicit_central_config, 768);
    assert!(explicit_central_embedder_op.ok(), "{}", explicit_central_embedder_op.error());
    assert_eq!(central_embedder_op.get(), explicit_central_embedder_op.get());
}

#[test]
fn ShouldInitCollection() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut collection_meta1 = parse(
        &"{\"name\": \"foobar\", \"id\": 100, \"fields\": [{\"name\": \"org\", \"type\": \"string\", \"facet\": false}, {\"name\": \"vector_field\", \"type\": \"float[]\", \"num_dim\": 128, \"facet\": false}], \"default_sorting_field\": \"foo\"}",
    );

    let mut init_op = env.init_collection(&collection_meta1, 100);
    assert!(init_op.ok(), "{}", init_op.error());
    let mut collection = init_op.get();
    assert_eq!("foobar", collection.get_name());
    assert_eq!(100, collection.get_collection_id());
    assert_eq!(2 as usize, collection.get_fields().size());
    assert_eq!("foo", collection.get_default_sorting_field());
    assert_eq!(0, collection.get_created_at());

    assert!(!collection.get_fields()[0].infix);
    assert!(!collection.get_fields()[0].sort);
    assert_eq!("", collection.get_fields()[0].locale);

    assert_eq!(128, collection.get_fields()[1].num_dim);

    // with non-default values

    let mut collection_meta2 = parse(
        &"{\"name\": \"foobar\", \"id\": 100, \"fields\": [{\"name\": \"org\", \"type\": \"string\", \"facet\": false, \"infix\": true, \"sort\": true, \"locale\": \"en\"}], \"created_at\": 12345,\"default_sorting_field\": \"foo\",\"symbols_to_index\": [\"+\"], \"token_separators\": [\"-\"]}",
    );

    init_op = env.init_collection(&collection_meta2, 100);
    assert!(init_op.ok(), "{}", init_op.error());
    collection = init_op.get();
    assert_eq!(12345, collection.get_created_at());

    assert_eq!(1 as usize, collection.get_token_separators().size());
    assert_eq!('-', collection.get_token_separators()[0]);

    assert_eq!(1 as usize, collection.get_symbols_to_index().size());
    assert_eq!('+', collection.get_symbols_to_index()[0]);

    assert!(collection.get_fields()[0].infix);
    assert!(collection.get_fields()[0].sort);
    assert_eq!("en", collection.get_fields()[0].locale);
}

#[test]
fn GetAllCollections() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut collection_vec = env.get_collections().get();
    assert_eq!(1 as usize, collection_vec.size());
    assert_eq!("collection1", collection_vec[0].get_name());

    // try creating one more collection
    let mut new_schema = parse(
        r#"{
        "name": "collection2",
        "fields": [
            {"name": "title", "type": "string", "locale": "en"},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    env.create_collection_json(new_schema.clone());
    collection_vec = env.get_collections().get();
    assert_eq!(2 as usize, collection_vec.size());

    // most recently created collection first
    assert_eq!("collection2", collection_vec[0].get_name());
    assert_eq!("collection1", collection_vec[1].get_name());

    env.drop_collection("collection2");
}

#[test]
fn RestoreRecordsOnRestart() {
    let mut env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut ov_manager = env.curation_manager();
    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut op = collection1.add(&json_line);
        if !op.ok() {}
        assert!(op.ok(), "{}", op.error());
    }

    // add some curations
    let mut curation_json_include =
        json!({"id": "include-rule", "rule": {"query": "in", "match": curation_t::MATCH_EXACT}});
    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("0");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    *cxx_at(&mut curation_json_include["includes"], 1) = json!({});
    cxx_at(&mut curation_json_include["includes"], 1)["id"] = json!("3");
    cxx_at(&mut curation_json_include["includes"], 1)["position"] = json!(2);

    let mut curation_include = curation_t::default();
    curation_t::parse(&curation_json_include, "", &mut curation_include);
    ov_manager.upsert_curation_item("index", &curation_json_include);

    let mut curation_json = json!({"id": "exclude-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});
    curation_json["excludes"] = json!(json!([]));
    *cxx_at(&mut curation_json["excludes"], 0) = json!({});
    cxx_at(&mut curation_json["excludes"], 0)["id"] = json!("4");

    *cxx_at(&mut curation_json["excludes"], 1) = json!({});
    cxx_at(&mut curation_json["excludes"], 1)["id"] = json!("11");

    let mut curation_exclude = curation_t::default();
    curation_t::parse(&curation_json, "", &mut curation_exclude);

    let mut curation_json_deleted =
        json!({"id": "deleted-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});

    curation_json_deleted["excludes"] = json!(json!([]));
    *cxx_at(&mut curation_json_deleted["excludes"], 0) = json!({});
    cxx_at(&mut curation_json_deleted["excludes"], 0)["id"] = json!("11");

    let mut curation_deleted = curation_t::default();
    curation_t::parse(&curation_json_deleted, "", &mut curation_deleted);

    ov_manager.upsert_curation_item("index", &curation_json);
    ov_manager.upsert_curation_item("index", &curation_json_deleted);

    ov_manager.delete_curation_item("index", "deleted-rule");

    // make some synonym operation
    assert!(
        env.synonym_manager()
            .upsert_synonym_item("index", parse(r#"{"id": "id1", "root": "smart phone", "synonyms": ["iphone"]}"#))
            .ok()
    );
    assert!(
        env.synonym_manager()
            .upsert_synonym_item(
                "index",
                parse(r#"{"id": "id2", "root": "mobile phone", "synonyms": ["samsung phone"]}"#)
            )
            .ok()
    );
    assert!(
        env.synonym_manager()
            .upsert_synonym_item("index", parse(r#"{"id": "id3", "synonyms": ["football", "foot ball"]}"#))
            .ok()
    );

    env.synonym_manager().delete_synonym_item("index", "id2");

    let mut search_fields: Vec<String> = strs(&["starring", "title"]);
    let mut facets: Vec<String> = vec![];

    let mut results =
        search!(collection1, "thomas", search_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    let mut schema = collection1.get_schema();
    assert_eq!(schema.count("product_id_sequence_id"), 1);

    let mut products_schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string"},
                    {"name": "product_description", "type": "string"}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(products_schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut async_ref_fields = collection_create_op.get().get_async_referenced_ins();
    assert_eq!(1 as usize, async_ref_fields.size());
    assert_eq!(1, async_ref_fields.count("product_id"));
    assert_eq!(1 as usize, async_ref_fields["product_id"].size());
    assert_eq!("collection1", async_ref_fields["product_id"].begin().collection);
    assert_eq!("product_id", async_ref_fields["product_id"].begin().field);

    // recreate collection manager to ensure that it restores the records from the disk backed store
    drop(collection_create_op);
    drop(collection1);
    env.restart();
    let ov_manager = env.curation_manager();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}

    assert!(load_op.ok(), "{}", load_op.error());

    let mut collection1 = env.get_collection("collection1").unwrap();
    assert!(collection1.is_some());

    let mut facet_fields_expected: Vec<String> = strs(&["cast"]);

    assert_eq!(0, collection1.get_collection_id());
    assert_eq!(18, collection1.get_next_seq_id());
    assert_eq!(facet_fields_expected, collection1.get_facet_fields());
    // product_id_sequence_id is also included
    assert_eq!(3 as usize, collection1.get_sort_fields().size());
    assert_eq!("location", collection1.get_sort_fields()[0].name);
    assert_eq!("product_id_sequence_id", collection1.get_sort_fields()[1].name);
    assert_eq!("points", collection1.get_sort_fields()[2].name);
    assert_eq!(schema.size(), collection1.get_schema().size());
    assert_eq!("points", collection1.get_default_sorting_field());

    assert_eq!(1 as usize, collection1.get_reference_fields().size());
    assert_eq!("Products", collection1.get_reference_fields()["product_id"].collection);
    assert_eq!("product_id", collection1.get_reference_fields()["product_id"].field);

    let mut restored_schema = collection1.get_schema();
    assert_eq!(true, restored_schema["cast"].optional);
    assert_eq!(true, restored_schema["cast"].facet);
    assert_eq!(false, restored_schema["title"].facet);
    assert_eq!(false, restored_schema["title"].optional);
    assert_eq!(false, restored_schema["not_stored"].index);
    assert!(restored_schema["person"].nested);
    assert_eq!(2, restored_schema["person"].nested_array);
    assert_eq!(128, restored_schema["vec"].num_dim);
    assert_eq!(restored_schema.count("product_id_sequence_id"), 1);

    assert!(collection1.get_enable_nested_fields());

    assert_eq!(2 as usize, ov_manager.list_curation_items("index", 0, 0).get().size());
    assert_eq!("exclude-rule", ov_manager.list_curation_items("index", 0, 0).get()[0]["id"].s());
    assert_eq!("include-rule", ov_manager.list_curation_items("index", 0, 0).get()[1]["id"].s());

    let mut synonym_index = env.synonym_manager().get_synonym_index("index").get();
    let mut synonyms = synonym_index.get_synonyms().get();

    assert_eq!("id1", synonyms[0].id);
    assert_eq!(2 as usize, synonyms[0].root.size());
    assert_eq!(1 as usize, synonyms[0].synonyms.size());

    assert_eq!("id3", synonyms[1].id);
    assert_eq!(0 as usize, synonyms[1].root.size());
    assert_eq!(2 as usize, synonyms[1].synonyms.size());

    assert_eq!(1 as usize, collection1.get_token_separators().size());
    assert_eq!('-', collection1.get_token_separators()[0]);

    assert_eq!(1 as usize, collection1.get_symbols_to_index().size());
    assert_eq!('+', collection1.get_symbols_to_index()[0]);

    results =
        search!(collection1, "thomas", search_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    async_ref_fields = env.get_collection("Products").unwrap().get_async_referenced_ins();
    assert_eq!(1 as usize, async_ref_fields.size());
    assert_eq!(1, async_ref_fields.count("product_id"));
    assert_eq!(1 as usize, async_ref_fields["product_id"].size());
    assert_eq!("collection1", async_ref_fields["product_id"].begin().collection);
    assert_eq!("product_id", async_ref_fields["product_id"].begin().field);
}

#[test]
fn VerifyEmbeddedParametersOfScopedAPIKey() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("year", field_types::INT32, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Tom Sawyer");
    doc1["year"] = json!(1876);
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Tom Sawyer");
    doc2["year"] = json!(1922);
    doc2["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(coll1, "*", ["title"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("collection").to_string(), ("coll1").into());
    req_params.insert(("q").to_string(), ("*").into());

    let mut embedded_params = json!({});
    embedded_params["filter_by"] = json!("points: 200");

    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // existing filter should be augmented
    req_params.clear();
    req_params.insert(("collection").to_string(), ("coll1").into());
    req_params.insert(("filter_by").to_string(), ("year: 1922").into());
    req_params.insert(("q").to_string(), ("*").into());

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);

    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("(year: 1922) && (points: 200)", req_params["filter_by"]);

    env.drop_collection("coll1");
}

#[test]
fn QuerySuggestionsShouldBeTrimmed() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("year", field_types::INT32, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Tom Sawyer");
    doc1["year"] = json!(1876);
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    env.set_search_analytics(true);

    let mut analytics_rule = parse(
        r#"{
        "rule_tag": "top_search_queries",
        "type": "popular_queries",
        "name": "coll_search",
        "collection": "coll1",
        "event_type": "search",
        "params": {
            "limit": 100,
            "destination_collection": "top_queries"
        }
    }"#,
    );

    let mut create_op = AnalyticsManager(&env).create_rule(&mut analytics_rule, false, true, false);
    assert_eq!("", create_op.error());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut embedded_params = json!({});
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("collection").to_string(), ("coll1").into());
    req_params.insert(("q").to_string(), (" tom ").into());
    req_params.insert(("query_by").to_string(), ("title").into());

    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    json_res.clear();
    req_params.insert(("q").to_string(), ("  ").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    // check that suggestions have been trimmed
    // let mut popular_queries = AnalyticsManager(&env).get_popular_queries();
    // assert_eq!(2 as usize, popular_queries["top_queries"].get_user_prefix_queries()[""].size());
    // assert_eq!("tom", popular_queries["top_queries"].get_user_prefix_queries()[""][0].query);
    // assert_eq!("", popular_queries["top_queries"].get_user_prefix_queries()[""][1].query);

    env.drop_collection("coll1");
}

#[test]
fn CollectionPreprocessesConversationResultDocs() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut conversation_schema = parse(
        r#"{
        "name": "conversation_docs",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "brand", "type": "string", "facet": true},
            {"name": "points", "type": "int32"},
            {"name": "embedding", "type": "float[]", "num_dim": 2}
        ],
        "default_sorting_field": "points"
    }"#,
    );

    let mut create_op = env.create_collection_json(conversation_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut conversation_coll = create_op.get();

    assert!(
        conversation_coll
            .add(
                r#"{
        "id": "1",
        "title": "duck story",
        "brand": "acme",
        "points": 30,
        "embedding": [0.1, 0.2]
    }"#
            )
            .ok()
    );
    assert!(
        conversation_coll
            .add(
                r#"{
        "id": "2",
        "title": "duck facts",
        "brand": "acme",
        "points": 20,
        "embedding": [0.2, 0.3]
    }"#
            )
            .ok()
    );
    assert!(
        conversation_coll
            .add(
                r#"{
        "id": "3",
        "title": "duck recipes",
        "brand": "beta",
        "points": 10,
        "embedding": [0.3, 0.4]
    }"#
            )
            .ok()
    );

    let mut req_params = params(&[
        (&*("collection"), &*("conversation_docs")),
        (&*("q"), &*("duck")),
        (&*("query_by"), &*("title")),
        (&*("group_by"), &*("brand")),
        (&*("group_limit"), &*("2")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut results = parse(&json_res);
    assert_eq!(2 as usize, results["grouped_hits"].size());
    assert!(results["grouped_hits"][0]["hits"][0]["document"].contains("embedding"));

    let mut conversation_result_docs = json!([]);
    for grouped_hit in results["grouped_hits"].iter() {
        let mut group_docs = conversation_coll.preprocess_result_docs_for_conversation(&grouped_hit["hits"]);
        conversation_result_docs.as_array_mut().unwrap().extend(group_docs.as_array().cloned().unwrap_or_default());
    }

    assert_eq!(3 as usize, conversation_result_docs.size());
    assert_eq!("1", conversation_result_docs[0]["id"]);
    assert_eq!("2", conversation_result_docs[1]["id"]);
    assert_eq!("3", conversation_result_docs[2]["id"]);
    assert!(!conversation_result_docs[0].contains("embedding"));
    assert!(!conversation_result_docs[1].contains("embedding"));
    assert!(!conversation_result_docs[2].contains("embedding"));
}

#[test]
fn PreprocessUnionHitsForConversation() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut schema_a = parse(
        r#"{
        "name": "union_docs_a",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "points", "type": "int32"},
            {"name": "embedding", "type": "float[]", "num_dim": 2}
        ],
        "default_sorting_field": "points"
    }"#,
    );

    let mut schema_b = parse(
        r#"{
        "name": "union_docs_b",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "points", "type": "int32"},
            {"name": "embedding", "type": "float[]", "num_dim": 2}
        ],
        "default_sorting_field": "points"
    }"#,
    );

    let mut coll_a = env.create_collection_json(schema_a.clone()).get();
    let mut coll_b = env.create_collection_json(schema_b.clone()).get();

    assert!(
        coll_a
            .add(
                r#"{
        "id": "a1", "title": "duck story", "points": 30, "embedding": [0.1, 0.2]
    }"#
            )
            .ok()
    );
    assert!(
        coll_b
            .add(
                r#"{
        "id": "b1", "title": "duck facts", "points": 20, "embedding": [0.2, 0.3]
    }"#
            )
            .ok()
    );

    // hits from a grouped_hits entry: each hit carries its source collection
    let mut union_hits = json!([]);
    union_hits.push_back(json!({"collection": "union_docs_a", "document": {"id": "a1", "title": "duck story", "points": 30, "embedding": [0.1, 0.2]}}));
    union_hits.push_back(json!({"collection": "union_docs_b", "document": {"id": "b1", "title": "duck facts", "points": 20, "embedding": [0.2, 0.3]}}));
    // hit without a collection field should be kept as-is (the raw document)
    union_hits.push_back(json!({"document": {"id": "x1", "title": "orphan"}}));
    // hit whose collection does not exist should be dropped
    union_hits.push_back(json!({"collection": "missing_coll", "document": {"id": "m1", "title": "missing"}}));

    let mut result_docs = env.preprocess_union_hits_for_conversation(&union_hits);

    assert_eq!(3 as usize, result_docs.size());

    let mut docs_by_id: std::collections::BTreeMap<String, Value> = Default::default();
    for doc in result_docs.iter() {
        docs_by_id.insert((doc["id"].s()).to_string(), doc.clone());
    }
    assert_eq!(1, docs_by_id.count("a1"));
    assert_eq!(1, docs_by_id.count("b1"));
    assert_eq!(1, docs_by_id.count("x1"));
    assert_eq!(0, docs_by_id.count("m1"));

    // embedding is stripped for hits routed through a known collection
    assert!(!docs_by_id["a1"].contains("embedding"));
    assert!(!docs_by_id["b1"].contains("embedding"));

    // non-array input returns empty array
    let mut empty_result = env.preprocess_union_hits_for_conversation(json!({}));
    assert!(empty_result.is_array());
    assert_eq!(0 as usize, empty_result.size());
}

#[test]
fn NoHitsQueryAggregation() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("year", field_types::INT32, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    let mut nohits_fields: Vec<F> = vec![
        field!("q", field_types::STRING, false, false, true, "", -1, 1),
        field!("count", field_types::INT32, false),
    ];
    env.create_collection("nohits_queries", 1, &nohits_fields, "count").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Tom Sawyer");
    doc1["year"] = json!(1876);
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    env.set_search_analytics(true);

    let mut analytics_rule = parse(
        r#"{
        "name": "nohits_search_queries",
        "type": "nohits_queries",
        "collection": "coll1",
        "event_type": "search",
        "rule_tag": "nohits_queries",
        "params": {
            "limit": 100,
            "destination_collection": "nohits_queries",
            "capture_search_requests": true
        }
    }"#,
    );

    let mut create_op = AnalyticsManager(&env).create_rule(&mut analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut embedded_params = json!({});
    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("collection").to_string(), ("coll1").into());
    req_params.insert(("q").to_string(), ("foobarbaz").into());
    req_params.insert(("query_by").to_string(), ("title").into());
    req_params.insert(("x-typesense-user-id").to_string(), ("user1").into());

    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    assert_eq!(1, SearchAnalytics(&env).get_nohits_prefix_queries_size());

    env.drop_collection("coll1");
}

#[test]
fn RestoreAutoSchemaDocsOnRestart() {
    let mut env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let infile = fixture_lines("test/optional_fields.jsonl");
    let mut fields: Vec<F> = vec![field!("max", field_types::INT32, false)];

    let coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "max",
            vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
        )
        .get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut document = parse(&json_line);
        let mut add_op = coll1.add(document.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    assert_eq!(1, coll1.get_collection_id());
    assert_eq!(3 as usize, coll1.get_sort_fields().size());

    // index a document with a 2 bad field values with COERCE_OR_DROP setting
    // `title` is an integer and `average` is a string
    let mut doc_json = r#"{"title": 12345, "max": 25, "scores": [22, "how", 44],
                        "average": "bad data", "is_valid": true}"#;

    let mut add_op = coll1.add_with(&doc_json, CREATE, "", DIRTY_VALUES::COERCE_OR_DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut schema = collection1.get_schema();

    // create a new collection manager to ensure that it restores the records from the disk backed store

    drop(coll1);
    drop(collection1);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}

    assert!(load_op.ok(), "{}", load_op.error());

    let mut restored_coll = env.get_collection("coll1").unwrap();
    assert!(restored_coll.is_some());

    let mut facet_fields_expected: Vec<String> = strs(&[]);
    let mut restored_schema = restored_coll.get_schema();

    assert_eq!(1, restored_coll.get_collection_id());
    assert_eq!(7, restored_coll.get_next_seq_id());
    assert_eq!(7, restored_coll.get_num_documents());
    assert_eq!(facet_fields_expected, restored_coll.get_facet_fields());
    assert_eq!(3 as usize, restored_coll.get_sort_fields().size());
    assert_eq!("average", restored_coll.get_sort_fields()[0].name);
    assert_eq!("is_valid", restored_coll.get_sort_fields()[1].name);
    assert_eq!("max", restored_coll.get_sort_fields()[2].name);

    // ensures that the "id" field is not added to the schema
    assert_eq!(6 as usize, restored_schema.size());

    assert_eq!("max", restored_coll.get_default_sorting_field());

    assert_eq!(1, restored_schema.count("title"));
    assert_eq!(1, restored_schema.count("max"));
    assert_eq!(1, restored_schema.count("description"));
    assert_eq!(1, restored_schema.count("scores"));
    assert_eq!(1, restored_schema.count("average"));
    assert_eq!(1, restored_schema.count("is_valid"));

    // all detected schema are optional fields, while defined schema is not

    for a_field in restored_schema.iter() {
        if a_field.name == "max" {
            assert!(!a_field.optional);
        } else {
            assert!(a_field.optional);
        }
    }

    // try searching for record with bad data
    let mut results =
        search!(restored_coll, "12345", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1 as usize, results["hits"].size());

    // int to string conversion should be done for `title` while `average` field must be dropped
    assert_eq!("12345", results["hits"][0]["document"]["title"].s());
    assert_eq!(0, results["hits"][0]["document"].count("average"));

    assert_eq!(2 as usize, results["hits"][0]["document"]["scores"].size());
    assert_eq!(22, results["hits"][0]["document"]["scores"][0]);
    assert_eq!(44, results["hits"][0]["document"]["scores"][1]);

    // try sorting on `average`, a field that not all records have
    assert_eq!(7, restored_coll.get_num_documents());

    sort_fields = vec![sort_by("average", "DESC")];
    results =
        search!(restored_coll, "*", ["title"], "", EMPTY, sort_fields.clone(), [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(7 as usize, results["hits"].size());

    env.drop_collection("coll1");
    env.drop_collection("coll1");
}

#[test]
fn RestoreRemoteEmbeddingFieldWithoutEndpointValidation() {
    let mut env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut coll_json = parse(
        r#"{
        "name": "coll_embed",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );
    let mut create_op = env.create_collection_json(coll_json.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut collection_meta_json = String::new();
    assert_eq!(StoreStatus::FOUND, env.store_get(Collection::get_meta_key("coll_embed"), &mut collection_meta_json));
    let mut collection_meta = parse(&collection_meta_json);

    let mut embedding_field = parse(
        r#"{
        "name": "embedding",
        "type": "float[]",
        "facet": false,
        "optional": true,
        "index": true,
        "num_dim": 4,
        "embed": {
            "from": ["title"],
            "model_config": {
                "model_name": "openai/unreachable-model",
                "api_key": "dummy-key",
                "url": "http://localhost:1"
            }
        }
    }"#,
    );

    collection_meta[Collection::COLLECTION_SEARCH_FIELDS_KEY].push_back(embedding_field.clone());
    assert!(env.store_insert(Collection::get_meta_key("coll_embed"), collection_meta.dump()));

    drop(create_op);
    drop(schema);
    drop(collection1);
    env.restart();

    let mut restored_collection = env.get_collection("coll_embed").unwrap();
    assert!(restored_collection.is_some());
    assert_eq!(1, restored_collection.get_schema().count("embedding"));
    assert_eq!(1, restored_collection.get_embedding_fields().count("embedding"));
    assert_eq!(4, restored_collection.get_embedding_fields()["embedding"].num_dim);

    let mut model_config = embedding_field["embed"]["model_config"].clone();
    let mut embedder_op = env.embedder_manager().get_text_embedder_dims(&model_config, 4);
    assert!(embedder_op.ok(), "{}", embedder_op.error());
    assert!(embedder_op.get().is_remote());
    assert_eq!(4, embedder_op.get().get_num_dim());

    env.drop_collection("coll_embed");
}

#[test]
fn RestorePresetsOnRestart() {
    let mut env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut preset_value = parse(
        r#"
        {"q":"*", "per_page": "12"}
    "#,
    );

    env.upsert_preset("single_preset", &preset_value);

    // create a new collection manager to ensure that it restores the records from the disk backed store

    drop(schema);
    drop(collection1);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}

    assert!(load_op.ok(), "{}", load_op.error());

    let mut preset = json!({});
    env.get_preset("single_preset", &mut preset);
    assert_eq!("*", preset["q"].s());

    env.drop_collection("coll1");
    env.drop_collection("coll1");
}

#[test]
fn RestoreNestedDocsOnRestart() {
    let mut env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "details", "type": "object[]" },
          {"name": "company.name", "type": "string" },
          {"name": "person", "type": "object"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "details": [{"tags": ["foobar"]}],
        "company": {"name": "Foobar Corp"},
        "person": {"first_name": "Foobar"}
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut res_op =
        search!(coll1, "foobar", ["details"], "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    res_op =
        search!(coll1, "foobar", ["company.name"], "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    res_op = search!(coll1, "foobar", ["person"], "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    // create a new collection manager to ensure that it restores the records from the disk backed store

    drop(op);
    drop(coll1);
    drop(schema);
    drop(collection1);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}

    assert!(load_op.ok(), "{}", load_op.error());

    let mut restored_coll = env.get_collection("coll1").unwrap();
    assert!(restored_coll.is_some());

    res_op =
        search!(restored_coll, "foobar", ["details"], "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    res_op = search!(
        restored_coll,
        "foobar",
        ["company.name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true]
    );
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    res_op =
        search!(restored_coll, "foobar", ["person"], "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    env.drop_collection("coll1");
    env.drop_collection("coll1");
}

#[test]
fn RestoreCoercedDocValuesOnRestart() {
    let mut env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "product", "type": "object" },
          {"name": "product.price", "type": "int64" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "product": {"price": 45.78}
    }"#,
    );

    let mut create_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut res_op =
        search!(coll1, "*", EMPTY, "product.price:>0", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    // create a new collection manager to ensure that it restores the records from the disk backed store

    drop(op);
    drop(coll1);
    drop(schema);
    drop(collection1);
    env.restart();
    let load_op: Op<bool> = Op::ok_with(true);

    if !load_op.ok() {}

    assert!(load_op.ok(), "{}", load_op.error());

    let mut restored_coll = env.get_collection("coll1").unwrap();
    assert!(restored_coll.is_some());

    res_op = search!(
        restored_coll,
        "*",
        EMPTY,
        "product.price:>0",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true]
    );
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    env.drop_collection("coll1");
    env.drop_collection("coll1");
}

#[test]
fn DropCollectionCleanly() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut json_line = String::new();

    for json_line in infile.iter() {
        collection1.add(&json_line);
    }

    assert!(env.get_collection_with_id(0).is_some());
    assert!(env.get_collection("collection1").is_some());

    env.drop_collection("collection1");

    let synonymIndexManager = env.synonym_manager();
    synonymIndexManager.remove_synonym_index("index");

    let CurationIndexManager = env.curation_manager();
    CurationIndexManager.remove_curation_index("index");

    let mut num_keys = 0;

    let mut expected: Vec<String> = strs(&["$CI", "$REFERENCED_INS"]);
    for key in env.store_keys() {
        assert_eq!(expected[num_keys], key);
        num_keys += 1;
    }

    assert_eq!(2, num_keys);

    assert!(env.get_collection("collection1").is_none());
    assert!(env.get_collection_with_id(0).is_none());
    assert_eq!(1, env.get_next_collection_id());
}

#[test]
fn AuthWithMultiSearchKeys() {
    let env = Env::new();
    let _ = setup(&env);
    let st = env.server();
    let key1 =
        ts_auth::ApiKey::new("api_key", "some key", vec!["documents:create".into()], vec!["foo".into()], 64723363199);
    assert!(st.auth.create_key(key1).is_ok());
    // empty req auth key (present in header / GET param)
    assert!(env.auth_key_matches("", "documents:create", &[ts_auth::CollectionKey::new("foo", "api_key")]));
    // should work with bootstrap key
    assert!(env.auth_key_matches("", "documents:create", &[ts_auth::CollectionKey::new("foo", "auth_key")]));
    // bad key
    assert!(!env.auth_key_matches("", "documents:create", &[ts_auth::CollectionKey::new("foo", "")]));
}

#[test]
fn Symlinking() {
    let mut env = Env::new();
    let _ = setup(&env);
    // try resolving on a blank slate
    let collection_option = env.resolve_symlink("collection");
    assert!(!collection_option.ok());
    assert_eq!(404, collection_option.code());
    assert_eq!(0, env.get_symlinks().len());

    // symlink name cannot be the same as an existing collection
    let inserted = env.upsert_symlink("collection1", "collection_2018");
    assert!(!inserted.ok());
    assert_eq!("Name `collection1` conflicts with an existing collection name.", inserted.error());

    // insert a symlink
    assert!(env.upsert_symlink("collection_link", "collection_2018").ok());
    let collection_option = env.resolve_symlink("collection_link");
    assert!(collection_option.ok());
    assert_eq!("collection_2018", collection_option.get());

    // let's try inserting another symlink
    env.upsert_symlink("company", "company_2018");
    let collection_option = env.resolve_symlink("company");
    assert!(collection_option.ok());
    assert_eq!("company_2018", collection_option.get());
    assert_eq!(2, env.get_symlinks().len());

    // update existing symlink
    assert!(env.upsert_symlink("company", "company_2019").ok());
    assert_eq!("company_2019", env.resolve_symlink("company").get());

    // add and update a symlink against an existing collection
    assert!(env.upsert_symlink("collection1_link", "collection1").ok());
    assert_eq!("collection1", env.resolve_symlink("collection1_link").get());

    // try to drop a collection using the alias `collection1_link`
    assert!(env.drop_collection("collection1_link").ok());

    // try to list collections now
    let summaries = env.get_collection_summaries(0, 0, &[]).get();
    assert_eq!(0, summaries.size());

    // remap alias to another non-existing collection
    assert!(env.upsert_symlink("collection1_link", "collection2").ok());
    assert_eq!("collection2", env.resolve_symlink("collection1_link").get());

    // remove link
    let _ = env.mgr.delete_symlink("collection");
    let collection_option = env.resolve_symlink("collection");
    assert!(!collection_option.ok());
    assert_eq!(404, collection_option.code());

    // try adding a few more symlinks
    env.upsert_symlink("company_1", "company_2018");
    env.upsert_symlink("company_2", "company_2019");
    env.upsert_symlink("company_3", "company_2020");

    // should be able to restore state on init
    env.restart();
    assert_eq!("company_2019", env.resolve_symlink("company").get());
    assert_eq!("company_2018", env.resolve_symlink("company_1").get());
    assert_eq!("company_2020", env.resolve_symlink("company_3").get());
}

#[test]
fn LoadMultipleCollections() {
    let mut env = Env::new();
    for i in 0..100 {
        let schema = vec![
            field!("title", field_types::STRING, false),
            field!("starring", field_types::STRING, false),
            field!("cast", field_types::STRING_ARRAY, true, true),
            field!(".*_year", field_types::INT32, true, true),
            field!("location", field_types::GEOPOINT, false, true, true),
            field!("points", field_types::INT32, false),
        ];
        env.create_collection(&format!("collection{i}"), 4, &schema, "points").get();
    }
    assert_eq!(100, env.get_collections().get().len());
    env.restart();
    assert_eq!(100, env.get_collections().get().len());
    for i in 0..100 {
        env.drop_collection(&format!("collection{i}"));
    }
}

#[test]
fn ParseSortByClause() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut sort_fields: Vec<SortBy> = vec![];
    let mut sort_by_parsed = parse_sort_by_str("points:desc,loc(24.56,10.45):ASC", &mut sort_fields);
    assert!(sort_by_parsed);

    assert_eq!("points", sort_fields[0].name);
    assert_eq!("DESC", sort_fields[0].order);

    assert_eq!("loc(24.56,10.45)", sort_fields[1].name);
    assert_eq!("ASC", sort_fields[1].order);

    sort_fields.clear();

    sort_by_parsed = parse_sort_by_str(" points:desc , loc(24.56,10.45):ASC", &mut sort_fields);
    assert!(sort_by_parsed);

    assert_eq!("points", sort_fields[0].name);
    assert_eq!("DESC", sort_fields[0].order);

    assert_eq!("loc(24.56,10.45)", sort_fields[1].name);
    assert_eq!("ASC", sort_fields[1].order);

    sort_fields.clear();

    sort_by_parsed = parse_sort_by_str(" loc(24.56,10.45):ASC, points: desc ", &mut sort_fields);
    assert!(sort_by_parsed);

    assert_eq!("loc(24.56,10.45)", sort_fields[0].name);
    assert_eq!("ASC", sort_fields[0].order);

    assert_eq!("points", sort_fields[1].name);
    assert_eq!("DESC", sort_fields[1].order);

    sort_fields.clear();
    sort_by_parsed =
        parse_sort_by_str(" location(48.853, 2.344, exclude_radius: 2mi):asc,popularity:desc", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("location(48.853, 2.344, exclude_radius: 2mi)", sort_fields[0].name);
    assert_eq!("ASC", sort_fields[0].order);

    sort_fields.clear();
    sort_by_parsed =
        parse_sort_by_str(" location(48.853, 2.344, precision: 2mi):asc,popularity:desc", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("location(48.853, 2.344, precision: 2mi)", sort_fields[0].name);
    assert_eq!("ASC", sort_fields[0].order);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str(" _text_match(buckets: 10):ASC, points:desc ", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("_text_match(buckets: 10)", sort_fields[0].name);
    assert_eq!("ASC", sort_fields[0].order);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval(brand:nike && foo:bar):DESC,points:desc ", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("_eval", sort_fields[0].name);
    assert!(!sort_fields[0].eval_expressions.empty());
    assert_eq!("brand:nike && foo:bar", sort_fields[0].eval_expressions[0]);
    assert_eq!(1 as usize, sort_fields[0].eval_scores.size());
    assert_eq!(1, sort_fields[0].eval_scores[0]);
    assert_eq!("DESC", sort_fields[0].order);
    assert_eq!("points", sort_fields[1].name);
    assert_eq!("DESC", sort_fields[1].order);

    // The single expression form takes `mode` too, and the parameter must not leak into the filter.
    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval((brand:nike), mode: sum):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(1 as usize, sort_fields.size());
    assert_eq!("brand:nike", sort_fields[0].eval_expressions[0]);
    assert_eq!(ts_query::params::EvalMode::SumMatches, sort_fields[0].eval_mode);
    assert_eq!("DESC", sort_fields[0].order);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval((brand:nike),mode:first_match):ASC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("brand:nike", sort_fields[0].eval_expressions[0]);
    assert_eq!(ts_query::params::EvalMode::FirstMatch, sort_fields[0].eval_mode);

    // An unusable mode is an error rather than something that quietly ends up in the filter.
    sort_fields.clear();
    assert!(!parse_sort_by_str("_eval((brand:nike), mode: sumx):DESC", &mut sort_fields));

    // Without the wrapping parentheses there is no parameter list, so this stays a plain filter.
    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval(brand:nike, mode: sum):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("brand:nike, mode: sum", sort_fields[0].eval_expressions[0]);
    assert_eq!(ts_query::params::EvalMode::FirstMatch, sort_fields[0].eval_mode);

    // A parenthesised group followed by anything other than a comma is an ordinary compound filter.
    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval((brand:nike) && (size:10)):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("(brand:nike) && (size:10)", sort_fields[0].eval_expressions[0]);
    assert_eq!(ts_query::params::EvalMode::FirstMatch, sort_fields[0].eval_mode);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval((brand:nike || brand:air) && size:10):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("(brand:nike || brand:air) && size:10", sort_fields[0].eval_expressions[0]);

    // A comma that belongs to the filter value is left alone, so these keep parsing as they always did.
    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval(title:Hello, World):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("title:Hello, World", sort_fields[0].eval_expressions[0]);
    assert_eq!(ts_query::params::EvalMode::FirstMatch, sort_fields[0].eval_mode);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval(brand:[nike,adidas]):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("brand:[nike,adidas]", sort_fields[0].eval_expressions[0]);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval(loc:(48.90,2.33,5.1 km)):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("loc:(48.90,2.33,5.1 km)", sort_fields[0].eval_expressions[0]);

    // Backticks protect a value that would otherwise look like a parameter.
    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval(title:`Hello, mode: sum`):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("title:`Hello, mode: sum`", sort_fields[0].eval_expressions[0]);
    assert_eq!(ts_query::params::EvalMode::FirstMatch, sort_fields[0].eval_mode);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval([(brand:nike || brand:air):3, (brand:adidas):2]):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("_eval", sort_fields[0].name);
    assert_eq!(2 as usize, sort_fields[0].eval_expressions.size());
    assert_eq!("brand:nike || brand:air", sort_fields[0].eval_expressions[0]);
    assert_eq!("brand:adidas", sort_fields[0].eval_expressions[1]);
    assert_eq!(2 as usize, sort_fields[0].eval_scores.size());
    assert_eq!(3, sort_fields[0].eval_scores[0]);
    assert_eq!(2, sort_fields[0].eval_scores[1]);
    assert_eq!("DESC", sort_fields[0].order);
    assert_eq!(ts_query::params::EvalMode::FirstMatch, sort_fields[0].eval_mode);

    // `mode: sum` carries a colon of its own, which must not be mistaken for the one introducing the order.
    sort_fields.clear();
    sort_by_parsed =
        parse_sort_by_str("_eval([(brand:nike):3, (brand:adidas):2], mode: sum):DESC, points:desc", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(2 as usize, sort_fields.size());
    assert_eq!("_eval", sort_fields[0].name);
    assert_eq!(ts_query::params::EvalMode::SumMatches, sort_fields[0].eval_mode);
    assert_eq!(2 as usize, sort_fields[0].eval_expressions.size());
    assert_eq!("brand:nike", sort_fields[0].eval_expressions[0]);
    assert_eq!("brand:adidas", sort_fields[0].eval_expressions[1]);
    assert_eq!(3, sort_fields[0].eval_scores[0]);
    assert_eq!(2, sort_fields[0].eval_scores[1]);
    assert_eq!("DESC", sort_fields[0].order);
    assert_eq!("points", sort_fields[1].name);
    assert_eq!("DESC", sort_fields[1].order);

    // Whitespace around the parameter is optional.
    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval([(brand:nike):3],mode:sum):DESC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(1 as usize, sort_fields.size());
    assert_eq!(ts_query::params::EvalMode::SumMatches, sort_fields[0].eval_mode);
    assert_eq!("DESC", sort_fields[0].order);

    // The default is accepted explicitly too.
    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("_eval([(brand:nike):3], mode: first_match):ASC", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(1 as usize, sort_fields.size());
    assert_eq!(ts_query::params::EvalMode::FirstMatch, sort_fields[0].eval_mode);
    assert_eq!("ASC", sort_fields[0].order);

    // Unknown parameter name, unknown mode value, and a malformed parameter are all rejected.
    sort_fields.clear();
    assert!(!parse_sort_by_str("_eval([(brand:nike):3], combine: sum):DESC", &mut sort_fields));

    sort_fields.clear();
    assert!(!parse_sort_by_str("_eval([(brand:nike):3], mode: product):DESC", &mut sort_fields));

    sort_fields.clear();
    assert!(!parse_sort_by_str("_eval([(brand:nike):3], mode):DESC", &mut sort_fields));

    sort_fields.clear();
    assert!(!parse_sort_by_str("_eval([(brand:nike):3], ):DESC", &mut sort_fields));

    // An unterminated clause has no parameter span to read at all.
    sort_fields.clear();
    assert!(!parse_sort_by_str("_eval([(brand:nike):3]:DESC", &mut sort_fields));

    sort_fields.clear();
    sort_by_parsed =
        parse_sort_by_str("points:desc, loc(24.56,10.45):ASC, $Customers(product_price:DESC)", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(3 as usize, sort_fields.size());
    assert_eq!("points", sort_fields[0].name);
    assert_eq!("DESC", sort_fields[0].order);
    assert_eq!("loc(24.56,10.45)", sort_fields[1].name);
    assert_eq!("ASC", sort_fields[1].order);
    assert_eq!("$Customers(product_price:DESC)", sort_fields[2].name);

    sort_fields.clear();
    sort_by_parsed =
        parse_sort_by_str("_eval(brand:nike && foo:bar):DESC, $Customers(product_price:DESC)", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(2 as usize, sort_fields.size());
    assert_eq!("_eval", sort_fields[0].name);
    assert!(!sort_fields[0].eval_expressions.empty());
    assert_eq!("brand:nike && foo:bar", sort_fields[0].eval_expressions[0]);
    assert_eq!(1 as usize, sort_fields[0].eval_scores.size());
    assert_eq!(1, sort_fields[0].eval_scores[0]);
    assert_eq!("DESC", sort_fields[0].order);
    assert_eq!("$Customers(product_price:DESC)", sort_fields[1].name);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("$foo(bar:ASC), $Customers(product_price:DESC)", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(2 as usize, sort_fields.size());
    assert_eq!("$foo(bar:ASC)", sort_fields[0].name);
    assert_eq!("$Customers(product_price:DESC)", sort_fields[1].name);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("$foo( _eval(brand:nike && foo:bar):DESC,points:desc) ", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!("$foo( _eval(brand:nike && foo:bar):DESC,points:desc)", sort_fields[0].name);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("$Customers(product_price:DESC, $foo(bar:asc))", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(2 as usize, sort_fields.size());
    assert_eq!("$Customers(product_price:DESC, )", sort_fields[0].name);
    assert_eq!("$foo(bar:asc)", sort_fields[1].name);
    assert!(sort_fields[1].is_nested_join_sort_by());
    assert_eq!(2 as usize, sort_fields[1].nested_join_collection_names.size());
    assert_eq!("Customers", sort_fields[1].nested_join_collection_names[0]);
    assert_eq!("foo", sort_fields[1].nested_join_collection_names[1]);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("$foo($bar($baz(field:asc)))", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(1 as usize, sort_fields.size());
    assert_eq!("$baz(field:asc)", sort_fields[0].name);
    assert!(sort_fields[0].is_nested_join_sort_by());
    assert_eq!(3 as usize, sort_fields[0].nested_join_collection_names.size());
    assert_eq!("foo", sort_fields[0].nested_join_collection_names[0]);
    assert_eq!("bar", sort_fields[0].nested_join_collection_names[1]);
    assert_eq!("baz", sort_fields[0].nested_join_collection_names[2]);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str(
        "$Customers(product_price:DESC, $foo($bar( _eval(brand:nike && foo:bar):DESC), baz:asc))",
        &mut sort_fields,
    );
    assert!(sort_by_parsed);
    assert_eq!(3 as usize, sort_fields.size());
    assert_eq!("$Customers(product_price:DESC, )", sort_fields[0].name);
    assert_eq!("$bar( _eval(brand:nike && foo:bar):DESC)", sort_fields[1].name);
    assert!(sort_fields[1].is_nested_join_sort_by());
    assert_eq!(3 as usize, sort_fields[1].nested_join_collection_names.size());
    assert_eq!("Customers", sort_fields[1].nested_join_collection_names[0]);
    assert_eq!("foo", sort_fields[1].nested_join_collection_names[1]);
    assert_eq!("bar", sort_fields[1].nested_join_collection_names[2]);
    assert_eq!("$foo(baz:asc)", sort_fields[2].name);
    assert!(sort_fields[2].is_nested_join_sort_by());
    assert_eq!(2 as usize, sort_fields[2].nested_join_collection_names.size());
    assert_eq!("Customers", sort_fields[2].nested_join_collection_names[0]);
    assert_eq!("foo", sort_fields[2].nested_join_collection_names[1]);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("", &mut sort_fields);
    assert!(sort_by_parsed);
    assert_eq!(0 as usize, sort_fields.size());

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("foobar:", &mut sort_fields);
    assert!(!sort_by_parsed);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str("foobar:,bar:desc", &mut sort_fields);
    assert!(!sort_by_parsed);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str(",", &mut sort_fields);
    assert!(!sort_by_parsed);

    sort_fields.clear();
    sort_by_parsed = parse_sort_by_str(",,", &mut sort_fields);
    assert!(!sort_by_parsed);
}

#[test]
fn Presets() {
    let mut env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    // try getting on a blank slate
    let mut presets = env.get_presets();
    assert!(presets.empty());

    // insert some presets
    let mut preset_obj = json!({});

    preset_obj["query_by"] = json!("foo");
    env.upsert_preset("preset1", &preset_obj);

    preset_obj["query_by"] = json!("bar");
    env.upsert_preset("preset2", &preset_obj);

    assert_eq!(2 as usize, env.get_presets().size());

    // try fetching individual presets
    let mut preset = json!({});
    let mut preset_op = env.get_preset("preset1", &mut preset);
    assert!(preset_op.ok(), "{}", preset_op.error());
    assert_eq!(1 as usize, preset.size());
    assert_eq!("foo", preset["query_by"]);

    preset.clear();
    preset_op = env.get_preset("preset2", &mut preset);
    assert!(preset_op.ok(), "{}", preset_op.error());
    assert_eq!(1 as usize, preset.size());
    assert_eq!("bar", preset["query_by"]);

    // delete a preset
    let mut del_op = env.delete_preset("preset2");
    assert!(del_op.ok(), "{}", del_op.error());

    let mut val = String::new();
    let mut status = env.store_get(CollectionManager::get_preset_key("preset2"), &mut val);
    assert_eq!(StoreStatus::NOT_FOUND, status);

    assert_eq!(1 as usize, env.get_presets().size());
    preset.clear();
    preset_op = env.get_preset("preset2", &mut preset);
    assert!(!preset_op.ok());
    assert_eq!(404, preset_op.code());

    // should be able to restore state on init
    drop(schema);
    drop(collection1);
    env.restart();

    assert_eq!(1 as usize, env.get_presets().size());
    preset.clear();
    preset_op = env.get_preset("preset1", &mut preset);
    assert!(preset_op.ok(), "{}", preset_op.error());
}

#[test]
fn CloneCollection() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ],
        "symbols_to_index":["+"],
        "synonym_sets": ["index"],
        "curation_sets": ["index"],
        "token_separators":["-", "?"]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert_eq!("", create_op.error());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll1 = create_op.get();

    let mut synonym1 = parse(
        r#"{
        "id": "ipod-synonyms",
        "synonyms": ["ipod", "i pod", "pod"]
    }"#,
    );

    assert!(env.synonym_manager().upsert_synonym_item("index", synonym1).ok());

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "{categories}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": "category: {categories}"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut req = parse(r#"{"name": "coll2"}"#);
    env.clone_collection("coll1", req, false);

    let mut coll2 = env.get_collection("coll2").unwrap();
    assert!(coll2.is_some());
    assert_eq!("coll2", coll2.get_name());
    assert_eq!(1 as usize, coll2.get_fields().size());
    assert_eq!(1 as usize, ov_manager.list_curation_items("index", 0, 0).get().size());
    assert_eq!("", coll2.get_fallback_field_type());

    assert_eq!(1 as usize, coll2.get_symbols_to_index().size());
    assert_eq!(2 as usize, coll2.get_token_separators().size());

    assert_eq!('+', coll2.get_symbols_to_index()[0]);
    assert_eq!('-', coll2.get_token_separators()[0]);
    assert_eq!('?', coll2.get_token_separators()[1]);
}

#[test]
fn ReferencedInBacklog() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count("Products"));

    let mut map = referenced_ins["Products"].clone();
    assert_eq!(1 as usize, map.size());
    let mut references = map["collection1"].clone();
    assert_eq!("collection1", references.collection);
    assert_eq!("product_id", references.field);

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "name", "type": "string"}
                ]
            }"#,
    );

    let mut create_op = env.create_collection_json(schema_json.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    referenced_ins = env._get_referenced_ins();
    // Not deleting ref_info even after creation of Products collection.
    assert_eq!(1, referenced_ins.count("Products"));

    let mut get_reference_field_op = create_op.get().get_referenced_in_field_with_lock("collection1");
    assert!(get_reference_field_op.ok(), "{}", get_reference_field_op.error());
    assert_eq!("product_id", get_reference_field_op.get());

    get_reference_field_op = create_op.get().get_referenced_in_field_with_lock("foo");
    assert!(!get_reference_field_op.ok());
    assert_eq!(
        "Could not find any field in `Products` referencing the collection `foo`.",
        get_reference_field_op.error()
    );
}

#[test]
fn ExcludeFieldsInCollectionListing() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "name", "type": "string"},
                    {"name": "points", "type": "int32"}
                ],
                "default_sorting_field": "points"
            }"#,
    );

    let mut create_op = env.create_collection_json(schema_json.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut coll_json_summaries = env.get_collection_summaries(10, 0, &["fields"]).get();
    assert_eq!(2 as usize, coll_json_summaries.size());

    for coll_json in coll_json_summaries.iter() {
        assert!(!coll_json.contains("fields"));
    }

    coll_json_summaries = env.get_collection_summaries(10, 0, &[]).get();
    assert_eq!(2 as usize, coll_json_summaries.size());

    for coll_json in coll_json_summaries.iter() {
        assert!(coll_json.contains("fields"));
    }
}

#[test]
fn CollectionCreationWithMetadata() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut schema1 = parse(
        r#"{
        "name": "collection_meta",
        "enable_nested_fields": true,
        "fields": [
          {"name": "value.color", "type": "string", "optional": false, "facet": true },
          {"name": "value.r", "type": "int32", "optional": false, "facet": true },
          {"name": "value.g", "type": "int32", "optional": false, "facet": true },
          {"name": "value.b", "type": "int32", "optional": false, "facet": true }
        ],
        "metadata": "abc"
    }"#,
    );

    let mut op = env.create_collection_json(schema1.clone());
    assert!(!op.ok());
    assert_eq!("The `metadata` value should be an object.", op.error());

    let mut schema2 = parse(
        r#"{
        "name": "collection_meta",
        "enable_nested_fields": true,
        "fields": [
          {"name": "value.color", "type": "string", "optional": false, "facet": true },
          {"name": "value.r", "type": "int32", "optional": false, "facet": true },
          {"name": "value.g", "type": "int32", "optional": false, "facet": true },
          {"name": "value.b", "type": "int32", "optional": false, "facet": true }
        ],
        "metadata": {
            "batch_job":"",
            "indexed_from":"2023-04-20T00:00:00.000Z",
            "total_docs": 0
        }
    }"#,
    );

    op = env.create_collection_json(schema2.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut collection_meta_json = String::new();
    let mut collection_meta = json!({});
    let mut next_seq_id = String::new();
    let mut next_collection_id = String::new();

    collection_meta_json = env.collection_meta("collection_meta");
    env.store_get(Collection::get_next_seq_id_key("collection_meta"), &mut next_seq_id);

    //LOG(INFO) << collection_meta_json;

    let mut expected_meta_json = parse(
        r#"
        {
            "created_at":1705482381,
            "default_sorting_field":"",
            "enable_nested_fields":true,
            "fallback_field_type":"",
            "fields":[
                {
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.color",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":false,
                    "store":true,
                    "type":"string",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },
                {
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.r",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },{
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.g",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                },{
                    "facet":true,
                    "index":true,
                    "infix":false,
                    "locale":"",
                    "name":"value.b",
                    "nested":true,
                    "nested_array":2,
                    "optional":false,
                    "track_missing_values":false,
                    "sort":true,
                    "store":true,
                    "type":"int32",
                    "range_index":false,
                    "stem":false,
                    "stem_dictionary": "",
                    "truncate_len": 100
                }
            ],
            "id":1,
            "metadata":{
                "batch_job":"",
                "indexed_from":"2023-04-20T00:00:00.000Z",
                "total_docs":0
            },
            "name":"collection_meta",
            "num_memory_shards":4,
            "symbols_to_index":[],
            "synonym_sets":[],
            "curation_sets": [],
            "token_separators":[]
    }"#,
    );

    let mut actual_json = parse(&collection_meta_json);
    expected_meta_json["created_at"] = json!(actual_json["created_at"]);

    assert_eq!(expected_meta_json.dump(), actual_json.dump());

    // metadata should exist as part of collection summary
    let mut coll_summary = coll1.get_summary_json();
    assert_eq!(expected_meta_json["metadata"].dump(), coll_summary["metadata"].dump());

    // if no metadata is given, the key should not be present in response
    schema2 = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
          {"name": "value.color", "type": "string"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema2.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();
    assert_eq!(0, coll2.get_summary_json().count("metadata"));
}

#[test]
fn PopulateReferencedIns() {
    let collection_meta_jsons = vec![
        json!({"name": "A", "fields": [{"name": "a_id", "type": "string", "index": false}]}).dump(),
        json!({"name": "B", "fields": [
            {"name": "b_id", "type": "string"},
            {"name": "a_ref", "type": "string", "reference": "A.a_id"},
            {"name": "c_ref", "type": "string", "reference": "C.c_id", "async_reference": true}
        ]})
        .dump(),
        json!({"name": "C", "fields": [{"name": "c_id", "type": "int32", "optional": true}]}).dump(),
    ];
    let referenced_ins = Env::_populate_referenced_ins(&collection_meta_jsons);

    assert_eq!(2, referenced_ins.len());
    assert_eq!(1, referenced_ins.count("A"));
    assert_eq!(1, referenced_ins["A"].len());
    assert_eq!(1, referenced_ins["A"].count("B"));
    assert_eq!("B", referenced_ins["A"]["B"].collection);
    assert_eq!("a_ref", referenced_ins["A"]["B"].field);
    assert!(!referenced_ins["A"]["B"].is_async);
    assert_eq!("a_id", referenced_ins["A"]["B"].referenced_field.name);
    assert_eq!("string", referenced_ins["A"]["B"].referenced_field.r#type);
    assert!(!referenced_ins["A"]["B"].referenced_field.index);

    assert_eq!(1, referenced_ins.count("C"));
    assert_eq!(1, referenced_ins["C"].len());
    assert_eq!(1, referenced_ins["C"].count("B"));
    assert_eq!("B", referenced_ins["C"]["B"].collection);
    assert_eq!("c_ref", referenced_ins["C"]["B"].field);
    assert!(referenced_ins["C"]["B"].is_async);
    assert_eq!("c_id", referenced_ins["C"]["B"].referenced_field_name);
    assert_eq!("c_id", referenced_ins["C"]["B"].referenced_field.name);
    assert_eq!("int32", referenced_ins["C"]["B"].referenced_field.r#type);
    assert!(referenced_ins["C"]["B"].referenced_field.index);
    assert!(referenced_ins["C"]["B"].referenced_field.optional);
}

#[test]
fn CollectionPagination() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    //remove all collections first
    let mut collections = env.get_collections().get();
    for collection in collections.iter() {
        env.drop_collection(collection.get_name());
    }

    //create few collections
    for i in 0..5 {
        let mut coll_json = parse(
            r#"{
                "name": "cp",
                "fields": [
                    {"name": "title", "type": "string"}
                ]
            }"#,
        );
        coll_json["name"] = json!(format!("{}{}", coll_json["name"].s(), i + 1));
        let mut coll_op = env.create_collection_json(coll_json.clone());
        assert!(coll_op.ok(), "{}", coll_op.error());
    }

    // DEV: pages in name order (v31: its hash map's order).
    let mut limit = 0;
    let mut offset = 0;

    //limit collections by 2
    limit = 2;
    let mut collection_op = env.get_collections_page(limit, 0);
    let mut collections_vec = collection_op.get();
    assert_eq!(2 as usize, collections_vec.size());
    assert_eq!("cp1", collections_vec[0].get_name());
    assert_eq!("cp2", collections_vec[1].get_name());

    //get 2 collection from offset 3
    offset = 3;
    collection_op = env.get_collections_page(limit, offset);
    collections_vec = collection_op.get();
    assert_eq!(2 as usize, collections_vec.size());
    assert_eq!("cp4", collections_vec[0].get_name());
    assert_eq!("cp5", collections_vec[1].get_name());

    //get all collection except first
    offset = 1;
    limit = 0;
    collection_op = env.get_collections_page(limit, offset);
    collections_vec = collection_op.get();
    assert_eq!(4 as usize, collections_vec.size());
    assert_eq!("cp2", collections_vec[0].get_name());
    assert_eq!("cp3", collections_vec[1].get_name());
    assert_eq!("cp4", collections_vec[2].get_name());
    assert_eq!("cp5", collections_vec[3].get_name());

    //get last collection
    offset = 4;
    limit = 1;
    collection_op = env.get_collections_page(limit, offset);
    collections_vec = collection_op.get();
    assert_eq!(1 as usize, collections_vec.size());
    assert_eq!("cp5", collections_vec[0].get_name());

    //if limit is greater than number of collection then return all from offset
    offset = 0;
    limit = 8;
    collection_op = env.get_collections_page(limit, offset);
    collections_vec = collection_op.get();
    assert_eq!(5 as usize, collections_vec.size());
    assert_eq!("cp1", collections_vec[0].get_name());
    assert_eq!("cp2", collections_vec[1].get_name());
    assert_eq!("cp3", collections_vec[2].get_name());
    assert_eq!("cp4", collections_vec[3].get_name());
    assert_eq!("cp5", collections_vec[4].get_name());

    offset = 3;
    limit = 4;
    collection_op = env.get_collections_page(limit, offset);
    collections_vec = collection_op.get();
    assert_eq!(2 as usize, collections_vec.size());
    assert_eq!("cp4", collections_vec[0].get_name());
    assert_eq!("cp5", collections_vec[1].get_name());

    //invalid offset
    offset = 6;
    limit = 0;
    collection_op = env.get_collections_page(limit, offset);
    assert!(!collection_op.ok());
    assert_eq!("Invalid offset param.", collection_op.error());
}

#[test]
fn HideQueryFromAnalytics() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("year", field_types::INT32, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll3 = env.create_collection("coll3", 1, &fields, "points").get();

    let mut fields2: Vec<F> = vec![
        field!("q", field_types::STRING, false, false, true, "", -1, 1),
        field!("count", field_types::INT32, false),
    ];
    let mut top_queries2 = env.create_collection("top_queries2", 1, &fields2, "count").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Tom Sawyer");
    doc1["year"] = json!(1876);
    doc1["points"] = json!(100);

    assert!(coll3.add(doc1.dump()).ok());

    env.set_search_analytics(true);
    AnalyticsManager(&env).remove_all_rules();

    let mut analytics_rule = parse(
        r#"{
        "name": "hide_search_queries",
        "type": "popular_queries",
        "collection": "coll3",
        "event_type": "search",
        "rule_tag": "popular_queries",
        "params": {
            "limit": 100,
            "destination_collection": "top_queries2",
            "capture_search_requests": true
        }
    }"#,
    );

    let mut create_op = AnalyticsManager(&env).create_rule(&mut analytics_rule, false, true, true);
    assert!(create_op.ok(), "{}", create_op.error());

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut req_params: std::collections::BTreeMap<String, String> = Default::default();
    req_params.insert(("collection").to_string(), ("coll3").into());
    req_params.insert(("q").to_string(), ("tom").into());
    req_params.insert(("query_by").to_string(), ("title").into());
    req_params.insert(("enable_analytics").to_string(), ("false").into());
    req_params.insert(("x-typesense-user-id").to_string(), ("user1").into());

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    assert_eq!(0, SearchAnalytics(&env).get_popular_prefix_queries_size());

    req_params.insert(("enable_analytics").to_string(), ("true").into());

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    assert_eq!(1, SearchAnalytics(&env).get_popular_prefix_queries_size());

    env.drop_collection("coll3");
}

#[test]
fn CloneCollectionWithDocuments() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    // Create the source collection with schema and synonyms
    let mut schema = parse(
        r#"{
        "name": "source_collection",
        "fields": [
          {"name": "title", "type": "string"},
          {"name": "points", "type": "int32"}
        ]
      }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut src_collection = collection_create_op.get();

    let mut doc1 = parse(
        r#"{
        "id": "1",
        "title": "First document",
        "points": 100
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "id": "2", 
        "title": "Second document with query word",
        "points": 200
    }"#,
    );

    let mut doc3 = parse(
        r#"{
        "id": "3",
        "title": "Third test document", 
        "points": 150
    }"#,
    );

    assert!(src_collection.add(doc1.dump()).ok());
    assert!(src_collection.add(doc2.dump()).ok());
    assert!(src_collection.add(doc3.dump()).ok());

    // Verify source collection has 3 documents
    assert_eq!(3, src_collection.get_num_documents());

    // Test 1: Clone collection WITHOUT copying documents (existing behavior)
    let mut clone_req = parse(
        r#"{
        "name": "cloned_collection_no_docs"
    }"#,
    );

    let mut clone_op = env.clone_collection("source_collection", clone_req, false);
    assert!(clone_op.ok(), "{}", clone_op.error());

    let mut cloned_collection_no_docs = clone_op.get();
    assert_eq!("cloned_collection_no_docs", cloned_collection_no_docs.get_name());
    assert_eq!(0, cloned_collection_no_docs.get_num_documents()); // No documents copied

    // Test 2: Clone collection WITH copying documents
    let mut clone_req_with_docs = parse(
        r#"{
        "name": "cloned_collection_with_docs"
    }"#,
    );

    let mut clone_with_docs_op = env.clone_collection("source_collection", clone_req_with_docs, true);
    assert!(clone_with_docs_op.ok(), "{}", clone_with_docs_op.error());

    let mut cloned_collection_with_docs = clone_with_docs_op.get();
    assert_eq!("cloned_collection_with_docs", cloned_collection_with_docs.get_name());
    assert_eq!(3, cloned_collection_with_docs.get_num_documents()); // Documents copied

    // Test 3: Verify documents are searchable in cloned collection
    let mut search_results =
        search!(cloned_collection_with_docs, "First", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(1, search_results["found"].i());
    assert_eq!("1", search_results["hits"][0]["document"]["id"].s());
    assert_eq!("First document", search_results["hits"][0]["document"]["title"].s());

    search_results =
        search!(cloned_collection_with_docs, "*", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(3, search_results["found"].i());

    // Also search the source collection and dump results
    let mut src_search_results =
        search!(src_collection, "*", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(3, src_search_results["found"].i());

    // Test 6: Verify original collection is unchanged
    assert_eq!(3, src_collection.get_num_documents());
    let mut orig_search_results =
        search!(src_collection, "*", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(3, orig_search_results["found"].i());

    // Clean up
    env.drop_collection("source_collection");
    env.drop_collection("cloned_collection_no_docs");
    env.drop_collection("cloned_collection_with_docs");
}

#[test]
fn FieldFromJsonPreservesTrackMissingValues() {
    let env = Env::new();
    let (mut schema, mut collection1) = setup(&env);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];
    let store = ();

    let mut field_json = parse(
        r#"{
        "name": "color",
        "type": "string",
        "optional": true,
        "track_missing_values": true
    }"#,
    );

    let mut parsed_field = field::field_from_json(field_json);
    assert!(parsed_field.optional);
    assert!(parsed_field.track_missing_values);
}
