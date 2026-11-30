//! v31 `test/stopwords_manager_test.cpp`, ported (see `src/lib.rs`): v31's handlers are the Rust server's routes.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    dead_code,
    clippy::all
)]

use ts_server::routes::H;
use ts_v31_tests::handlers;
use ts_v31_tests::http_api::*;
use ts_v31_tests::*;

handlers! {
    put_upsert_stopword => H::UpsertStopword,
    del_stopword => H::DeleteStopword,
}
#[test]
fn UpsertGetStopwords() {
    let env = Env::new();
    let stopwordsManager = env.stopwords_manager();
    let store = ();

    let mut stopwords1 = parse(
        r#"
            {"stopwords": ["america", "europe"], "locale": "en"}
        "#,
    );

    let mut upsert_op = stopwordsManager.upsert_stopword("continents", &stopwords1);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut stopwords2 = parse(
        r#"
                {"stopwords": ["a", "an", "the"], "locale": "en"}
            "#,
    );

    upsert_op = stopwordsManager.upsert_stopword("articles", &stopwords2);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut stopwords3 = parse(
        r#"
                {"stopwords": ["India", "United States", "Japan", "China"], "locale": "en"}
            "#,
    );

    upsert_op = stopwordsManager.upsert_stopword("countries", &stopwords3);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut stopword_config = stopwordsManager.get_stopwords();
    assert_eq!(3 as usize, stopword_config.size()); //total stopwords set
    assert!(stopword_config.contains_key_or("countries"));
    assert!(stopword_config.contains_key_or("articles"));
    assert!(stopword_config.contains_key_or("continents"));

    assert_eq!(3 as usize, stopword_config["articles"].stopwords.size());
    assert!(stopword_config["articles"].stopwords.contains_key_or("a"));
    assert!(stopword_config["articles"].stopwords.contains_key_or("an"));
    assert!(stopword_config["articles"].stopwords.contains_key_or("the"));

    assert_eq!(2 as usize, stopword_config["continents"].stopwords.size());
    assert!(stopword_config["continents"].stopwords.contains_key_or("america"));
    assert!(stopword_config["continents"].stopwords.contains_key_or("europe"));

    assert_eq!(5 as usize, stopword_config["countries"].stopwords.size()); //with tokenization United States will be splited into two
    assert!(stopword_config["countries"].stopwords.contains_key_or("india"));
    assert!(stopword_config["countries"].stopwords.contains_key_or("united"));
    assert!(stopword_config["countries"].stopwords.contains_key_or("states"));
    assert!(stopword_config["countries"].stopwords.contains_key_or("china"));
    assert!(stopword_config["countries"].stopwords.contains_key_or("japan"));

    //dont transliterate stopwords
    let mut stopwords4 = parse(
        r#"
                {"stopwords": ["българия", "германия", "франция", "италия", "испания", "гърция", "турция"], "locale": "bg"}
            "#,
    );

    upsert_op = stopwordsManager.upsert_stopword("bulgarian-countries", &stopwords4);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    stopword_config = stopwordsManager.get_stopwords();
    assert_eq!(4 as usize, stopword_config.size()); //total stopwords set
    assert!(stopword_config.contains_key_or("countries"));
    assert!(stopword_config.contains_key_or("articles"));
    assert!(stopword_config.contains_key_or("continents"));
    assert!(stopword_config.contains_key_or("bulgarian-countries"));

    assert_eq!(7 as usize, stopword_config["bulgarian-countries"].stopwords.size());
    assert!(stopword_config["bulgarian-countries"].stopwords.contains_key_or("българия"));
    assert!(stopword_config["bulgarian-countries"].stopwords.contains_key_or("германия"));
    assert!(stopword_config["bulgarian-countries"].stopwords.contains_key_or("франция"));
    assert!(stopword_config["bulgarian-countries"].stopwords.contains_key_or("италия"));
    assert!(stopword_config["bulgarian-countries"].stopwords.contains_key_or("испания"));
    assert!(stopword_config["bulgarian-countries"].stopwords.contains_key_or("гърция"));
    assert!(stopword_config["bulgarian-countries"].stopwords.contains_key_or("турция"));
}

#[test]
fn GetStopword() {
    let env = Env::new();
    let stopwordsManager = env.stopwords_manager();
    let store = ();

    let mut stopwords = parse(r#"{"stopwords": ["a", "an", "the"], "locale": "en"}"#);

    let mut upsert_op = stopwordsManager.upsert_stopword("articles", &stopwords);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut stopwordStruct = ts_engine::stopwords::StopwordSet::default();

    let mut get_op = stopwordsManager.get_stopword("articles", &mut stopwordStruct);
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(3 as usize, stopwordStruct.stopwords.size());

    //try to fetch non-existing stopword
    get_op = stopwordsManager.get_stopword("country", &mut stopwordStruct);
    assert!(!get_op.ok());
    assert_eq!(404, get_op.code());
    assert_eq!("Stopword `country` not found.", get_op.error());

    //try fetching stopwords with token
    stopwords = parse(r#"{"stopwords": ["India", "United States", "Japan"], "locale": "en"}"#);

    upsert_op = stopwordsManager.upsert_stopword("country", &stopwords);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    get_op = stopwordsManager.get_stopword("country", &mut stopwordStruct);
    assert!(get_op.ok(), "{}", get_op.error());
    assert_eq!(4 as usize, stopwordStruct.stopwords.size()); //as United States will be tokenized and counted 2 stopwords
}

#[test]
fn DeleteStopword() {
    let env = Env::new();
    let stopwordsManager = env.stopwords_manager();
    let store = ();

    let mut stopwords1 = parse(
        r#"
                {"stopwords": ["america", "europe"], "locale": "en"}
            "#,
    );

    let mut upsert_op = stopwordsManager.upsert_stopword("continents", &stopwords1);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut stopwords2 = parse(
        r#"
                    {"stopwords": ["a", "an", "the"], "locale": "en"}
                "#,
    );

    upsert_op = stopwordsManager.upsert_stopword("articles", &stopwords2);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut stopwordStruct = ts_engine::stopwords::StopwordSet::default();

    //delete a stopword
    let mut del_op = stopwordsManager.delete_stopword("articles");
    assert!(del_op.ok(), "{}", del_op.error());

    let mut get_op = stopwordsManager.get_stopword("articles", &mut stopwordStruct);
    assert!(!get_op.ok());
    assert_eq!(404, get_op.code());
    assert_eq!("Stopword `articles` not found.", get_op.error());

    //delete non-existing stopword
    del_op = stopwordsManager.delete_stopword("states");
    assert!(!del_op.ok());
    assert_eq!(404, del_op.code());
    assert_eq!("Stopword `states` not found.", del_op.error());
}

#[test]
fn UpdateStopword() {
    let env = Env::new();
    let stopwordsManager = env.stopwords_manager();
    let store = ();

    let mut stopwords_json = parse(
        r#"
                {"stopwords": ["america", "europe"], "locale": "en"}
            "#,
    );

    let mut upsert_op = stopwordsManager.upsert_stopword("continents", &stopwords_json);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut stopword_config = stopwordsManager.get_stopwords();

    assert_eq!(2 as usize, stopword_config["continents"].stopwords.size());
    assert!(stopword_config["continents"].stopwords.contains_key_or("america"));
    assert!(stopword_config["continents"].stopwords.contains_key_or("europe"));

    //adding new words with same name should replace the stopwords set
    stopwords_json = parse(
        r#"
                {"stopwords": ["india", "china", "japan"], "locale": "en"}
            "#,
    );
    upsert_op = stopwordsManager.upsert_stopword("continents", &stopwords_json);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    stopword_config = stopwordsManager.get_stopwords();

    assert_eq!(3 as usize, stopword_config["continents"].stopwords.size());
    assert!(stopword_config["continents"].stopwords.contains_key_or("china"));
    assert!(stopword_config["continents"].stopwords.contains_key_or("india"));
    assert!(stopword_config["continents"].stopwords.contains_key_or("japan"));
}

#[test]
fn StopwordsBasics() {
    let env = Env::new();
    let stopwordsManager = env.stopwords_manager();
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "title", "type": "string" },
          {"name": "points", "type": "int32" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = json!({});
    doc["title"] = json!("The Dark Knight Europe");
    doc["points"] = json!(10);
    coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    doc["title"] = json!("An American America");
    doc["points"] = json!(12);
    coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    doc["title"] = json!("An the");
    doc["points"] = json!(17);
    coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    doc["title"] = json!("A Deadman");
    doc["points"] = json!(13);
    coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    doc["title"] = json!("A Village Of The Deadman");
    doc["points"] = json!(20);
    coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    //when all words in query are stopwords
    let mut stopword_value = parse(
        r#"
        {"stopwords": ["the", "a", "an"], "locale": "en"}
    "#,
    );

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "coll1");
    req.set_param("name", "articles");
    req.body = stopword_value.dump();

    let mut result = put_upsert_stopword(&env, &mut req, &mut res);
    if !result {
        FAIL();
    }

    req.set_param("collection", "coll1");
    req.set_param("q", "the");
    req.set_param("query_by", "title");
    req.set_param("stopwords", "articles");

    let mut embedded_params = json!({});

    let mut json_results = String::new();

    let mut search_op = env.do_search_into(&mut req.params, &embedded_params, &mut json_results);
    if !search_op.error().empty() {}
    assert!(search_op.ok(), "{}", search_op.error());
    let mut results = parse(&json_results);
    assert_eq!(0 as usize, results["hits"].size());

    json_results.clear();
    req.set_param("q", "\"village of\"");

    search_op = env.do_search_into(&mut req.params, &embedded_params, &mut json_results);
    if !search_op.error().empty() {}
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_results);
    assert_eq!(1 as usize, results["hits"].size());

    req.params.clear();
    json_results.clear();

    //when not all words in query are stopwords then it should match the remaining words
    stopword_value = parse(
        r#"
            {"stopwords": ["america", "europe"], "locale": "en"}
        "#,
    );

    req.set_param("collection", "coll1");
    req.set_param("name", "continents");
    req.body = stopword_value.dump();

    result = put_upsert_stopword(&env, &mut req, &mut res);
    if !result {
        FAIL();
    }

    req.set_param("q", "America Man");
    req.set_param("query_by", "title");
    req.set_param("stopwords", "continents");

    search_op = env.do_search_into(&mut req.params, &embedded_params, &mut json_results);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_results);
    assert_eq!(0 as usize, results["hits"].size());

    req.params.clear();
    json_results.clear();

    req.set_param("collection", "coll1");
    req.set_param("q", "a deadman");
    req.set_param("query_by", "title");
    req.set_param("stopwords", "articles");

    search_op = env.do_search_into(&mut req.params, &embedded_params, &mut json_results);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_results);
    assert_eq!(2 as usize, results["hits"].size());

    req.params.clear();
    json_results.clear();

    //try deteting nonexisting stopword
    req.set_param("collection", "coll1");
    req.set_param("name", "state");

    result = del_stopword(&env, &mut req, &mut res);
    assert_eq!(404, res.status_code);
    assert_eq!("{\"message\":\"Stopword `state` not found.\"}", res.body);

    req.params.clear();
    json_results.clear();

    //detete stopword and apply in search
    req.set_param("collection", "coll1");
    req.set_param("name", "continents");

    result = del_stopword(&env, &mut req, &mut res);
    if !result {
        FAIL();
    }

    req.set_param("collection", "coll1");
    req.set_param("q", "America");
    req.set_param("query_by", "title");
    req.set_param("stopwords", "continents");

    search_op = env.do_search_into(&mut req.params, &embedded_params, &mut json_results);
    assert!(!search_op.ok());
    assert_eq!("Could not find the stopword set named `continents`.", search_op.error());

    req.params.clear();
    json_results.clear();

    //typo while searching with stopword
    req.set_param("collection", "coll1");
    req.set_param("name", "the");
    req.set_param("query_by", "title");
    req.set_param("stopwords", "article");

    search_op = env.do_search_into(&mut req.params, &embedded_params, &mut json_results);
    assert!(!search_op.ok());
    assert_eq!("Could not find the stopword set named `article`.", search_op.error());

    env.drop_collection("coll1");
}

#[test]
fn StopwordsValidation() {
    let env = Env::new();
    let stopwordsManager = env.stopwords_manager();
    let store = ();

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string" },
              {"name": "points", "type": "int32" }
            ]
        }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();

    //with a typo
    let mut stopword_value = parse(
        r#"
            {"stopword": ["america", "europe"], "locale": "en"}
        "#,
    );

    req.set_param("collection", "coll1");
    req.set_param("name", "continents");
    req.body = stopword_value.dump();

    let mut result = put_upsert_stopword(&env, &mut req, &mut res);
    assert_eq!(400, res.status_code);
    assert_eq!("{\"message\":\"Parameter `stopwords` is required\"}", res.body);

    //check for value types
    stopword_value = parse(
        r#"
            {"stopwords": ["america", "europe"], "locale": 12}
        "#,
    );

    req.set_param("collection", "coll1");
    req.set_param("name", "continents");
    req.body = stopword_value.dump();

    result = put_upsert_stopword(&env, &mut req, &mut res);
    assert_eq!(400, res.status_code);
    assert_eq!("{\"message\":\"Parameter `locale` is required as string value\"}", res.body);

    stopword_value = parse(
        r#"
            {"stopwords": [1, 5, 2], "locale": "ko"}
        "#,
    );

    req.set_param("collection", "coll1");
    req.set_param("name", "continents");
    req.body = stopword_value.dump();

    result = put_upsert_stopword(&env, &mut req, &mut res);
    assert_eq!(400, res.status_code);
    assert_eq!("{\"message\":\"Parameter `stopwords` is required as string array value\"}", res.body);

    env.drop_collection("coll1");
}

#[test]
fn ReloadStopwordsOnRestart() {
    let mut env = Env::new();
    let stopwordsManager = env.stopwords_manager();
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "title", "type": "string" },
          {"name": "points", "type": "int32" }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut stopword_value = parse(
        r#"
        {"stopwords": ["Pop", "Indie", "Rock", "Metal", "Folk"], "locale": "en"}
    "#,
    );

    let mut req = HttpReq::new();
    let mut res = HttpRes::new();
    req.set_param("collection", "coll1");
    req.set_param("name", "genre");
    req.body = stopword_value.dump();

    let mut result = put_upsert_stopword(&env, &mut req, &mut res);
    if !result {
        FAIL();
    }

    let mut stopword_config = stopwordsManager.get_stopwords();
    assert!(stopword_config.contains_key_or("genre"));

    assert_eq!(5 as usize, stopword_config["genre"].stopwords.size());
    assert!(stopword_config["genre"].stopwords.contains_key_or("pop"));
    assert!(stopword_config["genre"].stopwords.contains_key_or("indie"));
    assert!(stopword_config["genre"].stopwords.contains_key_or("rock"));
    assert!(stopword_config["genre"].stopwords.contains_key_or("metal"));
    assert!(stopword_config["genre"].stopwords.contains_key_or("folk"));

    //dispose collection manager and reload all stopwords
    drop(op);
    drop(coll1);
    stopword_config.clear();

    let mut state_dir_path = (test_tmp_path("/stopwords_manager")).to_string();
    env.restart();
    let stopwordsManager = env.stopwords_manager();

    stopword_config = stopwordsManager.get_stopwords();
    assert!(stopword_config.contains_key_or("genre"));

    assert_eq!(5 as usize, stopword_config["genre"].stopwords.size());
    assert!(stopword_config["genre"].stopwords.contains_key_or("pop"));
    assert!(stopword_config["genre"].stopwords.contains_key_or("indie"));
    assert!(stopword_config["genre"].stopwords.contains_key_or("rock"));
    assert!(stopword_config["genre"].stopwords.contains_key_or("metal"));
    assert!(stopword_config["genre"].stopwords.contains_key_or("folk"));

    env.drop_collection("coll1");
}
