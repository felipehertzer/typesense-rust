"""Hand edits of the natural_language_search_model_manager_test draft: (test, old, new), or (test, None, port) for a whole test."""

# v31's statics become calls on the test's collection manager (`nlm(&env)`, `nlsm(&env)`), the fixture's
# helpers take the env.
CPP_RULES = [
    (r"NaturalLanguageSearchModelManager::DEFAULT_SCHEMA_PROMPT_TTL_SEC", "nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC"),
    (r"NaturalLanguageSearchModelManager::", "nlm(&env)."),
    (r"NaturalLanguageSearchModel::", "nlsm(&env)."),
    (r"add_valid_model_mock_response\(\)", "add_valid_model_mock_response(&env)"),
    (r"add_search_params_mock_response\(", "add_search_params_mock_response(&env, "),
    (r"std::chrono::system_clock::now\(\)", "std::time::SystemTime::now()"),
    (r"schema_prompt_params_t (\w+);", r"auto \1 = schema_prompt_params_t::default();"),
    (r"schema_prompt_params_t::parse\((\w+)\)", r"parse_prompt_params(&\1)"),
    (r"std::vector<nlohmann::json> embedded\(1, nlohmann::json::object\(\)\);", "auto embedded = vec![json!({})];"),
]
RS_RULES = [
    (r"\.get_schema_prompt\(((?:[^,()]|\([^()]*\))+)\)", r".get_schema_prompt(\1, nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, schema_prompt_params_t::default())"),
    (r"\bcollectionManager\.", "env."),
    (r"std::string\(", "String::from("),
    (r"nlohmann::json\(([^()]*)\)", r"json!(\1)"),
    (r"\.(get_model|delete_model)\((\w+)\)", r".\1(&\2)"),
    (r"\.update_model\((\w+), (\w+)\)", r".update_model(&\1, \2.clone())"),
    (r"\.process_nl_query_and_augment_params\((\w+)\)", r".process_nl_query_and_augment_params(&mut \1)"),
    (r"\.add_nl_query_data_to_results\((\w+),", r".add_nl_query_data_to_results(&mut \1,"),
    (r"\.add_model\((\w+), (\w+),", r".add_model(&mut \1, &\2,"),
    (r'\.add_model\((\w+), "', r'.add_model(&mut \1, "'),
    (r"\.get_schema_prompt\(\s*(\w+),", r".get_schema_prompt(&\1,"),
    (r"nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, (\w+)\)", r"nl::DEFAULT_SCHEMA_PROMPT_TTL_SEC, &\1)"),
    (r"\.(clear_schema_prompt|has_cached_schema_prompt)\((\w+)\)", r".\1(&\2)"),
    (r"\.add_many\((\w+), ?(\w+), UPSERT\)", r".add_many(&mut \1, &mut \2, vec![Arg::from((UPSERT).clone())])"),
    (r"\.facet_fields = \{([^}]*)\};", r".facet_fields = [\1].iter().map(|s| s.to_string()).collect();"),
]
EDITS = []

# Tests over the fixture's server restart and C++ brace-initialized maps, ported by hand.
EDITS += [("ReplicationInitDbReloadsNaturalLanguageSearchModelsFromStore", None, r'''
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
'''),
("FilterOnlyQueryHighlightsOriginalText", None, r'''
#[test]
fn FilterOnlyQueryHighlightsOriginalText() {
    let env = Env::new();
    setup(&env);
    add_valid_model_mock_response(&env);
    let mut config = create_valid_model_config();
    assert!(nlm(&env).add_model(&mut config, "default", false).ok());
    let schema = parse(r#"{"name": "titles", "enable_nested_fields": true, "fields": [
        {"name": "title", "type": "string"}, {"name": "tags", "type": "string[]"},
        {"name": "details", "type": "object"}, {"name": "points", "type": "int32"}]}"#);
    let create_op = env.create_collection_json(schema);
    assert!(create_op.ok(), "{}", create_op.error());
    let coll = create_op.get();
    assert!(coll.add(r#"{"id":"foo", "title":"Foo", "tags":["Foo", "Other"], "details":{"name":"Foo"}, "points":150}"#).ok());
    assert!(coll.add(r#"{"id":"bar", "title":"Bar", "tags":["Bar"], "details":{"name":"Bar"}, "points":120}"#).ok());
    assert!(coll.add(r#"{"id":"excluded", "title":"Foo", "tags":["Foo"], "details":{"name":"Foo"}, "points":50}"#).ok());
    for query in ["*", ""] {
        for union_search in [false, true] {
            add_search_params_mock_response(&env, json!({"q": query, "filter_by": "points:>100", "sort_by": "points:desc"}));
            let mut params = params(&[("collection", "titles"), ("query_by", "title"), ("nl_query", "true"),
                ("q", "Foo over 100 points"), ("highlight_fields", "title,tags,details.name"),
                ("highlight_full_fields", "title,tags,details.name")]);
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
'''),
("GeneratedQueryControlsRetrievalAndHighlightExpansion", None, r'''
#[test]
fn GeneratedQueryControlsRetrievalAndHighlightExpansion() {
    let env = Env::new();
    setup(&env);
    add_valid_model_mock_response(&env);
    let mut config = create_valid_model_config();
    assert!(nlm(&env).add_model(&mut config, "default", false).ok());
    let create_op = env.create_collection_json(parse(r#"{"name":"titles", "fields":[{"name":"title", "type":"string"}, {"name":"points", "type":"int32"}]}"#));
    assert!(create_op.ok(), "{}", create_op.error());
    let coll = create_op.get();
    assert!(coll.add(r#"{"id":"foo", "title":"Foo", "points":150}"#).ok());
    assert!(coll.add(r#"{"id":"barrel", "title":"Barrel Foo", "points":120}"#).ok());
    for (q, snippet) in [("bar", "<mark>Bar</mark>rel <mark>Foo</mark>"), ("barrelx", "<mark>Barrel</mark> <mark>Foo</mark>")] {
        add_search_params_mock_response(&env, json!({"q": q, "filter_by": "points:>100"}));
        let mut params = params(&[("collection", "titles"), ("query_by", "title"), ("nl_query", "true"),
            ("q", "Foo over 100 points"), ("drop_tokens_threshold", "0")]);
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
'''),
("WildcardGeneratedQueryReturnsFilteredBooks", None, r'''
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
    let mut params = params(&[("collection", "books"), ("query_by", "title"), ("nl_query", "true"), ("q", "show me fiction books please")]);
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
''')]
