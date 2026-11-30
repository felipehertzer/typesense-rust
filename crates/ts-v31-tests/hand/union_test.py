"""Hand edits of the union_test draft: (test, old, new), or (test, None, port) for a whole test."""

# The fixture's members and helpers, as the header defines them.
CPP_RULES = [
    (r"collectionManager\.do_union\(", "union_search!(env, "),
    (r"std::vector<nlohmann::json>\((\d+),\s*", r"json_vec(\1, "),
    (r"\b(setup[A-Z]\w*)\(\);", r"\1(&env);"),
]
EXTRA_MAPS = ["req_params"]

EDITS = []

def _block(tests, why):
    for t in tests:
        EDITS.append((t, f"#[test]\nfn {t}() {{", f"#[test]\n#[ignore = \"blocked: {why}\"]\nfn {t}() {{"))

# `search_cutoff_ms` is implemented (ts_search::budget).

# v31 races upserts of the searched documents against `do_union`'s highlighting (a use-after-free under ASAN).
# Here the searches read a snapshot of the collection; the same race runs with threads. The search starts
# without the 1 ms head start: a Rust union over 8 documents ends before it, and the test needs upserts while
# the search runs.
EDITS += [("UnionHighlightingUAFRaceASAN", None, r'''
#[test]
fn UnionHighlightingUAFRaceASAN() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
    let env = Env::new();
    let create_op = env.create_collection_json(parse(r#"{
        "name": "union_uaf_race",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "rank", "type": "int32"}
        ]
    }"#));
    assert!(create_op.ok());
    let coll = create_op.get();

    const HOT_DOCS: usize = 8;
    const ITERATIONS: usize = 80;
    let volatile_token = "uafsentinelzzzz";
    let dense_token_phrase = vec![volatile_token; 64].join(" ");
    let build_hot_doc = |i: usize, dense_doc0: bool| {
        json!({"id": format!("hot_{i}"), "title": if dense_doc0 && i == 0 { dense_token_phrase.clone() } else { volatile_token.to_string() }, "rank": (i + 1) as i32})
    };
    for i in 0..HOT_DOCS {
        assert!(coll.add_with(build_hot_doc(i, true).dump(), UPSERT, "", DIRTY_VALUES::COERCE_OR_REJECT).ok());
    }

    let union_calls = AtomicUsize::new(0);
    let mutation_batches = AtomicUsize::new(0);
    let total_mutations = AtomicUsize::new(0);
    let total_mutations_during_search = AtomicUsize::new(0);
    let union_hit_count = AtomicUsize::new(0);
    let union_nonempty_highlight_count = AtomicUsize::new(0);
    let union_title_highlight_count = AtomicUsize::new(0);

    for _ in 0..ITERATIONS {
        for j in 0..HOT_DOCS {
            assert!(coll.add_with(build_hot_doc(j, false).dump(), UPSERT, "", DIRTY_VALUES::COERCE_OR_REJECT).ok());
        }
        let local_searches = parse(r#"[
            {"collection": "union_uaf_race", "q": "uafsentinelzzzz", "query_by": "title", "highlight_fields": "title", "sort_by": "rank:desc"},
            {"collection": "union_uaf_race", "q": "missing_token_never_indexed", "query_by": "title", "highlight_fields": "title", "sort_by": "rank:desc"}
        ]"#);
        let search_done = AtomicBool::new(false);
        let search_ok = AtomicBool::new(false);
        let mut local_mutations = 0usize;
        let mut local_mutations_during_search = 0usize;
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut thread_req_params = params(&[("page", "1"), ("per_page", &HOT_DOCS.to_string())]);
                let thread_embedded_params = json_vec(2, json!({}));
                let mut thread_res = json!(null);
                let op = env.do_union(&mut thread_req_params, &thread_embedded_params, &local_searches, &mut thread_res, true);
                if op.ok() && thread_res["hits"].is_array() {
                    let hits = thread_res["hits"].as_array().unwrap();
                    let mut nonempty = 0;
                    let mut title = 0;
                    for hit in hits {
                        let Some(h) = hit.get("highlight").and_then(Value::as_object) else { continue };
                        if !h.is_empty() {
                            nonempty += 1;
                        }
                        match h.get("title") {
                            Some(Value::Object(t)) => {
                                let has_snippet = t.get("snippet").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
                                let has_matched = t.get("matched_tokens").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
                                if has_snippet || has_matched {
                                    title += 1;
                                }
                            }
                            Some(Value::Array(a)) if !a.is_empty() => title += 1,
                            _ => {}
                        }
                    }
                    union_hit_count.fetch_add(hits.len(), Relaxed);
                    union_nonempty_highlight_count.fetch_add(nonempty, Relaxed);
                    union_title_highlight_count.fetch_add(title, Relaxed);
                }
                search_ok.store(op.ok(), Relaxed);
                search_done.store(true, Release);
            });

            let mut dense_doc0 = false;
            for mutation_attempt in 0..512 {
                if search_done.load(Acquire) {
                    break;
                }
                dense_doc0 = !dense_doc0;
                let before = !search_done.load(Acquire);
                assert!(coll.add_with(build_hot_doc(0, dense_doc0).dump(), UPSERT, "", DIRTY_VALUES::COERCE_OR_REJECT).ok());
                local_mutations += 1;
                let after = !search_done.load(Acquire);
                if before && after {
                    local_mutations_during_search += 1;
                }
                if mutation_attempt % 16 == 15 {
                    std::thread::sleep(std::time::Duration::from_micros(200));
                } else {
                    std::thread::yield_now();
                }
            }
        });
        assert!(search_ok.load(Relaxed));

        assert!(coll.add_with(build_hot_doc(0, false).dump(), UPSERT, "", DIRTY_VALUES::COERCE_OR_REJECT).ok());
        local_mutations += 1;
        mutation_batches.fetch_add(1, Relaxed);
        total_mutations.fetch_add(local_mutations, Relaxed);
        total_mutations_during_search.fetch_add(local_mutations_during_search, Relaxed);
        union_calls.fetch_add(1, Relaxed);
    }

    assert!(union_calls.load(Relaxed) > 0);
    assert!(mutation_batches.load(Relaxed) > 0);
    assert!(total_mutations.load(Relaxed) > 0);
    assert!(total_mutations_during_search.load(Relaxed) > 0);
    assert!(union_hit_count.load(Relaxed) > 0);
    assert!(union_nonempty_highlight_count.load(Relaxed) > 0);
    assert!(union_title_highlight_count.load(Relaxed) > 0);
}
''')]

# The scoped search keys of v31's `AuthManager`: the key is created and the scoped keys authenticated by the Rust
# `AuthManager` (on its own store), which yields the embedded parameters the union gets.
EDITS += [("ScopedKeyLimitHitsAndFilterByAreEnforcedInUnionSearch", None, r'''
#[test]
fn ScopedKeyLimitHitsAndFilterByAreEnforcedInUnionSearch() {
    let env = Env::new();
    let mut req_params: BTreeMap<String, String> = BTreeMap::new(); let mut embedded_params: Vec<Value> = vec![]; let mut searches = json!(null); let mut json_res = json!(null); let now_ts = 0i64;
    setupScopedUnionProductsCollection(&env);

    let auth = env.auth_manager();
    let parent_key = ts_auth::ApiKey::new("UnionScopedSearchParentKey", "scoped search parent", vec!["documents:search".into()],
                                          vec!["ScopedUnionProducts".into()], ts_auth::FAR_FUTURE_TIMESTAMP);
    let key_op = auth.create_key(parent_key.clone());
    assert!(key_op.is_ok());

    let scoped_limit_key = ts_auth::generate_scoped_search_key(&parent_key.value, r#"{"limit_hits":5,"pinned_hits":"0:1"}"#);
    let authed = auth.authenticate("documents:search", &[ts_auth::CollectionKey::new("ScopedUnionProducts", scoped_limit_key)], &());
    assert!(authed.is_some());
    embedded_params = authed.unwrap().into_iter().map(Value::Object).collect();

    req_params = params(&[("page", "1"), ("per_page", "100")]);
    searches = parse(r#"[{"collection": "ScopedUnionProducts", "q": "*", "query_by": "title"}]"#);
    let mut search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok());
    assert_eq!(5, json_res["hits"].size());
    assert_eq!("0", json_res["hits"][0]["document"]["id"]);
    assert!(json_res["hits"][0]["curated"].b());
    json_res.clear();

    let scoped_filter_key = ts_auth::generate_scoped_search_key(&parent_key.value, r#"{"filter_by":"price:<10"}"#);
    let authed = auth.authenticate("documents:search", &[ts_auth::CollectionKey::new("ScopedUnionProducts", scoped_filter_key)], &());
    assert!(authed.is_some());
    embedded_params = authed.unwrap().into_iter().map(Value::Object).collect();

    req_params = params(&[("page", "1"), ("per_page", "100")]);
    searches = parse(r#"[{"collection": "ScopedUnionProducts", "q": "*", "query_by": "title", "pinned_hits": "49:1", "filter_by": "price:>=0"}]"#);
    search_op = union_search!(env, req_params, embedded_params, searches, json_res, now_ts);
    assert!(search_op.ok());
    assert_eq!(10, json_res["hits"].size());
    assert_eq!(10, json_res["found"]);
    for hit in json_res["hits"].as_array().unwrap() {
        assert_ne!("49", hit["document"]["id"]);
    }
    json_res.clear();
    req_params.clear();
}
''')]

# The `Config` limit of the test is this manager's (`set_max_query_len`); `RestoreLimit` is not needed.
EDITS += [("MaxQueryLengthTruncatesEachMember", None, r'''
#[test]
fn MaxQueryLengthTruncatesEachMember() {
    let env = Env::new();
    let created = env.create_collection("query_limit_union", 1, &vec![field!("title", field_types::STRING, false)], "");
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    assert!(collection.add(r#"{"id":"1","title":"café"}"#).ok());
    assert!(collection.add(r#"{"id":"2","title":"soap"}"#).ok());

    let run = |first: &str, second: &str| {
        let mut params = params(&[("max_query_len", "0")]);
        let embedded = vec![json!({}), json!({"max_query_len": 100})];
        let mut members = json!([]);
        for q in [first, second] {
            members.as_array_mut().unwrap().push(json!({"collection": "query_limit_union", "q": q, "query_by": "title",
                                                        "num_typos": 0, "prefix": false, "drop_tokens_threshold": 0}));
        }
        let mut response = json!(null);
        let op = env.do_union(&mut params, &embedded, &members, &mut response, true);
        assert!(op.ok(), "{}", op.error());
        assert!(!response.contains("error"), "{}", response.dump());
        response
    };
    env.set_max_query_len(0);
    let expected = run("café", "soap");
    assert_eq!(2, expected["found"]);
    let unbounded = run("cafézzzzzz", "soapzzzzzz");
    assert_eq!(0, unbounded["found"]);
    env.set_max_query_len(4);
    let truncated = run("cafézzzzzz", "soapzzzzzz");
    assert_eq!(expected["found"], truncated["found"]);
    assert_eq!(expected["hits"], truncated["hits"]);
    assert_eq!(expected["union_request_params"], truncated["union_request_params"]);
}
''')]

EDITS += [
    ("*", '(json_res["hits"][0]["text_match"]) > (json_res["hits"][1]["text_match"])',
     'json_res["hits"][0]["text_match"].i() > json_res["hits"][1]["text_match"].i()'),
    ("*", "let mut schema2 = schema;", "let mut schema2 = schema.clone();"),
    ("*", "let mut paints_schema_b = paints_schema_a;", "let mut paints_schema_b = paints_schema_a.clone();"),
    ("SearchCutoffCoversEverySubSearch", 'searches[0]["pinned_hits"] = "0:1";', 'searches[0]["pinned_hits"] = json!("0:1");'),
    ("SearchCutoffCoversEverySubSearch", 'searches[1]["filter_by"] = "category:=kitchen";', 'searches[1]["filter_by"] = json!("category:=kitchen");'),
]

EDITS += [
    ("SearchCutoffKeepsInfixMatchesFiltered", "let assert_only_kitchen = || {", "let assert_only_kitchen = |json_res: &Value| {"),
    ("SearchCutoffKeepsInfixMatchesFiltered", "assert_only_kitchen();", "assert_only_kitchen(&json_res);"),
]

# nlohmann compares an integer with a float by value (`ASSERT_EQ(2, 2.0)` holds); serde_json does not.
EDITS += [("Sorting", f'assert_eq!({n}, json_res["hits"][{h}]["document"]["rating"]);', f'assert_eq!({n}.0, json_res["hits"][{h}]["document"]["rating"]);')
          for n, h in [(2, 6), (0, 9), (0, 0), (2, 3)]]

# The test's clock (microseconds since the epoch) and a start one second back.
CPP_RULES += [
    (r"const auto current_time = std::chrono::duration_cast<std::chrono::microseconds>\(\s*std::chrono::system_clock::now\(\)\.time_since_epoch\(\)\)\.count\(\);",
     "auto current_time = now_micros_i64();"),
    (r"auto expired_start = current_time - std::chrono::duration_cast<std::chrono::microseconds>\(\s*std::chrono::seconds\(1\)\)\.count\(\);",
     "auto expired_start = current_time - 1000000;"),
]
