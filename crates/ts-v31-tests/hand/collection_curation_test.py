"""Hand edits of the collection_curation_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

# The fixture's `StemmerManager`: the manager's stemming dictionaries.
CPP_RULES = [
    (r"diversity_t (\w+);", r"auto \1 = DiversityShim::default();"),
    (r"diversity_t::similarity_methods::(\w+)", r"similarity_methods::\1"),
    (r"diversity_t::parse\((\w+), (\w+)\)", r"diversity_parse(&\1, &mut \2)"),
    # `Collection* c = nullptr;` then `c = op.get();`: one declaration.
    (r"Collection\s*\*\s*(\w+)\s*=\s*nullptr;(.*?)\n(\s*)\1 = ", r"\2\n\3auto \1 = "),
    (r"\n[ \t]*stemmerManager\.(?:dispose|init)\([^;]*\);", ""),
    (r"\bstemmerManager\.", "env.stemmer_manager()."),
]
RS_RULES = [
    (r'json\["rule"\]\["tags"\] \+= ("[^"]*");', r'json["rule"]["tags"].push_back(\1);'),
    (r"\*curation\.rule\.tags\.begin\(\)", "curation.rule.tags.iter().next().unwrap()"),
    (r"curation\.diversity\.similarity_equation\.size\(\)", "ts_engine::curation::diversity_metrics(&curation.diversity).len()"),
    (r"upsert_stemming_dictionary\(([^,()]+), (\w+)\)", r"upsert_stemming_dictionary(\1, &\2)"),
]


EDITS += [
    ("PinnedHitsSurviveSmallFilterResults", None, r"""
#[test]
fn PinnedHitsSurviveSmallFilterResults() {
    let env = Env::new();
    let fields = vec![field!("title", field_types::STRING, false),
                      field!("bucket", field_types::STRING, true),
                      field!("group_key", field_types::STRING, true)];
    let coll = env.create_collection("coll_pin_cap", 1, &fields, "").get();

    let add_doc = |id: &str, bucket: &str| {
        let doc = json!({"id": id, "title": id, "bucket": bucket, "group_key": id});
        assert!(coll.add(doc.dump()).ok());
    };
    add_doc("n1", "one");
    add_doc("n2", "two");
    add_doc("n3", "two");
    add_doc("p1", "pins");
    add_doc("p2", "pins");
    add_doc("p3", "pins");

    let pinned_hits = "p1:3,p2:4,p3:5";
    let run_search = |filter_by: &str, grouped: bool| {
        let group_by_fields: Vec<String> = if grouped { strs(&["group_key"]) } else { strs(&[]) };
        search!(coll, "*", ["title"], filter_by, EMPTY, EMPTY, [0], 20, 1, FREQUENCY, [false],
                Index::DROP_TOKENS_THRESHOLD, EMPTY, EMPTY, 10, "", 30, 5, "", 10,
                pinned_hits, "", group_by_fields, 1).get()
    };
    let get_hit_ids = |results: &Value, grouped: bool| -> Vec<String> {
        if grouped {
            results["grouped_hits"].as_array().unwrap().iter().map(|g| g["hits"][0]["document"]["id"].s()).collect()
        } else {
            results["hits"].as_array().unwrap().iter().map(|h| h["document"]["id"].s()).collect()
        }
    };

    for grouped in [false, true] {
        let mut results = run_search("bucket:=one", grouped);
        assert_eq!(4, results["found"].i(), "grouped={grouped}");
        assert_eq!(strs(&["n1", "p1", "p2", "p3"]), get_hit_ids(&results, grouped));

        results = run_search("bucket:=two", grouped);
        assert_eq!(5, results["found"].i(), "grouped={grouped}");
        assert_eq!(strs(&["n3", "n2", "p1", "p2", "p3"]), get_hit_ids(&results, grouped));
    }

    env.drop_collection("coll_pin_cap");
}
"""),
]

EDITS += [
    # `auto pinned_hits = "…";` then `pinned_hits = "…";` reassigned: a std::string in C++.
    ("PinnedAndHiddenHits", 'let mut pinned_hits = "13:1,4:2";', 'let mut pinned_hits = "13:1,4:2".to_string();'),
    # `{hidden_hits}` initializes the std::string parameter.
    ("PinnedAndHiddenHits", "EMPTY, [hidden_hits]).get();", "EMPTY, hidden_hits.clone()).get();"),
    # `curation_json["id"].get<std::string>() + std::to_string(i + 1)`.
    ("OverridesPagination", 'json!(curation_json["id"].s() + (i + 1).to_string())', 'json!(format!("{}{}", curation_json["id"].s(), i + 1))'),
]

# typesense#3107 (kept strict): this v31 test filters with a stray trailing backtick (``region:=act` ``), which the
# pull request also refuses. The refusal is checked and the search runs with the filter the test meant.
EDITS += [
    ("DynamicFilterMatchingMultipleRules",
     'let mut results = search!(coll1, "*", EMPTY, "region:=act`", EMPTY, EMPTY, [0]).get();',
     '// DEV typesense#3107: the stray backtick is refused; the search runs with the filter it meant.\n    assert_eq!("Could not parse the filter query: unbalanced backticks.", search!(coll1, "*", EMPTY, "region:=act`", EMPTY, EMPTY, [0]).error());\n    let mut results = search!(coll1, "*", EMPTY, "region:=act", EMPTY, EMPTY, [0]).get();'),
    ("DynamicFilterMatchingMultipleRules",
     '    results = search!(coll1, "*", EMPTY, "region:=act`", EMPTY, EMPTY, [0]).get();',
     '    results = search!(coll1, "*", EMPTY, "region:=act", EMPTY, EMPTY, [0]).get();'),
]
