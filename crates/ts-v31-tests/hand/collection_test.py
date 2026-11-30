"""Hand edits of the collection_test draft (C++-only constructs): (test, old, new) applied in order."""
EDITS = [
    ("WildcardSeqIdDescShouldRemainStableAcrossPages",
     'assert_eq!(0, page1_ids.count(hit["document"]["id"].s()));',
     'assert!(!page1_ids.contains(&hit["document"]["id"].s()));'),
    ("RetrieveADocumentById", '    id = doc["id"];\n', '    id = doc["id"].s();\n'),
    ("DeletionOfADocument", "    rocksdb::Iterator* it;\n", ""),
    ("DeletionOfADocument", "    delete it;\n", ""),
    ("DeletionOfADocument", "    it = store.get_iterator();\n    num_keys = 0;\n    for (it.SeekToFirst(); it.Valid(); it.Next()) {\n        num_keys += 1;\n    }\n",
     "    num_keys = env.store_num_keys();\n"),
]

# Whole tests ported by hand (old = None): C++ lambdas over `collection_search_args_t::init` / `do_search`.
EDITS += [
    ("MaxQueryLengthTruncatesBeforeSearch", None, r"""
#[test]
fn MaxQueryLengthTruncatesBeforeSearch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);
    // `RestoreCollectionQueryLimit`: the limit belongs to this test's manager.
    assert!(collection.add(r#"{"id":"query-limit","title":"café","points":500}"#).ok());
    let search = |query: &str| {
        collection.search_params(&params(&[
            ("q", query), ("query_by", "title"), ("num_typos", "0"), ("prefix", "false"), ("drop_tokens_threshold", "0"),
        ]))
    };

    env.set_max_query_len(0);
    let baseline = search("café");
    assert!(baseline.ok(), "{}", baseline.error());
    assert_eq!(1, baseline.get()["found"]);
    let unbounded = search("cafézzzzzz");
    assert!(unbounded.ok(), "{}", unbounded.error());
    assert_eq!(0, unbounded.get()["found"]);
    assert_eq!("cafézzzzzz", unbounded.get()["request_params"]["q"]);

    env.set_max_query_len(4);
    let truncated = search("cafézzzzzz");
    assert!(truncated.ok(), "{}", truncated.error());
    assert_eq!(baseline.get()["hits"], truncated.get()["hits"]);
    assert_eq!(baseline.get()["found"], truncated.get()["found"]);
    assert_eq!("café", truncated.get()["request_params"]["q"]);
    let boundary = search("café");
    assert!(boundary.ok());
    assert_eq!(baseline.get()["hits"], boundary.get()["hits"]);
    let wildcard = search("*");
    assert!(wildcard.ok());
    assert_eq!(collection.c.num_documents(), wildcard.get()["found"]);
}
"""),
    ("MaxQueryLengthCannotBeOverriddenBySearchParameters", None, r"""
#[test]
fn MaxQueryLengthCannotBeOverriddenBySearchParameters() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);
    env.set_max_query_len(4);
    assert!(collection.add(r#"{"id":"query-limit","title":"café","points":500}"#).ok());
    assert!(env.mgr.upsert_preset("query-limit-preset", json!({"q": "cafézzzzzz", "query_by": "title", "max_query_len": 100})).is_ok());
    let run = |mut p: std::collections::BTreeMap<String, String>, embedded: Value| {
        p.insert("collection".into(), "collection".into());
        p.insert("num_typos".into(), "0".into());
        p.insert("prefix".into(), "false".into());
        p.insert("drop_tokens_threshold".into(), "0".into());
        env.do_search(&p, &embedded)
    };
    for limit in ["0", "100"] {
        let request = run(params(&[("q", "cafézzzzzz"), ("query_by", "title"), ("max_query_len", limit)]), json!({}));
        assert!(request.ok(), "{}", request.error());
        assert_eq!(1, request.get()["found"]);
        assert_eq!("café", request.get()["request_params"]["q"]);
        let scoped = run(params(&[("q", "ignored"), ("query_by", "title")]), json!({"q": "cafézzzzzz", "max_query_len": limit}));
        assert!(scoped.ok(), "{}", scoped.error());
        assert_eq!(1, scoped.get()["found"]);
        assert_eq!("café", scoped.get()["request_params"]["q"]);
    }
    let preset = run(params(&[("preset", "query-limit-preset")]), json!({}));
    assert!(preset.ok(), "{}", preset.error());
    assert_eq!(1, preset.get()["found"]);
    assert_eq!("café", preset.get()["request_params"]["q"]);
}
"""),
    ("MaxQueryLengthTruncatesVoiceTranscriptBeforeSearch", None, r"""
/// v31's `FixedTranscriptVQModel`.
struct FixedTranscriptVQModel {
    transcript: String,
    fail: bool,
}

impl ts_embed::voice::VoiceModel for FixedTranscriptVQModel {
    fn transcribe(&self, _audio: &str) -> Result<String, ts_embed::EmbedError> {
        if self.fail {
            return Err(ts_embed::EmbedError::new(422, "transcription failed"));
        }
        Ok(self.transcript.clone())
    }
    fn model_name(&self) -> &str {
        "test/fixed-transcript"
    }
}

#[test]
fn MaxQueryLengthTruncatesVoiceTranscriptBeforeSearch() {
    let env = Env::new();
    let _ = setup(&env);
    // `RestoreCollectionQueryLimit`: the limit belongs to this test's manager.
    // DEV: `Collection::new_collection(…, model)` is a collection naming the model, registered in memory under its
    // name (the failing one under a name of its own: both are "test/fixed-transcript" in v31).
    let collection_name = "voice-query-limit-test";
    env.mgr.voice_models().register("test/fixed-transcript", std::sync::Arc::new(FixedTranscriptVQModel { transcript: "cafézzzz".into(), fail: false }));
    let collection_op = env.create_collection_json(json!({
        "name": collection_name, "fields": [{"name": "title", "type": "string"}],
        "voice_query_model": {"model_name": "test/fixed-transcript"}
    }));
    assert!(collection_op.ok(), "{}", collection_op.error());
    let voice_collection = collection_op.get();
    assert!(voice_collection.add(r#"{"id":"caf","title":"caf"}"#).ok());
    assert!(voice_collection.add(r#"{"id":"cafe","title":"café"}"#).ok());
    assert!(voice_collection.add(r#"{"id":"cafez","title":"caféz"}"#).ok());
    assert!(voice_collection.add(r#"{"id":"cafezzz","title":"cafézzz"}"#).ok());
    assert!(voice_collection.add(r#"{"id":"cafezzzz","title":"cafézzzz"}"#).ok());

    let search = |voice_query: &str, query: &str| {
        voice_collection.search_params(&params(&[
            ("q", query), ("query_by", "title"), ("voice_query", voice_query),
            ("num_typos", "0"), ("prefix", "false"), ("drop_tokens_threshold", "0"),
        ]))
    };

    for (limit, expected) in [(0, "cafézzzz"), (3, "caf"), (4, "café"), (5, "caféz"), (7, "cafézzz"), (8, "cafézzzz"), (9, "cafézzzz")] {
        env.set_max_query_len(limit);
        let voice_result = search("audio", "");
        assert!(voice_result.ok(), "{}", voice_result.error());
        assert_eq!(expected, voice_result.get()["request_params"]["voice_query"]["transcribed_query"]);
        let direct_result = search("", expected);
        assert!(direct_result.ok(), "{}", direct_result.error());
        assert_eq!(1, voice_result.get()["found"]);
        assert_eq!(1, direct_result.get()["found"]);
        assert_eq!(1, voice_result.get()["hits"].size());
        assert_eq!(1, direct_result.get()["hits"].size());
        assert_eq!(direct_result.get()["hits"][0]["document"]["id"], voice_result.get()["hits"][0]["document"]["id"]);
        assert_eq!(direct_result.get()["hits"][0]["text_match"], voice_result.get()["hits"][0]["text_match"]);
    }

    env.mgr.voice_models().register("test/failing-transcript", std::sync::Arc::new(FixedTranscriptVQModel { transcript: "unused".into(), fail: true }));
    let failing_collection_op = env.create_collection_json(json!({
        "name": format!("{collection_name}-error"), "fields": [{"name": "title", "type": "string"}],
        "voice_query_model": {"model_name": "test/failing-transcript"}
    }));
    assert!(failing_collection_op.ok(), "{}", failing_collection_op.error());
    let failing_collection = failing_collection_op.get();
    let error_result = failing_collection.search_params(&params(&[("q", ""), ("query_by", "title"), ("voice_query", "audio")]));
    assert!(!error_result.ok());
    assert_eq!(422, error_result.code());
    assert_eq!("transcription failed", error_result.error());
}
"""),
]

# Remote embedding models (OpenAI): v31 runs these only with `api_key` set.
EDITS += [
    ("CatchPartialResponseFromRemoteEmbedding", 'OpenAIEmbedder embedder("", "", 0, false, "");',
     'let embedder = OpenAIEmbedder::new("", "", 0, false, "");'),
    ("CatchPartialResponseFromRemoteEmbedding", "embedder.get_error_json(req_body, 200, partial_json)",
     "embedder.get_error_json(&req_body, 200, &partial_json)"),
    ("HideOpenAIApiKey", "api_key.replace(5, api_key.size() - 5, api_key.size() - 5, '*')",
     "format!(\"{}{}\", &api_key[..5], \"*\".repeat(api_key.len() - 5))"),
]


# Disabled in v31 with stale expectations: rc25's answers (checked on a clean rc25 container).
EDITS += [("DISABLED_SearchingForRecordsWithSpecialChars", None, r'''
#[test]
fn DISABLED_SearchingForRecordsWithSpecialChars() {
    // Disabled in v31: its expectations predate v31's URL tokenization. v31 31.0.rc25 (checked on a clean
    // container) gives one highlight for `google` and finds nothing for `amazon.com`, `typesense` and `nb_sb_noss_2`;
    // the assertions below are rc25's answers, which the Rust server gives too.
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false),
                                 field!("url", field_types::STRING, false),
                                 field!("points", field_types::INT32, false),];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Amazon Home", "https://amazon.com/"]),
        strs(&["Google Home", "https://google.com///"]),
        strs(&["Github Issue", "https://github.com/typesense/typesense/issues/241"]),
        strs(&["Amazon Search", "https://www.amazon.com/s?k=phone&ref=nb_sb_noss_2"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["url"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "google",
                                 ["title", "url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // v31 (the test): 2 highlights, the url's `https://<mark>google</mark>.com///` too; rc25: the title only.
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("<mark>Google</mark> Home", results["hits"][0]["highlights"][0]["snippet"].s());

    // v31 (the test): 3, 2 and 1 found; rc25: none (a url is one token).
    for q in ["amazon.com", "typesense", "nb_sb_noss_2"] {
        results = search!(coll1, q, ["title", "url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY).get();
        assert_eq!(0, results["found"].i(), "{q}");
    }

    env.drop_collection("coll1");
}
''')]
