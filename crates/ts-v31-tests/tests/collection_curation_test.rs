//! v31 `test/collection_curation_test.cpp`, ported (see `src/lib.rs`).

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

/// `CollectionCurationTest::setupCollection`: the synonym set and the curation set `index`, then
/// `coll_mul_fields` (title, starring, cast, points) linked to the curation set, with
/// `test/multi_field_documents.jsonl`.
fn setup(env: &Env) -> Coll<'_> {
    env.synonym_manager().add_synonym_index("index", env.synonym_index("index"));
    env.curation_manager().add_curation_index("index", env.curation_index("index"));
    let fields = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, true),
        field!("cast", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];
    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();
    coll_mul_fields.set_curation_sets(strs(&["index"]));
    for line in fixture_lines("test/multi_field_documents.jsonl") {
        coll_mul_fields.add(&line);
    }
    coll_mul_fields
}

/// v31 `diversity_t`.
#[derive(Debug, Default)]
struct DiversityShim {
    similarity_equation: Vec<ts_engine::curation::SimilarityMetric>,
}

/// `diversity_t::parse(json, diversity)`.
fn diversity_parse(json: &Value, d: &mut DiversityShim) -> Op<bool> {
    match ts_engine::curation::diversity_from_rule(json) {
        Ok(m) => {
            d.similarity_equation = m;
            Op::ok_with(true)
        }
        Err(e) => Op::err(u32::from(e.code), e.message),
    }
}

/// `diversity_t::similarity_methods`.
#[allow(non_upper_case_globals)]
mod similarity_methods {
    use ts_engine::curation::SimilarityMethod;
    pub const equality: SimilarityMethod = SimilarityMethod::Equality;
    pub const jaccard: SimilarityMethod = SimilarityMethod::Jaccard;
    pub const vector_distance: SimilarityMethod = SimilarityMethod::VectorDistance;
}
#[test]
fn ExcludeIncludeExactQueryMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    Config::get_instance().set_enable_search_analytics(true);

    let mut ov_manager = env.curation_manager();

    let mut curation_json = json!({"id": "exclude-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});
    curation_json["excludes"] = json!(json!([]));
    *cxx_at(&mut curation_json["excludes"], 0) = json!({});
    cxx_at(&mut curation_json["excludes"], 0)["id"] = json!("4");

    *cxx_at(&mut curation_json["excludes"], 1) = json!({});
    cxx_at(&mut curation_json["excludes"], 1)["id"] = json!("11");

    let mut curation = curation_t::default();
    curation_t::parse(&curation_json, "", &mut curation);

    ov_manager.upsert_curation_item("index", &curation_json);

    let mut facets: Vec<String> = strs(&["cast"]);

    let mut res_op = search!(coll_mul_fields, "of", ["title"], "", facets, EMPTY, [0], 10);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(3, results["found"].i());
    assert_eq!(6 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("12", results["hits"][0]["document"]["id"].s());
    assert_eq!("5", results["hits"][1]["document"]["id"].s());
    assert_eq!("17", results["hits"][2]["document"]["id"].s());

    // include
    let mut curation_json_include =
        json!({"id": "include-rule", "rule": {"query": "in", "match": curation_t::MATCH_EXACT}});
    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("0");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    *cxx_at(&mut curation_json_include["includes"], 1) = json!({});
    cxx_at(&mut curation_json_include["includes"], 1)["id"] = json!("3");
    cxx_at(&mut curation_json_include["includes"], 1)["position"] = json!(2);

    ov_manager.upsert_curation_item("index", &curation_json_include);

    res_op = search!(coll_mul_fields, "in", ["title"], "", EMPTY, EMPTY, [0], 10);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(3, results["found"].i());
    assert!(!results.contains("metadata"));

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("3", results["hits"][1]["document"]["id"].s());
    assert_eq!("13", results["hits"][2]["document"]["id"].s());

    // curated results should be marked as such
    assert_eq!(true, results["hits"][0]["curated"].b());
    assert_eq!(true, results["hits"][1]["curated"].b());
    assert_eq!(0, results["hits"][2].count("curated"));

    ov_manager.delete_curation_item("index", "exclude-rule");
    ov_manager.delete_curation_item("index", "include-rule");

    // contains cases

    let mut curation_contains_inc =
        json!({"id": "include-rule", "rule": {"query": "will", "match": curation_t::MATCH_CONTAINS}});
    curation_contains_inc["includes"] = json!(json!([]));
    *cxx_at(&mut curation_contains_inc["includes"], 0) = json!({});
    cxx_at(&mut curation_contains_inc["includes"], 0)["id"] = json!("0");
    cxx_at(&mut curation_contains_inc["includes"], 0)["position"] = json!(1);

    *cxx_at(&mut curation_contains_inc["includes"], 1) = json!({});
    cxx_at(&mut curation_contains_inc["includes"], 1)["id"] = json!("1");
    cxx_at(&mut curation_contains_inc["includes"], 1)["position"] = json!(7); // purposely setting it way out

    ov_manager.upsert_curation_item("index", &curation_contains_inc);

    res_op = search!(coll_mul_fields, "will smith", ["title"], "", EMPTY, EMPTY, [0], 10);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!(4, results["found"].i());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("3", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("1", results["hits"][3]["document"]["id"].s());

    // partial word should not match
    res_op = search!(coll_mul_fields, "dowillow", ["title"], "", EMPTY, EMPTY, [0], 10);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();

    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"].i());

    // ability to disable curations
    let mut enable_curations = false;
    res_op = search!(
        coll_mul_fields,
        "will",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        0,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        10000,
        true,
        false,
        enable_curations
    );
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());

    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    enable_curations = true.clone();
    res_op = search!(
        coll_mul_fields,
        "will",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        0,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        10000,
        true,
        false,
        enable_curations
    );
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!(4, results["found"].i());

    ov_manager.delete_curation_item("index", "include-rule");
    Config::get_instance().set_enable_search_analytics(false);
}

#[test]
fn OverrideJSONValidation() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut exclude_json = json!({"id": "exclude-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});

    let mut ov_manager = env.curation_manager();

    exclude_json["excludes"] = json!(json!([]));
    *cxx_at(&mut exclude_json["excludes"], 0) = json!({});
    cxx_at(&mut exclude_json["excludes"], 0)["id"] = json!(11);

    let mut curation1 = curation_t::default();
    let mut parse_op = curation_t::parse(&exclude_json, "", &mut curation1);

    assert!(!parse_op.ok());
    assert_eq!("Exclusion `id` must be a string.", parse_op.error());

    let mut include_json = json!({"id": "include-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});

    include_json["includes"] = json!(json!([]));
    *cxx_at(&mut include_json["includes"], 0) = json!({});
    cxx_at(&mut include_json["includes"], 0)["id"] = json!("11");

    let mut curation2 = curation_t::default();
    parse_op = curation_t::parse(&include_json, "", &mut curation2);

    assert!(!parse_op.ok());
    assert_eq!("Inclusion definition must define both `id` and `position` keys.", parse_op.error());

    cxx_at(&mut include_json["includes"], 0)["position"] = json!("1");

    parse_op = curation_t::parse(&include_json, "", &mut curation2);
    assert!(!parse_op.ok());
    assert_eq!("Inclusion `position` must be an integer.", parse_op.error());

    cxx_at(&mut include_json["includes"], 0)["position"] = json!(1);
    parse_op = curation_t::parse(&include_json, "", &mut curation2);
    assert!(parse_op.ok(), "{}", parse_op.error());

    let mut include_json2 = json!({"id": "include-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});

    parse_op = curation_t::parse(&include_json2, "", &mut curation2);
    assert!(!parse_op.ok());
    assert_eq!(
        "Must contain one of: `includes`, `excludes`, `metadata`, `filter_by`, `sort_by`, `remove_matched_tokens`, `replace_query`.",
        parse_op.error()
    );

    include_json2["includes"] = json!(json!([]));
    *cxx_at(&mut include_json2["includes"], 0) = json!(100);

    parse_op = curation_t::parse(&include_json2, "", &mut curation2);
    assert!(!parse_op.ok());
    assert_eq!("The `includes` value must be an array of objects.", parse_op.error());

    let mut exclude_json2 = json!({"id": "exclude-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});

    exclude_json2["excludes"] = json!(json!([]));
    *cxx_at(&mut exclude_json2["excludes"], 0) = json!("100");

    parse_op = curation_t::parse(&exclude_json2, "", &mut curation2);
    assert!(!parse_op.ok());
    assert_eq!("The `excludes` value must be an array of objects.", parse_op.error());
}

#[test]
fn IncludeHitsFilterOverrides() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    // Check facet field highlight for overridden results
    let mut curation_json_include = json!({"id": "include-rule", "rule": {"query": "not-found", "match": curation_t::MATCH_EXACT}, "metadata": {"foo": "bar"}});
    let mut ov_manager = env.curation_manager();

    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("0");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    *cxx_at(&mut curation_json_include["includes"], 1) = json!({});
    cxx_at(&mut curation_json_include["includes"], 1)["id"] = json!("2");
    cxx_at(&mut curation_json_include["includes"], 1)["position"] = json!(2);

    curation_json_include["filter_curated_hits"] = json!(true);

    ov_manager.upsert_curation_item("index", &curation_json_include);

    let mut curations = ov_manager.list_curation_items("index", 0, 0).get();
    assert_eq!(1 as usize, curations.size());
    let mut curation_json = curations[0].clone();
    assert!(curation_json.contains("filter_curated_hits"));
    assert!(curation_json["filter_curated_hits"].b());

    let mut results = search!(
        coll_mul_fields,
        "not-found",
        ["title"],
        "points:>70",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("bar", results["metadata"]["foo"].s());

    // disable filter curation option
    curation_json_include["filter_curated_hits"] = json!(false);
    ov_manager.upsert_curation_item("index", &curation_json_include);
    results = search!(
        coll_mul_fields,
        "not-found",
        ["title"],
        "points:>70",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    // remove filter curation option: by default no filtering should be done
    curation_json_include.erase("filter_curated_hits");
    ov_manager.upsert_curation_item("index", &curation_json_include);
    results = search!(
        coll_mul_fields,
        "not-found",
        ["title"],
        "points:>70",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    // query param configuration should take precedence over curation level config
    results = search!(
        coll_mul_fields,
        "not-found",
        ["title"],
        "points:>70",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        32767,
        32767,
        2,
        1
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    // try disabling and overriding

    curation_json_include["filter_curated_hits"] = json!(false);
    ov_manager.upsert_curation_item("index", &curation_json_include);

    results = search!(
        coll_mul_fields,
        "not-found",
        ["title"],
        "points:>70",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        32767,
        32767,
        2,
        1
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    // try enabling and overriding
    curation_json_include["filter_curated_hits"] = json!(true);
    ov_manager.upsert_curation_item("index", &curation_json_include);

    results = search!(
        coll_mul_fields,
        "not-found",
        ["title"],
        "points:>70",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        32767,
        32767,
        2,
        0
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
}

#[test]
fn ExcludeIncludeFacetFilterQuery() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    // Check facet field highlight for overridden results
    let mut curation_json_include =
        json!({"id": "include-rule", "rule": {"query": "not-found", "match": curation_t::MATCH_EXACT}});
    let mut ov_manager = env.curation_manager();

    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("0");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    *cxx_at(&mut curation_json_include["includes"], 1) = json!({});
    cxx_at(&mut curation_json_include["includes"], 1)["id"] = json!("2");
    cxx_at(&mut curation_json_include["includes"], 1)["position"] = json!(2);

    ov_manager.upsert_curation_item("index", &curation_json_include);

    let mut curations = ov_manager.list_curation_items("index", 0, 0).get();
    assert_eq!(1 as usize, curations.size());
    let mut curation_json = curations[0].clone();
    assert!(!curation_json.contains("filter_by"));
    assert!(curation_json.contains("remove_matched_tokens"));
    assert!(curation_json.contains("filter_curated_hits"));
    assert!(!curation_json["remove_matched_tokens"].b());
    assert!(!curation_json["filter_curated_hits"].b());

    let mut results = search!(
        coll_mul_fields,
        "not-found",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will"
    )
    .get();

    assert_eq!("<mark>Will</mark> Ferrell", results["facet_counts"][0]["counts"][0]["highlighted"].s());
    assert_eq!("Will Ferrell", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());

    ov_manager.delete_curation_item("index", "include-rule");

    // facet count is okay when results are excluded
    let mut curation_json_exclude =
        json!({"id": "exclude-rule", "rule": {"query": "the", "match": curation_t::MATCH_EXACT}});
    curation_json_exclude["excludes"] = json!(json!([]));
    *cxx_at(&mut curation_json_exclude["excludes"], 0) = json!({});
    cxx_at(&mut curation_json_exclude["excludes"], 0)["id"] = json!("10");

    ov_manager.upsert_curation_item("index", &curation_json_exclude);

    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: scott"
    )
    .get();

    assert_eq!(9, results["found"].i());

    // "count" would be `2` without exclusion
    assert_eq!("<mark>Scott</mark> Glenn", results["facet_counts"][0]["counts"][0]["highlighted"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());

    assert_eq!("Kristin <mark>Scott</mark> Thomas", results["facet_counts"][0]["counts"][1]["highlighted"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"].i());

    // ensure per_page is respected
    // first with per_page = 0
    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        0,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: scott"
    )
    .get();

    assert_eq!(9, results["found"].i());
    assert_eq!(0 as usize, results["hits"].size());

    ov_manager.delete_curation_item("index", "exclude-rule");

    // now with per_page = 1, and an include query

    ov_manager.upsert_curation_item("index", &curation_json_include);
    results = search!(
        coll_mul_fields,
        "not-found",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        1,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        ""
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // should be able to replace existing curation
    curation_json_include["rule"]["query"] = json!("found");
    ov_manager.upsert_curation_item("index", &curation_json_include);
    assert_eq!("found", ov_manager.list_curation_items("index", 0, 0).get()[0]["rule"]["query"].s());

    ov_manager.delete_curation_item("index", "include-rule");
}

#[test]
fn FilterCuratedHitsSlideToCoverMissingSlots() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    // when some of the curated hits are filtered away, lower ranked hits must be pulled up
    let mut curation_json_include =
        json!({"id": "include-rule", "rule": {"query": "scott", "match": curation_t::MATCH_EXACT}});

    let mut ov_manager = env.curation_manager();

    // first 2 hits won't match the filter, 3rd position should float up to position 1
    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("7");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    *cxx_at(&mut curation_json_include["includes"], 1) = json!({});
    cxx_at(&mut curation_json_include["includes"], 1)["id"] = json!("17");
    cxx_at(&mut curation_json_include["includes"], 1)["position"] = json!(2);

    *cxx_at(&mut curation_json_include["includes"], 2) = json!({});
    cxx_at(&mut curation_json_include["includes"], 2)["id"] = json!("10");
    cxx_at(&mut curation_json_include["includes"], 2)["position"] = json!(3);

    curation_json_include["filter_curated_hits"] = json!(true);

    ov_manager.upsert_curation_item("index", &curation_json_include);

    let mut results = search!(
        coll_mul_fields,
        "scott",
        ["starring"],
        "points:>55",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        ""
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("10", results["hits"][0]["document"]["id"].s());
    assert_eq!("11", results["hits"][1]["document"]["id"].s());
    assert_eq!("12", results["hits"][2]["document"]["id"].s());

    // another curation where there is an ID missing in the middle
    curation_json_include = json!({"id": "include-rule", "rule": {"query": "glenn", "match": curation_t::MATCH_EXACT}});

    // middle hit ("10") will not satisfy filter, so "11" will move to position 2
    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("9");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    *cxx_at(&mut curation_json_include["includes"], 1) = json!({});
    cxx_at(&mut curation_json_include["includes"], 1)["id"] = json!("10");
    cxx_at(&mut curation_json_include["includes"], 1)["position"] = json!(2);

    *cxx_at(&mut curation_json_include["includes"], 2) = json!({});
    cxx_at(&mut curation_json_include["includes"], 2)["id"] = json!("11");
    cxx_at(&mut curation_json_include["includes"], 2)["position"] = json!(3);

    curation_json_include["filter_curated_hits"] = json!(true);

    ov_manager.upsert_curation_item("index", &curation_json_include);

    results = search!(
        coll_mul_fields,
        "glenn",
        ["starring"],
        "points:[43,86]",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        ""
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("9", results["hits"][0]["document"]["id"].s());
    assert_eq!("11", results["hits"][1]["document"]["id"].s());
}

#[test]
fn SimpleOverrideStopProcessing() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("price", field_types::FLOAT, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["price"] = json!(399.99);
    doc1["points"] = json!(30);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Fast Joggers");
    doc2["price"] = json!(49.99);
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Comfortable Sneakers");
    doc3["price"] = json!(19.99);
    doc3["points"] = json!(1);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json_include = json!({"id": "include-rule-1", "rule": {"query": "shoes", "match": curation_t::MATCH_EXACT}, "stop_processing": false});

    // first 2 hits won't match the filter, 3rd position should float up to position 1
    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("2");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    let mut curation_include1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json_include, "include-rule-1", &mut curation_include1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json_include);

    curation_json_include["id"] = json!("include-rule-2");
    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("1");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(2);

    let mut curation_include2 = curation_t::default();
    op = curation_t::parse(&curation_json_include, "include-rule-2", &mut curation_include2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json_include);

    let mut results = search!(coll1, "shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    // now with stop processing enabled for the first rule
    curation_json_include = json!({"id": "include-rule-1", "rule": {"query": "shoes", "match": curation_t::MATCH_EXACT}, "stop_processing": true});
    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("2");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);
    ov_manager.upsert_curation_item("index", &curation_json_include);

    results = search!(coll1, "shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // check that default value for stop_processing is true

    let mut curation_json_test =
        json!({"id": "include-rule-test", "rule": {"query": "fast", "match": curation_t::MATCH_CONTAINS}});

    curation_json_test["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_test["includes"], 0) = json!({});
    cxx_at(&mut curation_json_test["includes"], 0)["id"] = json!("2");
    cxx_at(&mut curation_json_test["includes"], 0)["position"] = json!(1);

    let mut curation_include_test = curation_t::default();
    op = curation_t::parse(&curation_json_test, "include-rule-test", &mut curation_include_test);
    assert!(op.ok(), "{}", op.error());
    assert!(curation_include_test.stop_processing);
}

#[test]
fn IncludeOverrideWithFilterBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("price", field_types::FLOAT, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["price"] = json!(399.99);
    doc1["points"] = json!(30);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Fast Shoes");
    doc2["price"] = json!(49.99);
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Comfortable Shoes");
    doc3["price"] = json!(199.99);
    doc3["points"] = json!(1);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json_include = json!({"id": "include-rule-1", "rule": {"query": "shoes", "match": curation_t::MATCH_EXACT}, "filter_curated_hits": false, "stop_processing": false, "remove_matched_tokens": false, "filter_by": "price: >55"});

    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("2");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    let mut curation_include1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json_include, "include-rule-1", &mut curation_include1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json_include);

    let mut results = search!(coll1, "shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // when filter by does not match any result, curated result should still show up
    // because `filter_curated_hits` is false
    results =
        search!(coll1, "shoes", ["name"], "points:1000", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // when bad filter by clause is used in curation
    curation_json_include = json!({"id": "include-rule-2", "rule": {"query": "test", "match": curation_t::MATCH_EXACT}, "filter_curated_hits": false, "stop_processing": false, "remove_matched_tokens": false, "filter_by": "price >55"});

    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("2");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    let mut curation_include2 = curation_t::default();
    op = curation_t::parse(&curation_json_include, "include-rule-2", &mut curation_include2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json_include);

    results = search!(coll1, "random-name", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, results["hits"].size());
}

#[test]
fn ReplaceQuery() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["points"] = json!(30);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Fast Shoes");
    doc2["points"] = json!(50);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Comfortable Socks");
    doc3["points"] = json!(1);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": {
            "query": "boots",
            "match": "exact"
        },
        "replace_query": "shoes"
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(coll1, "boots", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // don't allow both remove_matched_tokens and replace_query
    curation_json["remove_matched_tokens"] = json!(true);
    op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(!op.ok());
    assert_eq!("Only one of `replace_query` or `remove_matched_tokens` can be specified.", op.error());

    // it's okay when it's explicitly set to false
    curation_json["remove_matched_tokens"] = json!(false);
    op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
}

#[test]
fn ReplaceWildcardQueryWithKeyword() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["points"] = json!(30);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Fast Shoes");
    doc2["points"] = json!(50);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Comfortable Socks");
    doc3["points"] = json!(1);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": {
            "query": "*",
            "match": "exact"
        },
        "replace_query": "shoes"
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(coll1, "*", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // should return an error message when query_by is not sent
    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0);
    assert!(!res_op.ok());
    assert_eq!("Missing `query_by` parameter.", res_op.error());
}

#[test]
fn BothFilterByAndQueryMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "enable_nested_fields": true,
            "fields": [
                 {"name": "title", "type": "string"},
                 {"name": "storiesIds", "type": "object[]"}
            ]
        }"#,
    );

    let coll1 = env.create_collection_json(schema.clone()).get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = parse(
        r#"{
       "id": "16b2e68b-b0a0-4b6f-aada-403277b5df7b",
       "title": "First document in curation",
       "storiesIds": [{"id": "a94f4198-c22d-4a67-9993-370f69243cc9"}]
    }"#,
    );

    let mut doc2 = parse(
        r#"{
       "id": "ff62dbec-7510-4688-9186-d89106e6566f",
       "title": "Second document in curation",
       "storiesIds": [{"id": "a94f4198-c22d-4a67-9993-370f69243cc9"}]
    }"#,
    );

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    // additional documents with same story ID
    let mut docN = json!({});
    docN["title"] = json!("Additional document");
    docN["storiesIds"] = json!(json!([]));
    *cxx_at(&mut docN["storiesIds"], 0) = json!({});
    cxx_at(&mut docN["storiesIds"], 0)["id"] = json!("a94f4198-c22d-4a67-9993-370f69243cc9");

    for i in 0..5 {
        docN["id"] = json!(format!("{}{}", "id", (i).to_string()));
        assert!(coll1.add(docN.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": {
         "query": "*",
         "match": "exact",
         "filter_by": "storiesIds.id:=[a94f4198-c22d-4a67-9993-370f69243cc9]"
       },
       "includes": [
         {"id": "16b2e68b-b0a0-4b6f-aada-403277b5df7b", "position": 1},
         {"id": "ff62dbec-7510-4688-9186-d89106e6566f", "position": 2}
       ],
       "filter_curated_hits": true,
       "stop_processing": true
     }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "storiesIds.id:=[a94f4198-c22d-4a67-9993-370f69243cc9]",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        0
    )
    .get();

    assert_eq!(7 as usize, results["hits"].size());
    assert_eq!("16b2e68b-b0a0-4b6f-aada-403277b5df7b", results["hits"][0]["document"]["id"].s());
    assert_eq!("ff62dbec-7510-4688-9186-d89106e6566f", results["hits"][1]["document"]["id"].s());
}

#[test]
fn RuleQueryMustBeCaseInsensitive() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["points"] = json!(30);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Tennis Ball");
    doc2["points"] = json!(50);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Golf Ball");
    doc3["points"] = json!(1);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": {
            "query": "GrEat",
            "match": "contains"
        },
        "replace_query": "amazing"
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    curation_json = parse(
        r#"{
       "id": "rule-2",
       "rule": {
            "query": "BaLL",
            "match": "contains"
        },
        "filter_by": "points: 1"
    }"#,
    );

    let mut curation_rule2 = curation_t::default();
    op = curation_t::parse(&curation_json, "rule-2", &mut curation_rule2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results =
        search!(coll1, "great shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "ball", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
}

#[test]
fn RuleQueryWithAccentedChars() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("color", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Green");
    doc1["color"] = json!("Green");
    doc1["points"] = json!(30);

    assert!(coll1.add(doc1.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": {
            "query": "Grün",
            "match": "contains"
        },
        "filter_by":"color:green",
        "filter_curated_hits":true
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(coll1, "grün", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
}

#[test]
fn WindowForRule() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["points"] = json!(30);
    assert!(coll1.add(doc1.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": {
            "query": "boots",
            "match": "exact"
        },
        "replace_query": "shoes"
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(coll1, "boots", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // rule must not match when window_start is set into the future
    curation_json["effective_from_ts"] = json!(35677971263i64); // year 3100, here we come! ;)
    op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results = search!(coll1, "boots", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, results["hits"].size());

    // rule must not match when window_end is set into the past
    curation_json["effective_from_ts"] = json!(-1);
    curation_json["effective_to_ts"] = json!(965388863);
    op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results = search!(coll1, "boots", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, results["hits"].size());

    // resetting both should bring the curation back in action
    curation_json["effective_from_ts"] = json!(965388863);
    curation_json["effective_to_ts"] = json!(35677971263i64);
    op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results = search!(coll1, "boots", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, results["hits"].size());
}

#[test]
fn FilterRule() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["points"] = json!(30);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Fast Shoes");
    doc2["points"] = json!(50);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Comfortable Socks");
    doc3["points"] = json!(1);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": {
            "query": "*",
            "match": "exact",
            "filter_by": "points: 50"
        },
        "includes": [{
            "id": "0",
            "position": 1
        }]
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results =
        search!(coll1, "*", EMPTY, "points: 50", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // empty query should not trigger curation even though it will be deemed as wildcard search
    results = search!(coll1, "", ["name"], "points: 50", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // check to_json
    let mut curation_json_ser = curation_rule.to_json();
    assert_eq!("points: 50", curation_json_ser["rule"]["filter_by"]);

    // without q/match
    curation_json = parse(
        r#"{
       "id": "rule-2",
       "rule": {
            "filter_by": "points: 1"
        },
        "includes": [{
            "id": "0",
            "position": 1
        }]
    }"#,
    );

    let mut curation_rule2 = curation_t::default();
    op = curation_t::parse(&curation_json, "rule-2", &mut curation_rule2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results =
        search!(coll1, "socks", ["name"], "points: 1", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    curation_json_ser = curation_rule2.to_json();
    assert_eq!("points: 1", curation_json_ser["rule"]["filter_by"]);
    assert_eq!(0, curation_json_ser["rule"].count("query"));
    assert_eq!(0, curation_json_ser["rule"].count("match"));
}

#[test]
fn CurationGroupingNonCuratedHitsShouldNotAppearOutside() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("group_id", field_types::STRING, true)];

    let coll1 = env.create_collection("coll1", 3, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc = json!({});
    doc["id"] = json!("1");
    doc["title"] = json!("The Harry Potter 1");
    doc["group_id"] = json!("hp");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["title"] = json!("The Harry Potter 2");
    doc["group_id"] = json!("hp");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("3");
    doc["title"] = json!("Lord of the Rings");
    doc["group_id"] = json!("lotr");
    assert!(coll1.add(doc.dump()).ok());

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": {
            "query": "*",
            "match": "exact"
        },
        "includes": [{
            "id": "2",
            "position": 1
        }]
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "rule-1", &mut curation_rule);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    curation_json = parse(
        r#"{
       "id": "rule-2",
       "rule": {
            "query": "the",
            "match": "exact"
        },
        "includes": [{
            "id": "2",
            "position": 1
        }]
    }"#,
    );

    let mut curation_rule2 = curation_t::default();
    op = curation_t::parse(&curation_json, "rule-2", &mut curation_rule2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(
        coll1,
        "*",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        "",
        EMPTY,
        ["group_id"],
        2
    )
    .get();

    // when only one of the 2 records belonging to a group is used for curation, the other record
    // should also appear

    assert_eq!(3, results["found"].i());

    assert_eq!(2 as usize, results["grouped_hits"][0]["hits"].size());
    assert_eq!(1 as usize, results["grouped_hits"][1]["hits"].size());

    assert_eq!("2", results["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["grouped_hits"][0]["hits"][1]["document"]["id"].s());
    assert_eq!("3", results["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    // same for keyword search
    results = search!(
        coll1,
        "the",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        "",
        EMPTY,
        ["group_id"],
        2
    )
    .get();

    // when only one of the 2 records belonging to a group is used for curation, the other record
    // should also appear

    assert_eq!(3, results["found"].i());

    assert_eq!(2 as usize, results["grouped_hits"][0]["hits"].size());
    assert_eq!(1 as usize, results["grouped_hits"][1]["hits"].size());

    assert_eq!("2", results["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["grouped_hits"][0]["hits"][1]["document"]["id"].s());
    assert_eq!("3", results["grouped_hits"][1]["hits"][0]["document"]["id"].s());
}

#[test]
fn PinnedAndHiddenHits() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut pinned_hits = "13:1,4:2".to_string();
    let mut ov_manager = env.curation_manager();

    // basic pinning

    let mut results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(10, results["found"].i());
    assert_eq!("13", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
    assert_eq!("11", results["hits"][2]["document"]["id"].s());
    assert_eq!("16", results["hits"][3]["document"]["id"].s());
    assert_eq!("6", results["hits"][4]["document"]["id"].s());

    // pinning + filtering
    results = search!(
        coll_mul_fields,
        "of",
        ["title"],
        "points:>58",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(5, results["found"].i());
    assert_eq!("13", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
    assert_eq!("11", results["hits"][2]["document"]["id"].s());
    assert_eq!("12", results["hits"][3]["document"]["id"].s());
    assert_eq!("5", results["hits"][4]["document"]["id"].s());

    // pinning + filtering with filter_curated_hits: true
    pinned_hits = "14:1,4:2".to_string();

    results = search!(
        coll_mul_fields,
        "of",
        ["title"],
        "points:>58",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        32767,
        32767,
        2,
        1
    )
    .get();

    assert_eq!(4, results["found"].i());
    assert_eq!("14", results["hits"][0]["document"]["id"].s());
    assert_eq!("11", results["hits"][1]["document"]["id"].s());
    assert_eq!("12", results["hits"][2]["document"]["id"].s());
    assert_eq!("5", results["hits"][3]["document"]["id"].s());

    assert_eq!("The Silence <mark>of</mark> the Lambs", results["hits"][1]["highlights"][0]["snippet"].s());
    assert_eq!("Confessions <mark>of</mark> a Shopaholic", results["hits"][2]["highlights"][0]["snippet"].s());
    assert_eq!("Percy Jackson: Sea <mark>of</mark> Monsters", results["hits"][3]["highlights"][0]["snippet"].s());

    // both pinning and hiding

    pinned_hits = "13:1,4:2".to_string();
    let mut hidden_hits = ("11,16").to_string();
    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        hidden_hits
    )
    .get();

    assert_eq!("13", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
    assert_eq!("6", results["hits"][2]["document"]["id"].s());

    // paginating such that pinned hits appear on second page
    pinned_hits = "13:4,4:5".to_string();

    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        2,
        2,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        hidden_hits
    )
    .get();

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("13", results["hits"][1]["document"]["id"].s());

    // take precedence over curation rules

    let mut curation_json_include =
        json!({"id": "include-rule", "rule": {"query": "the", "match": curation_t::MATCH_EXACT}});

    // trying to include an ID that is also being hidden via `hidden_hits` query param will not work
    // as pinned and hidden hits will take precedence over curation rules
    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("11");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(2);

    *cxx_at(&mut curation_json_include["includes"], 1) = json!({});
    cxx_at(&mut curation_json_include["includes"], 1)["id"] = json!("8");
    cxx_at(&mut curation_json_include["includes"], 1)["position"] = json!(1);

    let mut curation_include = curation_t::default();
    curation_t::parse(&curation_json_include, "", &mut curation_include);

    ov_manager.upsert_curation_item("index", &curation_json_include);

    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        EMPTY,
        hidden_hits.clone()
    )
    .get();

    assert_eq!(8, results["found"].i());
    assert_eq!("8", results["hits"][0]["document"]["id"].s());
    assert_eq!("6", results["hits"][1]["document"]["id"].s());
}

#[test]
fn PinnedHitsSmallerThanPageSize() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut pinned_hits = "17:1,13:4,11:3";
    let mut ov_manager = env.curation_manager();

    // pinned hits larger than page size: check that pagination works

    // without curations:
    // 11, 16, 6, 8, 1, 0, 10, 4, 13, 17

    let mut results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        8,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    let mut expected_ids_p1: Vec<i64> = vec![17, 16, 11, 13, 6, 8, 1, 0];

    assert_eq!(10, results["found"].i());
    assert_eq!(8 as usize, results["hits"].size());

    for i in 0..8 {
        assert_eq!(expected_ids_p1[i], (results["hits"][i]["document"]["id"].s()).parse::<i64>().unwrap());
    }

    let mut expected_ids_p2: Vec<i64> = vec![10, 4];

    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        8,
        2,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(10, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    for i in 0..2 {
        assert_eq!(expected_ids_p2[i], (results["hits"][i]["document"]["id"].s()).parse::<i64>().unwrap());
    }
}

#[test]
fn PinnedHitsLargerThanPageSize() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut pinned_hits = "6:1,1:2,16:3,11:4";
    let mut ov_manager = env.curation_manager();

    // pinned hits larger than page size: check that pagination works

    let mut results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        2,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(10, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("6", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        2,
        2,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(10, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("16", results["hits"][0]["document"]["id"].s());
    assert_eq!("11", results["hits"][1]["document"]["id"].s());

    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        2,
        3,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(10, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("8", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
}

#[test]
fn PinnedHitsWhenThereAreNotEnoughResults() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut pinned_hits = "6:1,1:2,11:5";
    let mut ov_manager = env.curation_manager();

    // multiple pinned hits specified, but query produces no result

    let mut results = search!(
        coll_mul_fields,
        "not-foundquery",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("6", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("11", results["hits"][2]["document"]["id"].s());

    // multiple pinned hits but only single result
    results = search!(
        coll_mul_fields,
        "burgundy",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());

    assert_eq!("6", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());
    assert_eq!("11", results["hits"][3]["document"]["id"].s());
}

#[test]
fn HiddenHitsHidingSingleResult() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut records: Vec<Vec<String>> = vec![strs(&["Down There by the Train"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut hidden_hits = ("0").to_string();
    let mut results = search!(
        coll1,
        "the train",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        "",
        hidden_hits
    )
    .get();

    assert_eq!(0, results["found"].i());
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll1,
        "the train",
        ["title"],
        "points:0",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        "",
        hidden_hits
    )
    .get();

    assert_eq!(0, results["found"].i());
    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn PinnedHitsGrouping() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut pinned_hits = "6:1,8:1,1:2,13:3";
    let mut ov_manager = env.curation_manager();

    // without any grouping parameter, only the first ID in a position should be picked
    // and other IDs should appear in their original positions

    let mut results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    assert_eq!(10, results["found"].i());
    assert_eq!("6", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("13", results["hits"][2]["document"]["id"].s());
    assert_eq!("11", results["hits"][3]["document"]["id"].s());

    // pinned hits should be marked as curated
    assert_eq!(true, results["hits"][0]["curated"].b());
    assert_eq!(true, results["hits"][1]["curated"].b());
    assert_eq!(true, results["hits"][2]["curated"].b());
    assert_eq!(0, results["hits"][3].count("curated"));

    // with grouping

    results = search!(
        coll_mul_fields,
        "the",
        ["title"],
        "",
        ["starring"],
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "starring: will",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        ["cast"],
        2
    )
    .get();

    assert_eq!(9, results["found"].i());

    assert_eq!(1 as usize, results["grouped_hits"][0]["group_key"].size());
    assert_eq!(2 as usize, results["grouped_hits"][0]["group_key"][0].size());
    assert_eq!("Chris Evans", results["grouped_hits"][0]["group_key"][0][0].s());
    assert_eq!("Scarlett Johansson", results["grouped_hits"][0]["group_key"][0][1].s());

    assert_eq!("6", results["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_eq!("8", results["grouped_hits"][0]["hits"][1]["document"]["id"].s());

    assert_eq!("1", results["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    assert_eq!("13", results["grouped_hits"][2]["hits"][0]["document"]["id"].s());

    assert_eq!("11", results["grouped_hits"][3]["hits"][0]["document"]["id"].s());
    assert_eq!("16", results["grouped_hits"][4]["hits"][0]["document"]["id"].s());
}

#[test]
fn PinnedHitsGroupingNonPinnedHitsShouldNotAppearOutside() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("group_id", field_types::STRING, true)];

    let coll1 = env.create_collection("coll1", 3, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc = json!({});
    doc["id"] = json!("1");
    doc["title"] = json!("The Harry Potter 1");
    doc["group_id"] = json!("hp");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["title"] = json!("The Harry Potter 2");
    doc["group_id"] = json!("hp");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("3");
    doc["title"] = json!("Lord of the Rings");
    doc["group_id"] = json!("lotr");
    assert!(coll1.add(doc.dump()).ok());

    let mut pinned_hits = "2:1";

    let mut results = search!(
        coll1,
        "*",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        ["group_id"],
        2
    )
    .get();

    // when only one of the 2 records belonging to a group is used for curation, the other record
    // should appear at the back

    assert_eq!(3, results["found"].i());

    assert_eq!(2 as usize, results["grouped_hits"][0]["hits"].size());
    assert_eq!(1 as usize, results["grouped_hits"][1]["hits"].size());

    assert_eq!("2", results["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["grouped_hits"][0]["hits"][1]["document"]["id"].s());
    assert_eq!("3", results["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    // same for keyword search
    results = search!(
        coll1,
        "the",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        ["group_id"],
        2
    )
    .get();

    // when only one of the 2 records belonging to a group is used for curation, the other record
    // should appear at the back

    assert_eq!(3, results["found"].i());

    assert_eq!(2 as usize, results["grouped_hits"][0]["hits"].size());
    assert_eq!(1 as usize, results["grouped_hits"][1]["hits"].size());

    assert_eq!("2", results["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["grouped_hits"][0]["hits"][1]["document"]["id"].s());
    assert_eq!("3", results["grouped_hits"][1]["hits"][0]["document"]["id"].s());
}

#[test]
fn PinnedHitsWithWildCardQuery() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 3, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut num_indexed = 0;

    for i in 0..311 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
        num_indexed += 1;
    }

    let mut pinned_hits = "7:1,4:2";

    let mut results = search!(
        coll1,
        "*",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        30,
        11,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        [0],
        "",
        "",
        EMPTY
    )
    .get();

    assert_eq!(311, results["found"].i());
    assert_eq!(11 as usize, results["hits"].size());

    let mut expected_ids: Vec<i64> = vec![12, 11, 10, 9, 8, 6, 5, 3, 2, 1, 0]; // 4 and 7 should be missing

    for i in 0..11 {
        assert_eq!(expected_ids[i], (results["hits"][i]["document"]["id"].s()).parse::<i64>().unwrap());
    }

    env.drop_collection("coll1");
}

#[test]
fn HiddenHitsWithWildCardQuery() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 3, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    for i in 0..5 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut hidden_hits = "1";

    let mut results = search!(
        coll1,
        "*",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        30,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        hidden_hits,
        EMPTY,
        [0],
        "",
        "",
        EMPTY
    )
    .get();
    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());
    env.drop_collection("coll1");
}

#[test]
fn PinnedHitsIdsHavingColon() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("url", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    for i in 1..=10 {
        let mut doc = json!({});
        doc["id"] = json!(format!("{}{}", "https://example.com/", i));
        doc["url"] = json!(format!("{}{}", "https://example.com/", i));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    let mut query_fields: Vec<String> = strs(&["url"]);
    let mut facets: Vec<String> = vec![];

    let mut pinned_hits_str = ("https://example.com/1:1, https://example.com/3:2").to_string(); // can have space

    let mut res_op = search!(
        coll1,
        "*",
        ["url"],
        "",
        EMPTY,
        EMPTY,
        [0],
        25,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits_str,
        EMPTY
    );

    assert!(res_op.ok(), "{}", res_op.error());

    let mut res = res_op.get();

    assert_eq!(10, res["found"].i());
    assert_eq!("https://example.com/1", res["hits"][0]["document"]["id"].s());
    assert_eq!("https://example.com/3", res["hits"][1]["document"]["id"].s());
    assert_eq!("https://example.com/10", res["hits"][2]["document"]["id"].s());
    assert_eq!("https://example.com/9", res["hits"][3]["document"]["id"].s());
    assert_eq!("https://example.com/2", res["hits"][9]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringExactMatchBasics() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("brand", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["category"] = json!("shoes");
    doc1["brand"] = json!("Nike");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Track Gym");
    doc2["category"] = json!("shoes");
    doc2["brand"] = json!("Adidas");
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Running Shoes");
    doc3["category"] = json!("sports");
    doc3["brand"] = json!("Nike");
    doc3["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut results =
        search!(coll1, "shoes", ["name", "category", "brand"], "", EMPTY, sort_fields, [2, 2, 2], 10).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());

    // with curation, results will be different

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "{category}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": "category: {category}"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    curation_json = json!({"id": "dynamic-brand-cat-filter", "rule": {"query": "{brand} {category}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": "category: {category} && brand: {brand}"});

    op = curation_t::parse(&curation_json, "dynamic-brand-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    curation_json = json!({"id": "dynamic-brand-filter", "rule": {"query": "{brand}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": "brand: {brand}"});

    curation_json["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json["includes"], 0) = json!({});
    cxx_at(&mut curation_json["includes"], 0)["id"] = json!("0");
    cxx_at(&mut curation_json["includes"], 0)["position"] = json!(1);

    op = curation_t::parse(&curation_json, "dynamic-brand-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results = search!(coll1, "shoes", ["name", "category", "brand"], "", EMPTY, sort_fields, [2, 2, 2], 10).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());
    assert_eq!(0 as usize, results["hits"][1]["highlights"].size());

    // should not apply filter for non-exact case
    results = search!(
        coll1,
        "running shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());

    results = search!(
        coll1,
        "adidas shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // dynamic brand filter + explicit ID include
    results = search!(coll1, "adidas", ["name", "category", "brand"], "", EMPTY, sort_fields, [2, 2, 2], 10).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // with bad curation

    let mut curation_json_bad1 = json!({"id": "dynamic-filters-bad1", "rule": {"query": "{brand}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": ""});

    let mut curation_bad1 = curation_t::default();
    op = curation_t::parse(&curation_json_bad1, "dynamic-filters-bad1", &mut curation_bad1);
    assert!(!op.ok());
    assert_eq!("The `filter_by` must be a non-empty string.", op.error());

    let mut curation_json_bad2 = json!({"id": "dynamic-filters-bad2", "rule": {"query": "{brand}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": ["foo", "bar"]});

    let mut curation_bad2 = curation_t::default();
    op = curation_t::parse(&curation_json_bad2, "dynamic-filters-bad2", &mut curation_bad2);
    assert!(!op.ok());
    assert_eq!("The `filter_by` must be a string.", op.error());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringPrefixMatchShouldNotWork() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("brand", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["category"] = json!("shoe");
    doc1["brand"] = json!("Nike");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Track Gym");
    doc2["category"] = json!("shoes");
    doc2["brand"] = json!("Adidas");
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Running Shoe");
    doc3["category"] = json!("shoes");
    doc3["brand"] = json!("Nike");
    doc3["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    // with curation, results will be different

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "{category}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": "category: {category}"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results =
        search!(coll1, "shoe", ["name", "category", "brand"], "", EMPTY, sort_fields, [2, 2, 2], 10).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringMissingField() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["category"] = json!("shoes");
    doc1["points"] = json!(3);

    assert!(coll1.add(doc1.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "{categories}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": "category: {categories}"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(coll1, "shoes", ["name", "category"], "", EMPTY, sort_fields, [2, 2], 10).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringBadFilterBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["category"] = json!("shoes");
    doc1["points"] = json!(3);

    assert!(coll1.add(doc1.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "{category}", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": "category: {category} && foo"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(coll1, "shoes", ["name", "category"], "", EMPTY, sort_fields, [2, 2], 10).get();

    assert_eq!(1 as usize, results["hits"].size());
    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringMultiplePlaceholders() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("brand", field_types::STRING, true),
        field!("color", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Retro Shoes");
    doc1["category"] = json!("shoes");
    doc1["color"] = json!("yellow");
    doc1["brand"] = json!("Nike Air Jordan");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Baseball");
    doc2["category"] = json!("shoes");
    doc2["color"] = json!("white");
    doc2["brand"] = json!("Adidas");
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Running Shoes");
    doc3["category"] = json!("sports");
    doc3["color"] = json!("grey");
    doc3["brand"] = json!("Nike");
    doc3["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "{brand} {color} shoes", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "filter_by": "brand: {brand} && color: {color}"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    // not an exact match of rule (because of "light") so all results will be fetched, not just Air Jordan brand
    let mut results = search!(
        coll1,
        "Nike Air Jordan light yellow shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    // query with tokens at the start that preceding the placeholders in the rule
    results = search!(
        coll1,
        "New Nike Air Jordan yellow shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringTokensBetweenPlaceholders() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("brand", field_types::STRING, true),
        field!("color", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Retro Shoes");
    doc1["category"] = json!("shoes");
    doc1["color"] = json!("yellow");
    doc1["brand"] = json!("Nike Air Jordan");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Baseball");
    doc2["category"] = json!("shoes");
    doc2["color"] = json!("white");
    doc2["brand"] = json!("Adidas");
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Running Shoes");
    doc3["category"] = json!("sports");
    doc3["color"] = json!("grey");
    doc3["brand"] = json!("Nike");
    doc3["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "{brand} shoes {color}", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "filter_by": "brand: {brand} && color: {color}"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(
        coll1,
        "Nike Air Jordan shoes yellow",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringWithNumericalFilter() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("brand", field_types::STRING, true),
        field!("color", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Retro Shoes");
    doc1["category"] = json!("shoes");
    doc1["color"] = json!("yellow");
    doc1["brand"] = json!("Nike");
    doc1["points"] = json!(15);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Baseball Shoes");
    doc2["category"] = json!("shoes");
    doc2["color"] = json!("white");
    doc2["brand"] = json!("Nike");
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Running Shoes");
    doc3["category"] = json!("sports");
    doc3["color"] = json!("grey");
    doc3["brand"] = json!("Nike");
    doc3["points"] = json!(5);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["name"] = json!("Running Shoes");
    doc4["category"] = json!("sports");
    doc4["color"] = json!("grey");
    doc4["brand"] = json!("Adidas");
    doc4["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "popular {brand} shoes", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": false, "filter_by": "brand: {brand} && points:> 10"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());

    let mut results = search!(
        coll1,
        "popular nike shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ov_manager.upsert_curation_item("index", &curation_json);

    results = search!(
        coll1,
        "popular nike shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // when curations are disabled

    let mut enable_curations = false;
    results = search!(
        coll1,
        "popular nike shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false, false, false],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        1,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1, 1],
        10000,
        true,
        false,
        enable_curations
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    // should not match the defined curation

    results = search!(
        coll1,
        "running adidas shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());
    assert_eq!("1", results["hits"][3]["document"]["id"].s());

    results = search!(
        coll1,
        "adidas",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringExactMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("brand", field_types::STRING, true),
        field!("color", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Retro Shoes");
    doc1["category"] = json!("shoes");
    doc1["color"] = json!("yellow");
    doc1["brand"] = json!("Nike");
    doc1["points"] = json!(15);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Baseball Shoes");
    doc2["category"] = json!("shoes");
    doc2["color"] = json!("white");
    doc2["brand"] = json!("Nike");
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Running Shoes");
    doc3["category"] = json!("sports");
    doc3["color"] = json!("grey");
    doc3["brand"] = json!("Nike");
    doc3["points"] = json!(5);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["name"] = json!("Running Shoes");
    doc4["category"] = json!("sports");
    doc4["color"] = json!("grey");
    doc4["brand"] = json!("Adidas");
    doc4["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = json!({"id": "dynamic-cat-filter", "rule": {"query": "popular {brand} shoes", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": false, "filter_by": "brand: {brand} && points:> 10"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-cat-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(
        coll1,
        "really popular nike shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [true],
        10
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());

    results = search!(
        coll1,
        "popular nike running shoes",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [true],
        10
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());

    results = search!(
        coll1,
        "popular nike shoes running",
        ["name", "category", "brand"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10,
        1,
        FREQUENCY,
        [true],
        10
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("3", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringWithSynonyms() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("brand", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    let synonymIndexManager = env.synonym_manager();
    synonymIndexManager.init_store(store);
    synonymIndexManager.add_empty_synonym_index("index");
    coll1.set_synonym_sets(["index"]);
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["category"] = json!("shoes");
    doc1["brand"] = json!("Nike");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Exciting Track Gym");
    doc2["category"] = json!("shoes");
    doc2["brand"] = json!("Adidas");
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Amazing Sneakers");
    doc3["category"] = json!("sneakers");
    doc3["brand"] = json!("Adidas");
    doc3["points"] = json!(4);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    env.synonym_manager()
        .upsert_synonym_item("index", parse(r#"{"id": "sneakers-shoes", "root": "sneakers", "synonyms": ["shoes"]}"#));
    env.synonym_manager()
        .upsert_synonym_item("index", parse(r#"{"id": "boots-shoes", "root": "boots", "synonyms": ["shoes"]}"#));
    env.synonym_manager().upsert_synonym_item(
        "index",
        parse(r#"{"id": "exciting-amazing", "root": "exciting", "synonyms": ["amazing"]}"#),
    );

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    // spaces around field name should still work e.g. "{ field }"
    let mut curation_json1 = json!({"id": "dynamic-filters", "rule": {"query": "{ category }", "match": curation_t::MATCH_EXACT}, "filter_by": "category: {category}"});

    let mut curation1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json1, "dynamic-filters", &mut curation1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json1);

    let mut curations = ov_manager.list_curation_items("index", 0, 0).get();
    assert_eq!(1 as usize, curations.size());
    let mut curation_json = curations[0].clone();
    assert_eq!("category: {category}", curation_json["filter_by"].s());
    assert_eq!(true, curation_json["remove_matched_tokens"].b()); // must be true by default

    let mut curation_json2 = json!({"id": "static-filters", "rule": {"query": "exciting", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "filter_by": "points: [5, 4]"});

    let mut curation2 = curation_t::default();
    op = curation_t::parse(&curation_json2, "static-filters", &mut curation2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json2);

    let mut results =
        search!(coll1, "sneakers", ["name", "category", "brand"], "", EMPTY, sort_fields, [2, 2, 2], 10).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // keyword does not exist but has a synonym with results

    results = search!(coll1, "boots", ["name", "category", "brand"], "", EMPTY, sort_fields, [2, 2, 2], 10).get();

    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // keyword has no curation, but synonym's curation is used
    results = search!(coll1, "exciting", ["name", "category", "brand"], "", EMPTY, sort_fields, [2, 2, 2], 10).get();

    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn StaticFiltering() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("price", field_types::FLOAT, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    let synonymIndexManager = env.synonym_manager();
    synonymIndexManager.init_store(store);
    synonymIndexManager.add_empty_synonym_index("index");
    coll1.set_synonym_sets(["index"]);
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["price"] = json!(399.99);
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Track Shoes");
    doc2["price"] = json!(49.99);
    doc2["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json_contains = json!({"id": "static-filters", "rule": {"query": "expensive", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "filter_by": "price:> 100"});

    let mut curation_contains = curation_t::default();
    let mut op = curation_t::parse(&curation_json_contains, "static-filters", &mut curation_contains);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_json_contains);

    let mut curation_json_exact = json!({"id": "static-exact-filters", "rule": {"query": "cheap", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true, "filter_by": "price:< 100"});

    let mut curation_exact = curation_t::default();
    op = curation_t::parse(&curation_json_exact, "static-exact-filters", &mut curation_exact);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_json_exact);

    let mut results =
        search!(coll1, "expensive shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "expensive", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // partial word should not match
    results =
        search!(coll1, "inexpensive shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    // with exact match

    results = search!(coll1, "cheap", ["name"], "", EMPTY, sort_fields, [2], 10).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // should not work in match contains context

    results = search!(coll1, "cheap boots", ["name"], "", EMPTY, sort_fields, [2], 10).get();

    assert_eq!(0 as usize, results["hits"].size());

    // with synonym for expensive: should NOT match as synonyms are resolved after curation substitution
    op = env.synonym_manager().upsert_synonym_item(
        "index",
        parse(r#"{"id": "costly-expensive", "root": "costly", "synonyms": ["expensive"]}"#),
    );
    assert!(op.ok(), "{}", op.error());

    results = search!(coll1, "costly", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn StaticFilteringMultipleRuleMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["tags"] = json!(json!(["twitter"]));
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Track Shoes");
    doc2["tags"] = json!(json!(["starred"]));
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Track Shoes");
    doc3["tags"] = json!(json!(["twitter", "starred"]));
    doc3["points"] = json!(10);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_filter1_json = json!({"id": "static-filter-1", "rule": {"query": "twitter", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "stop_processing": false, "filter_by": "tags: twitter"});

    let mut curation_filter1 = curation_t::default();
    let mut op = curation_t::parse(&curation_filter1_json, "static-filter-1", &mut curation_filter1);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_filter1_json);

    let mut curation_filter2_json = json!({"id": "static-filter-2", "rule": {"query": "starred", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "stop_processing": false, "filter_by": "tags: starred"});

    let mut curation_filter2 = curation_t::default();
    op = curation_t::parse(&curation_filter2_json, "static-filter-2", &mut curation_filter2);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_filter2_json);

    let mut results =
        search!(coll1, "starred twitter", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // when stop_processing is enabled (default is true)
    curation_filter1_json.erase("stop_processing");
    curation_filter2_json.erase("stop_processing");

    let mut curation_filter1_reset = curation_t::default();
    op = curation_t::parse(&curation_filter1_json, "static-filter-1", &mut curation_filter1_reset);
    assert!(op.ok(), "{}", op.error());
    let mut curation_filter2_reset = curation_t::default();
    op = curation_t::parse(&curation_filter2_json, "static-filter-2", &mut curation_filter2_reset);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_filter1_json);
    ov_manager.upsert_curation_item("index", &curation_filter2_json);

    results =
        search!(coll1, "starred twitter", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringMultipleRuleMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("brand", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["brand"] = json!("Nike");
    doc1["tags"] = json!(json!(["twitter"]));
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Track Shoes");
    doc2["brand"] = json!("Adidas");
    doc2["tags"] = json!(json!(["starred"]));
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Track Shoes");
    doc3["brand"] = json!("Nike");
    doc3["tags"] = json!(json!(["twitter", "starred"]));
    doc3["points"] = json!(10);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_filter1_json = json!({"id": "dynamic-filter-1", "rule": {"query": "{brand}", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "stop_processing": false, "filter_by": "tags: twitter", "metadata": {"foo": "bar"}});

    let mut curation_filter1 = curation_t::default();
    let mut op = curation_t::parse(&curation_filter1_json, "dynamic-filter-1", &mut curation_filter1);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_filter1_json);

    assert_eq!("bar", curation_filter1.to_json()["metadata"]["foo"].s());

    let mut curation_filter2_json = json!({"id": "dynamic-filter-2", "rule": {"query": "{tags}", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "stop_processing": false, "filter_by": "tags: starred"});

    let mut curation_filter2 = curation_t::default();
    op = curation_t::parse(&curation_filter2_json, "dynamic-filter-2", &mut curation_filter2);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_filter2_json);

    let mut results =
        search!(coll1, "starred nike", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("bar", results["metadata"]["foo"].s());

    // when stop_processing is enabled (default is true)
    curation_filter1_json.erase("stop_processing");
    curation_filter2_json.erase("stop_processing");

    let mut curation_filter1_reset = curation_t::default();
    op = curation_t::parse(&curation_filter1_json, "dynamic-filter-1", &mut curation_filter1_reset);
    assert!(op.ok(), "{}", op.error());
    let mut curation_filter2_reset = curation_t::default();
    op = curation_t::parse(&curation_filter2_json, "dynamic-filter-2", &mut curation_filter2_reset);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_filter1_json);
    ov_manager.upsert_curation_item("index", &curation_filter2_json);

    results = search!(coll1, "starred nike", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn SynonymsAppliedToOverridenQuery() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("price", field_types::FLOAT, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    let synonymIndexManager = env.synonym_manager();
    synonymIndexManager.init_store(store);
    synonymIndexManager.add_empty_synonym_index("index");
    coll1.set_synonym_sets(["index"]);
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["price"] = json!(399.99);
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("White Sneakers");
    doc2["price"] = json!(149.99);
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Red Sneakers");
    doc3["price"] = json!(49.99);
    doc3["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json_contains = json!({"id": "static-filters", "rule": {"query": "expensive", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "filter_by": "price:> 100"});

    let mut curation_contains = curation_t::default();
    let mut op = curation_t::parse(&curation_json_contains, "static-filters", &mut curation_contains);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_json_contains);

    env.synonym_manager()
        .upsert_synonym_item("index", parse(r#"{"id": "", "root": "shoes", "synonyms": ["sneakers"]}"#));

    let mut results =
        search!(coll1, "expensive shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn StaticFilterWithAndWithoutQueryStringMutation() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("price", field_types::FLOAT, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Apple iPad");
    doc1["price"] = json!(399.99);
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Samsung Charger");
    doc2["price"] = json!(49.99);
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Samsung Phone");
    doc3["price"] = json!(249.99);
    doc3["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json_contains = json!({"id": "static-filters", "rule": {"query": "apple", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": false, "filter_by": "price:> 200"});

    let mut curation_contains = curation_t::default();
    let mut op = curation_t::parse(&curation_json_contains, "static-filters", &mut curation_contains);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_json_contains);

    // first without query string mutation

    let mut results = search!(coll1, "apple", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // now, with query string mutation

    curation_json_contains = json!({"id": "static-filters", "rule": {"query": "apple", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "filter_by": "price:> 200"});

    op = curation_t::parse(&curation_json_contains, "static-filters", &mut curation_contains);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json_contains);

    results = search!(coll1, "apple", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringWithJustRemoveTokens() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("brand", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["category"] = json!("shoes");
    doc1["brand"] = json!("Nike");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Track Gym");
    doc2["category"] = json!("shoes");
    doc2["brand"] = json!("Adidas");
    doc2["points"] = json!(5);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Running Shoes");
    doc3["category"] = json!("sports");
    doc3["brand"] = json!("Nike");
    doc3["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut results = search!(coll1, "all", ["name", "category", "brand"], "", EMPTY, sort_fields, [0, 0, 0], 10).get();

    assert_eq!(0 as usize, results["hits"].size());

    // with curation, we return all records

    let mut curation_json = json!({"id": "match-all", "rule": {"query": "all", "match": curation_t::MATCH_EXACT}, "remove_matched_tokens": true});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "match-all", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results = search!(coll1, "all", ["name", "category", "brand"], "", EMPTY, sort_fields, [0, 0, 0], 10).get();

    assert_eq!(3 as usize, results["hits"].size());

    results =
        search!(coll1, "really amazing shoes", ["name", "category", "brand"], "", EMPTY, sort_fields, [0, 0, 0], 0)
            .get();
    assert_eq!(0 as usize, results["hits"].size());

    // with contains
    curation_json = json!({"id": "remove-some-tokens", "rule": {"query": "really", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true});

    let mut curation2 = curation_t::default();
    op = curation_t::parse(&curation_json, "remove-some-tokens", &mut curation2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results =
        search!(coll1, "really amazing shoes", ["name", "category", "brand"], "", EMPTY, sort_fields, [0, 0, 0], 1)
            .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn StaticSorting() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("price", field_types::FLOAT, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["price"] = json!(399.99);
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Track Shoes");
    doc2["price"] = json!(49.99);
    doc2["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json_contains = json!({"id": "static-sort", "rule": {"query": "shoes", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "sort_by": "price:desc"});

    let mut curation_contains = curation_t::default();
    let mut op = curation_t::parse(&curation_json_contains, "static-sort", &mut curation_contains);
    assert!(op.ok(), "{}", op.error());

    // without curation kicking in
    let mut results = search!(coll1, "shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // now add curation
    ov_manager.upsert_curation_item("index", &curation_json_contains);

    results = search!(coll1, "shoes", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    // with curation we will sort on price
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    //unrelated queries should not get matched
    results = search!(coll1, "*", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicSorting() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("store", field_types::STRING_ARRAY, false),
        field!("size", field_types::STRING_ARRAY, false),
        field!("unitssold", field_types::OBJECT, false),
        field!("unitssold.store01", field_types::INT32, true),
        field!("unitssold.store02", field_types::INT32, true),
        field!("unitssold.small", field_types::INT32, true),
        field!("unitssold.medium", field_types::INT32, true),
        field!("stockonhand", field_types::OBJECT, false),
        field!("stockonhand.store01", field_types::INT32, true),
        field!("stockonhand.store02", field_types::INT32, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Nike Shoes");
    doc1["store"] = json!(json!(["store01", "store02"]));
    doc1["size"] = json!(json!(["small", "medium"]));
    doc1["unitssold.store01"] = json!(399);
    doc1["unitssold.store02"] = json!(498);
    doc1["unitssold.small"] = json!(304);
    doc1["unitssold.medium"] = json!(593);
    doc1["stockonhand.store01"] = json!(129);
    doc1["stockonhand.store02"] = json!(227);
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Asics Shoes");
    doc2["store"] = json!(json!(["store01", "store02"]));
    doc2["size"] = json!(json!(["small", "medium"]));
    doc2["unitssold.store01"] = json!(899);
    doc2["unitssold.store02"] = json!(408);
    doc2["unitssold.small"] = json!(507);
    doc2["unitssold.medium"] = json!(800);
    doc2["stockonhand.store01"] = json!(101);
    doc2["stockonhand.store02"] = json!(64);
    doc2["points"] = json!(100);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Adidas Shoes Black");
    doc3["store"] = json!(json!(["store01", "store02"]));
    doc3["size"] = json!(json!(["small", "medium"]));
    doc3["unitssold.store01"] = json!(599);
    doc3["unitssold.store02"] = json!(501);
    doc3["unitssold.small"] = json!(607);
    doc3["unitssold.medium"] = json!(493);
    doc3["stockonhand.store01"] = json!(301);
    doc3["stockonhand.store02"] = json!(424);
    doc3["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    //query based dynamic sorting
    let mut curation_json_contains = json!({"id": "dynamic-sort", "rule": {"query": "{store}", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "sort_by": "unitssold.{store}:desc, stockonhand.{store}:desc"});

    let mut curation_contains = curation_t::default();
    let mut op = curation_t::parse(&curation_json_contains, "dynamic-sort", &mut curation_contains);
    assert!(op.ok(), "{}", op.error());

    // now add curation
    ov_manager.upsert_curation_item("index", &curation_json_contains);

    let mut results =
        search!(coll1, "store01", ["store"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    results = search!(coll1, "store02", ["store"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    // filter based dynamic sorting
    curation_json_contains = json!({"id": "dynamic-sort2", "rule": {"filter_by": "store:={store}"}, "remove_matched_tokens": true, "sort_by": "unitssold.{store}:desc, stockonhand.{store}:desc"});

    let mut curation_contains2 = curation_t::default();
    op = curation_t::parse(&curation_json_contains, "dynamic-sort", &mut curation_contains2);
    assert!(op.ok(), "{}", op.error());

    // now add curation
    ov_manager.upsert_curation_item("index", &curation_json_contains);

    results = search!(coll1, "*", EMPTY, "store:=store01", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    results = search!(coll1, "*", EMPTY, "store:=store02", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    //multiple place holder with dynamic filter
    curation_json_contains = json!({"id": "dynamic-sort3", "rule": {"filter_by": "store:={store} && size:={size}", "tags": ["size"]}, "remove_matched_tokens": true, "sort_by": "unitssold.{store}:desc, unitssold.{size}:desc"});

    let mut curation_contains3 = curation_t::default();
    op = curation_t::parse(&curation_json_contains, "dynamic-sort3", &mut curation_contains3);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json_contains);

    results = search!(
        coll1,
        "*",
        EMPTY,
        "store:=store02 && size:=small",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "size"
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "store:=store01 && size:=small",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "size"
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    //no curations matched, hence no sorting
    results = search!(coll1, "store", ["store"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilteringWithPartialTokenMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    // when query tokens do not match placeholder field value exactly, don't do filtering

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING, true)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Shoes");
    doc1["category"] = json!("Running Shoes");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Magic Lamp");
    doc2["category"] = json!("Shoo");

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Shox and Us");
    doc3["category"] = json!("Socks");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut results = search!(coll1, "shoes", ["name"], "", EMPTY, sort_fields, [0], 10).get();

    assert_eq!(1 as usize, results["hits"].size());

    // with curation, we return all records

    let mut curation_json = json!({"id": "dynamic-filter", "rule": {"query": "{ category }", "match": curation_t::MATCH_EXACT}, "filter_by": "category:= {category}", "remove_matched_tokens": true});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "dynamic-filter", &mut curation);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results = search!(coll1, "shoes", ["name"], "", EMPTY, sort_fields, [0], 10).get();

    assert_eq!(1 as usize, results["hits"].size());

    results = search!(coll1, "shox", ["name"], "", EMPTY, sort_fields, [0], 10).get();

    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn OverrideWithSymbolsToIndex() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING, true)];

    let coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((["-"]).clone()),
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Non-Stick");
    doc1["category"] = json!("Cookware");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("NonStick");
    doc2["category"] = json!("Kitchen");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut results = search!(
        coll1,
        "non-stick",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    // with curation, we return all records

    let mut curation_json = json!({"id": "ov-1", "rule": {"query": "non-stick", "match": curation_t::MATCH_EXACT}, "filter_by": "category:= Cookware"});

    let mut curation = curation_t::default();
    let mut op = curation_t::parse_with(&curation_json, "ov-1", &mut curation, "", ['-'], EMPTY);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results = search!(
        coll1,
        "non-stick",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "nonstick",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn OverrideWithTags() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    /*

     If curation1 is tagged tagA, tagB, curation2 is tagged tagA, curation3 is tagged with nothing:

     Then if a search is tagged with tagA, we only consider curations that contain tagA (curation1 and curation2)
     with the usual logic - in alphabetic order of curation name and then process both if stop rule processing is false.

     If a search is tagged with tagA and tagB, we evaluate any rules that contain tagA and tagB first,
     then tag A or tag B, but not curations that contain no tags. Within each group, we evaluate in alphabetic order
     and process multiple if stop rule processing is false

     If a search has no tags, then we only consider rules that have no tags.
    */

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING, true)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("queryA");
    doc1["category"] = json!("kids");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("queryA");
    doc2["category"] = json!("kitchen");

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Clay Toy");
    doc3["category"] = json!("home");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut results = search!(
        coll1,
        "Clay",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    // create curations containing 2 tags, single tag and no tags:
    let mut curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "query": "queryA",
            "match": "exact",
            "tags": ["alpha", "beta"]
        },
        "filter_by": "category: kids"
    }"#,
    );

    let mut curation1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json1, "ov-1", &mut curation1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json1);

    // single tag
    let mut curation_json2 = parse(
        r#"{
       "id": "ov-2",
       "rule": {
            "query": "queryA",
            "match": "exact",
            "tags": ["alpha"]
        },
        "filter_by": "category: kitchen"
    }"#,
    );

    let mut curation2 = curation_t::default();
    curation_t::parse(&curation_json2, "ov-2", &mut curation2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json2);

    // no tag
    let mut curation_json3 = parse(
        r#"{
       "id": "ov-3",
       "rule": {
            "query": "queryA",
            "match": "exact"
        },
        "filter_by": "category: home"
    }"#,
    );

    let mut curation3 = curation_t::default();
    op = curation_t::parse(&curation_json3, "ov-3", &mut curation3);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json3);

    // when tag doesn't match any curation, no results will be found
    results = search!(
        coll1,
        "queryA",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "foo"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    // when multiple curations match a given tag, return first matching record
    results = search!(
        coll1,
        "queryA",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "alpha"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // single tag matching rule with multiple tags
    results = search!(
        coll1,
        "queryA",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "beta"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // when multiple tags are passed, only consider rule with both tags
    results = search!(
        coll1,
        "queryA",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "alpha,beta"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // query with no tags should only trigger curation with no tags
    results = search!(
        coll1,
        "queryA",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        ""
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn OverrideWithTagsPartialMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING, true)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("queryA");
    doc1["category"] = json!("kids");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("queryA");
    doc2["category"] = json!("kitchen");

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Clay Toy");
    doc3["category"] = json!("home");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "query": "queryA",
            "match": "exact",
            "tags": ["alpha", "beta"]
        },
        "filter_by": "category: kids"
    }"#,
    );

    let mut curation1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json1, "ov-1", &mut curation1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json1);

    //
    let mut curation_json2 = parse(
        r#"{
       "id": "ov-2",
       "rule": {
            "query": "queryB",
            "match": "exact",
            "tags": ["alpha"]
        },
        "filter_by": "category: kitchen"
    }"#,
    );

    let mut curation2 = curation_t::default();
    curation_t::parse(&curation_json2, "ov-2", &mut curation2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json2);

    // when only one of the two tags are found, apply that rule
    let mut results = search!(
        coll1,
        "queryB",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "alpha,zeta"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    env.drop_collection("coll1");
}

#[test]
fn OverrideWithTagsWithoutStopProcessing() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING_ARRAY, true)];

    let mut ov_manager = env.curation_manager();
    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("queryA");
    doc1["category"] = json!(json!(["kids"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("queryA");
    doc2["category"] = json!(json!(["kids", "kitchen"]));

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Clay Toy");
    doc3["category"] = json!(json!(["home"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "query": "queryA",
            "match": "exact",
            "tags": ["alpha", "beta"]
        },
        "stop_processing": false,
        "remove_matched_tokens": false,
        "filter_by": "category: kids"
    }"#,
    );

    let mut curation1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json1, "ov-1", &mut curation1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json1);

    //
    let mut curation_json2 = parse(
        r#"{
       "id": "ov-2",
       "rule": {
            "query": "queryA",
            "match": "exact",
            "tags": ["alpha"]
        },
        "stop_processing": false,
        "remove_matched_tokens": false,
        "filter_by": "category: kitchen",
        "metadata": {"foo": "bar"}
    }"#,
    );

    let mut curation2 = curation_t::default();
    curation_t::parse(&curation_json2, "ov-2", &mut curation2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json2);

    //
    let mut curation_json3 = parse(
        r#"{
       "id": "ov-3",
       "rule": {
            "query": "queryA",
            "match": "exact"
        },
        "stop_processing": false,
        "remove_matched_tokens": false,
        "filter_by": "category: home"
    }"#,
    );

    let mut curation3 = curation_t::default();
    op = curation_t::parse(&curation_json3, "ov-3", &mut curation3);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json3);

    let mut results = search!(
        coll1,
        "queryA",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "alpha"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("bar", results["metadata"]["foo"].s());

    env.drop_collection("coll1");
}

#[test]
fn WildcardTagRuleThatMatchesAllQueries() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING, true)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("queryA");
    doc1["category"] = json!("kids");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("queryA");
    doc2["category"] = json!("kitchen");

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Clay Toy");
    doc3["category"] = json!("home");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {

        },
        "filter_by": "category: kids"
    }"#,
    );

    let mut curation1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json1, "ov-1", &mut curation1);
    assert!(!op.ok());
    assert_eq!("The `rule` definition must contain either a `tags` or a `query` and `match`.", op.error());

    curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "tags": ["*"]
        },
        "filter_by": "category: kids"
    }"#,
    );

    op = curation_t::parse(&curation_json1, "ov-1", &mut curation1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json1);

    // should match all search queries, even without passing any tags
    let mut curation_tags = ("").to_string();
    let mut results = search!(
        coll1,
        "queryB",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        curation_tags
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "queryA",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        curation_tags
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // includes instead of filter_by
    ov_manager.delete_curation_item("index", "ov-1");
    let mut curation_json2 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "tags": ["*"]
        },
        "includes": [
            {"id": "1", "position": 1}
        ]
    }"#,
    );

    let mut curation2 = curation_t::default();
    op = curation_t::parse(&curation_json2, "ov-2", &mut curation2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json2);

    results = search!(
        coll1,
        "foobar",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        curation_tags
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn TagsOnlyRule() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING_ARRAY, true)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("queryA");
    doc1["category"] = json!(json!(["kids"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("queryA");
    doc2["category"] = json!(json!(["kitchen"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];
    let mut curation1 = curation_t::default();
    let mut curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "tags": ["listing"]
        },
        "filter_by": "category: kids"
    }"#,
    );

    let mut op = curation_t::parse(&curation_json1, "ov-1", &mut curation1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json1);

    let mut results = search!(
        coll1,
        "queryA",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "listing"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // with include rule
    let mut curation2 = curation_t::default();
    let mut curation_json2 = parse(
        r#"{
       "id": "ov-2",
       "rule": {
            "tags": ["listing2"]
        },
        "includes": [
            {"id": "1", "position": 1}
        ]
    }"#,
    );

    op = curation_t::parse(&curation_json2, "ov-2", &mut curation2);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json2);

    results = search!(
        coll1,
        "foobar",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        "listing2"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // no curation tag passed: rule should not match
    let mut curation_tag = ("").to_string();
    results = search!(
        coll1,
        "foobar",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        curation_tag
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn MetadataValidation() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING_ARRAY, true)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("queryA");
    doc1["category"] = json!(json!(["kids"]));

    assert!(coll1.add(doc1.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "query": "queryA",
            "match": "exact"
        },
        "filter_by": "category: kids",
        "metadata": "foo"
    }"#,
    );

    let mut curation1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json1, "ov-1", &mut curation1);
    assert!(!op.ok());
    assert_eq!("The `metadata` must be a JSON object.", op.error());

    // don't allow empty rule without any action
    curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "query": "queryA",
            "match": "exact"
        }
    }"#,
    );

    let mut curation2 = curation_t::default();
    op = curation_t::parse(&curation_json1, "ov-2", &mut curation2);
    assert!(!op.ok());
    assert_eq!(
        "Must contain one of: `includes`, `excludes`, `metadata`, `filter_by`, `sort_by`, `remove_matched_tokens`, `replace_query`.",
        op.error()
    );

    // should allow only metadata to be present as action

    curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "query": "queryA",
            "match": "exact"
        },
        "metadata": {"foo": "bar"}
    }"#,
    );

    let mut curation3 = curation_t::default();
    op = curation_t::parse(&curation_json1, "ov-3", &mut curation3);
    assert!(op.ok(), "{}", op.error());

    ov_manager.upsert_curation_item("index", &curation_json1);

    env.drop_collection("coll1");
}

#[test]
fn MatchRequiresQuery() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut curation_json = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "match": "exact",
            "tags": ["tag_id"]
        },
        "includes": [{"id": "0", "position": 0}]
    }"#,
    );

    let mut curation = curation_t::default();
    let mut op = curation_t::parse(&curation_json, "ov-1", &mut curation);
    assert!(!op.ok());
    assert_eq!("The `match` field requires a `query` field to be present.", op.error());

    // both query and match - should succeed
    curation_json = parse(
        r#"{
       "id": "ov-3",
       "rule": {
            "query": "test",
            "match": "exact"
        },
        "includes": [{"id": "0", "position": 0}]
    }"#,
    );

    let mut curation3 = curation_t::default();
    op = curation_t::parse(&curation_json, "ov-3", &mut curation3);
    assert!(op.ok(), "{}", op.error());
}

#[test]
fn WildcardSearchOverride() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("category", field_types::STRING, true)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("queryA");
    doc1["category"] = json!("kids");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("queryA");
    doc2["category"] = json!("kitchen");

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Clay Toy");
    doc3["category"] = json!("home");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    let mut curation_json1 = parse(
        r#"{
       "id": "ov-1",
       "rule": {
            "query": "*",
            "match": "exact"
        },
        "filter_by": "category: kids"
    }"#,
    );

    let mut curation1 = curation_t::default();
    let mut op = curation_t::parse(&curation_json1, "ov-1", &mut curation1);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json1);

    let mut curation_tags = ("").to_string();
    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        curation_tags
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // includes instead of filter_by
    ov_manager.delete_curation_item("index", "ov-1");

    let mut curation_json2 = parse(
        r#"{
       "id": "ov-2",
       "rule": {
            "query": "*",
            "match": "exact"
        },
        "includes": [
            {"id": "1", "position": 1}
        ]
    }"#,
    );

    ov_manager.upsert_curation_item("index", &curation_json2);

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        curation_tags
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn OverridesPagination() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let ov_manager = env.curation_manager();

    let coll2 = env.create_collection("coll2", 1, &fields, "points").get();

    for i in 0..5 {
        let mut curation_json = json!({"id": "curation", "rule": {"query": "not-found", "match": curation_t::MATCH_EXACT}, "metadata": {"foo": "bar"}});

        curation_json["id"] = json!(format!("{}{}", curation_json["id"].s(), i + 1));
        ov_manager.upsert_curation_item("index", &curation_json);
    }

    let mut limit = 0;
    let mut offset = 0;
    let mut i = 0;

    //limit collections by 2
    limit = 2;
    let mut curation_op = ov_manager.list_curation_items("index", limit, offset);
    let mut curation_map = curation_op.get();
    assert_eq!(2 as usize, curation_map.size());
    i = offset.clone();
    for kv in curation_map.iter() {
        assert_eq!(format!("{}{}", "curation", (i + 1).to_string()), kv["id"].s());
        i += 1;
    }

    //get 2 collection from offset 3
    offset = 3;
    curation_op = ov_manager.list_curation_items("index", limit, offset);
    curation_map = curation_op.get();
    assert_eq!(2 as usize, curation_map.size());
    i = offset.clone();
    for kv in curation_map.iter() {
        assert_eq!(format!("{}{}", "curation", (i + 1).to_string()), kv["id"].s());
        i += 1;
    }

    //get all collection except first
    offset = 1;
    limit = 0;
    curation_op = ov_manager.list_curation_items("index", limit, offset);
    curation_map = curation_op.get();
    assert_eq!(4 as usize, curation_map.size());
    i = offset.clone();
    for kv in curation_map.iter() {
        assert_eq!(format!("{}{}", "curation", (i + 1).to_string()), kv["id"].s());
        i += 1;
    }

    //get last collection
    offset = 4;
    limit = 1;
    curation_op = ov_manager.list_curation_items("index", limit, offset);
    curation_map = curation_op.get();
    assert_eq!(1 as usize, curation_map.size());
    assert_eq!("curation5", curation_map[0]["id"].s());

    //if limit is greater than number of collection then return all from offset
    offset = 0;
    limit = 8;
    curation_op = ov_manager.list_curation_items("index", limit, offset);
    curation_map = curation_op.get();
    assert_eq!(5 as usize, curation_map.size());
    i = offset.clone();
    for kv in curation_map.iter() {
        assert_eq!(format!("{}{}", "curation", (i + 1).to_string()), kv["id"].s());
        i += 1;
    }

    offset = 3;
    limit = 4;
    curation_op = ov_manager.list_curation_items("index", limit, offset);
    curation_map = curation_op.get();
    assert_eq!(2 as usize, curation_map.size());
    i = offset.clone();
    for kv in curation_map.iter() {
        assert_eq!(format!("{}{}", "curation", (i + 1).to_string()), kv["id"].s());
        i += 1;
    }

    //invalid offset
    offset = 6;
    limit = 0;
    curation_op = ov_manager.list_curation_items("index", limit, offset);
    assert!(!curation_op.ok());
    assert_eq!("Invalid offset param.", curation_op.error());
}

#[test]
fn RetrieveOverideByID() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll2 = env.create_collection("coll2", 1, &fields, "points").get();

    let mut curation_json = json!({"id": "curation", "rule": {"query": "not-found", "match": curation_t::MATCH_EXACT}, "metadata": {"foo": "bar"}});

    curation_json["id"] = json!(format!("{}{}", curation_json["id"].s(), "1"));
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut op = ov_manager.get_curation_item("index", "curation1");
    assert!(op.ok(), "{}", op.error());
}

#[test]
fn FilterPinnedHits() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll3 = env.create_collection("coll3", 1, &fields, "points").get();

    let mut doc = json!({});

    doc["title"] = json!("Snapdragon 7 gen 2023");
    doc["points"] = json!(100);
    assert!(coll3.add(doc.dump()).ok());

    doc["title"] = json!("Snapdragon 732G 2023");
    doc["points"] = json!(91);
    assert!(coll3.add(doc.dump()).ok());

    doc["title"] = json!("Snapdragon 4 gen 2023");
    doc["points"] = json!(65);
    assert!(coll3.add(doc.dump()).ok());

    doc["title"] = json!("Mediatek Dimensity 720G 2022");
    doc["points"] = json!(87);
    assert!(coll3.add(doc.dump()).ok());

    doc["title"] = json!("Mediatek Dimensity 470G 2023");
    doc["points"] = json!(63);
    assert!(coll3.add(doc.dump()).ok());

    let mut pinned_hits = "3:1, 4:2";

    let mut filter_curated_hits = false;
    let mut results = search!(
        coll3,
        "2023",
        ["title"],
        "title: snapdragon",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        filter_curated_hits
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());
    assert_eq!("1", results["hits"][3]["document"]["id"].s());
    assert_eq!("2", results["hits"][4]["document"]["id"].s());

    // when filter does not match, we should return only curated results
    results = search!(
        coll3,
        "2023",
        ["title"],
        "title: foobarbaz",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        filter_curated_hits
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());

    // Filter does not match but with filter_curated_hits = true
    filter_curated_hits = true.clone();

    results = search!(
        coll3,
        "2023",
        ["title"],
        "title: foobarbaz",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        filter_curated_hits
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // Filter should apply on curated results
    results = search!(
        coll3,
        "2023",
        ["title"],
        "points: >70",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        filter_curated_hits
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    results = search!(
        coll3,
        "2023",
        ["title"],
        "title: snapdragon",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        filter_curated_hits
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());

    //partial filter out ids, remaining will take higher precedence than their assignment
    results = search!(
        coll3,
        "snapdragon",
        ["title"],
        "title: 2023",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        filter_curated_hits
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("4", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());
}

#[test]
fn PinnedHitsSurviveSmallFilterResults() {
    let env = Env::new();
    let fields = vec![
        field!("title", field_types::STRING, false),
        field!("bucket", field_types::STRING, true),
        field!("group_key", field_types::STRING, true),
    ];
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
        search!(
            coll,
            "*",
            ["title"],
            filter_by,
            EMPTY,
            EMPTY,
            [0],
            20,
            1,
            FREQUENCY,
            [false],
            Index::DROP_TOKENS_THRESHOLD,
            EMPTY,
            EMPTY,
            10,
            "",
            30,
            5,
            "",
            10,
            pinned_hits,
            "",
            group_by_fields,
            1
        )
        .get()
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

#[test]
fn AvoidTypoMatchingWhenOverlapWithCuratedData() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll3 = env.create_collection("coll3", 1, &fields, "points").get();

    let mut doc = json!({});

    doc["title"] = json!("Snapdragon 7 gen 2023");
    doc["points"] = json!(100);
    assert!(coll3.add(doc.dump()).ok());

    doc["title"] = json!("Snapdragon 732G 2023");
    doc["points"] = json!(91);
    assert!(coll3.add(doc.dump()).ok());

    doc["title"] = json!("Mediatak 4 gen 2023");
    doc["points"] = json!(65);
    assert!(coll3.add(doc.dump()).ok());

    doc["title"] = json!("Mediatek Dimensity 720G 2022");
    doc["points"] = json!(87);
    assert!(coll3.add(doc.dump()).ok());

    doc["title"] = json!("Mediatek Dimensity 470G 2023");
    doc["points"] = json!(63);
    assert!(coll3.add(doc.dump()).ok());

    let mut pinned_hits = "3:1, 4:2";

    let mut results = search!(
        coll3,
        "Mediatek",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        1,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        false
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());

    // only typo match found: we should return both curated and typo hits
    results = search!(
        coll3,
        "snapdragan",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        false
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
}

#[test]
fn PinnedHitsAndFilteredFaceting() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "someprop", "index": true, "type": "string" },
          {"name": "somefacet", "index": true, "type": "string", "facet": true },
          {"name": "someotherfacet", "index": true, "type": "string", "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(r#"{"id": "4711", "someprop": "doc 4711", "somefacet": "sfa", "someotherfacet": "sofa"}"#);
    let mut doc2 = parse(r#"{"id": "4712", "someprop": "doc 4712", "somefacet": "sfb", "someotherfacet": "sofb"}"#);
    let mut doc3 = parse(r#"{"id": "4713", "someprop": "doc 4713", "somefacet": "sfc", "someotherfacet": "sofc"}"#);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut pinned_hits = "4712:1";
    let mut filter_curated_hits = true;

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "somefacet:=sfa",
        ["somefacet"],
        EMPTY,
        [2],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        1,
        pinned_hits,
        EMPTY,
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT_MAX,
        true,
        false,
        true,
        "",
        false,
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        INT16_MAX,
        INT16_MAX,
        2,
        filter_curated_hits
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("4711", results["hits"][0]["document"]["id"].s());

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("sfa", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());
}

#[test]
fn OverridesWithSemanticSearch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema_json = parse(
        r#"{
            "name": "products",
            "fields":[
            {
                "name": "product_name",
                        "type": "string"
            },
            {
                "name": "embedding",
                        "type": "float[]",
                        "embed": {
                    "from": [
                    "product_name"
                    ],
                    "model_config": {
                        "model_name": "ts/clip-vit-b-p32"
                    }
                }
            }
            ]
    }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut coll_op = env.create_collection_json(schema_json.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();
    coll.set_curation_sets(["index"]);

    let mut products: Vec<String> =
        strs(&["Cell Phone", "Laptop", "Desktop", "Printer", "Keyboard", "Monitor", "Mouse"]);
    let mut doc = json!({});
    for product in products.iter() {
        doc["product_name"] = json!(product);
        assert!(coll.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll,
        "phone",
        ["embedding"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        ["embedding"]
    )
    .get();

    assert_eq!(results["found"], 7);

    let mut curation_json =
        json!({"id": "exclude-rule", "rule": {"query": "phone", "match": curation_t::MATCH_CONTAINS}});
    curation_json["excludes"] = json!(json!([]));
    *cxx_at(&mut curation_json["excludes"], 0) = json!({});
    cxx_at(&mut curation_json["excludes"], 0)["id"] = json!("0");

    let mut curation = curation_t::default();
    curation_t::parse(&curation_json, "", &mut curation);

    assert!(ov_manager.upsert_curation_item("index", &curation_json).ok());

    results = search!(
        coll,
        "phone",
        ["embedding"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        ["embedding"]
    )
    .get();

    assert_eq!(results["found"], 6);

    assert_eq!(results["hits"][0]["document"]["id"], "4");
    assert_eq!(results["hits"][1]["document"]["id"], "6");
    assert_eq!(results["hits"][2]["document"]["id"], "1");
    assert_eq!(results["hits"][3]["document"]["id"], "5");
    assert_eq!(results["hits"][4]["document"]["id"], "2");
    assert_eq!(results["hits"][5]["document"]["id"], "3");
}

#[test]
fn NestedObjectOverride() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "nested", "type": "object", "facet": true},
            {"name": "nested.brand", "type": "string", "facet": true},
            {"name": "nested.category", "type": "string", "facet": true}
        ],
        "enable_nested_fields": true
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    // Add documents with nested objects
    let mut doc1 = parse(
        r#"{
        "id": "0",
        "name": "Amazing Shoes",
        "nested": {
            "brand": "Nike",
            "category": "shoes"
        }
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "id": "1",
        "name": "Track Shoes",
        "nested": {
            "brand": "Adidas",
            "category": "shoes"
        }
    }"#,
    );

    let mut doc3 = parse(
        r#"{
        "id": "2",
        "name": "Running Shoes",
        "nested": {
            "brand": "Nike",
            "category": "sports"
        }
    }"#,
    );

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC")];

    // Test dynamic filtering with nested object fields
    let mut curation_json = json!({"id": "nested-dynamic-filter", "rule": {"query": "{nested.brand} shoes", "match": curation_t::MATCH_CONTAINS}, "remove_matched_tokens": true, "filter_by": "nested.brand:{nested.brand} && nested.category: shoes", "metadata": {"filtered": true}});

    let mut curation = curation_t::default();
    let mut op_curation = curation_t::parse(&curation_json, "nested-dynamic-filter", &mut curation);
    assert!(op_curation.ok(), "{}", op_curation.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    // Search with brand name
    let mut results = search!(
        coll1,
        "nike shoes",
        ["name", "nested.brand", "nested.category"],
        "",
        EMPTY,
        sort_fields,
        [2, 2, 2],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert!(results.contains("metadata"));
    assert!(results["metadata"]["filtered"].b());

    env.drop_collection("coll1");
}

#[test]
fn CurationWithGroupBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "title", "index": true, "type": "string" },
          {"name": "category", "index": true, "type": "string", "facet": true },
          {"name": "brand", "index": true, "type": "string", "facet": true }
        ]
    }"#,
    );
    let mut ov_manager = env.curation_manager();

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    // Add test documents
    let mut doc1 = parse(r#"{"id": "1", "title": "winter dress", "category": "clothing", "brand": "brandA"}"#);
    let mut doc2 = parse(r#"{"id": "2", "title": "winter shoes", "category": "footwear", "brand": "brandB"}"#);
    let mut doc3 = parse(r#"{"id": "3", "title": "winter hat", "category": "accessories", "brand": "brandA"}"#);
    let mut doc4 = parse(r#"{"id": "4", "title": "winter coat", "category": "clothing", "brand": "brandB"}"#);
    let mut doc5 = parse(r#"{"id": "5", "title": "winter bag", "category": "something-else", "brand": "brandA"}"#);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());

    // Create curation rule that pins documents for exact query "summer"
    let mut curation_json = parse(
        r#"{
       "id": "summer-curation",
       "rule": {
            "query": "summer",
            "match": "exact"
        },
        "includes": [
            {"id": "3", "position": 1},
            {"id": "5", "position": 2}
        ]
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "summer-curation", &mut curation_rule);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    // Test 1: Search without group_by - should show curated results first
    let mut results_no_group = search!(
        coll1,
        "summer",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0
    )
    .get();

    assert_eq!(2 as usize, results_no_group["hits"].size());
    // First two should be curated (pinned) documents
    assert_eq!("3", results_no_group["hits"][0]["document"]["id"].s());
    assert_eq!("5", results_no_group["hits"][1]["document"]["id"].s());
    assert_eq!(true, results_no_group["hits"][0]["curated"].b());
    assert_eq!(true, results_no_group["hits"][1]["curated"].b());

    // Test 2: Search with group_by category - should still show curated results
    let mut results_with_group = search!(
        coll1,
        "summer",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["category"],
        2
    )
    .get();

    // Should have grouped results
    assert!(results_with_group.contains("grouped_hits"));
    assert!((results_with_group["grouped_hits"].size()) >= (1));

    // Look for curated results in grouped hits
    let mut found_curated_doc3 = false;
    let mut found_curated_doc5 = false;
    // Debug: Print the grouped results structure

    for group in results_with_group["grouped_hits"].iter() {
        for hit in group["hits"].iter() {
            let mut doc_id = (hit["document"]["id"].s()).to_string();
            let mut is_curated = hit.contains("curated") && hit["curated"].b();

            if doc_id == "3" && is_curated {
                found_curated_doc3 = true.clone();
            }
            if doc_id == "5" && is_curated {
                found_curated_doc5 = true.clone();
            }
        }
    }

    // Verify that curated documents are present and marked as curated
    assert!(found_curated_doc3);
    assert!(found_curated_doc5);

    env.drop_collection("coll1");
}

#[test]
fn DynamicFilterMatchingMultipleRules() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "category", "type": "string"},
            {"name": "region", "type": "string"},
            {"name": "popularity", "type": "int32", "sort": true}
     ]
    }"#,
    );
    let mut ov_manager = env.curation_manager();

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    // Add test documents
    let mut doc1 =
        parse(r#"{"id":"1","title":"USB-C Charger","category":"Electronics","region":"act","popularity":50}"#);
    let mut doc2 = parse(r#"{"id":"2","title":"Office Stapler","category":"Office","region":"act","popularity":30}"#);
    let mut doc3 = parse(r#"{"id":"3","title":"Notebook","category":"Office","region":"nsw","popularity":70}"#);
    let mut doc4 =
        parse(r#" {"id":"4","title":"Bluetooth Speaker","category":"Electronics","region":"act","popularity":90}"#);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());

    //without any curation
    // DEV typesense#3107: the stray backtick is refused; the search runs with the filter it meant.
    assert_eq!(
        "Could not parse the filter query: unbalanced backticks.",
        search!(coll1, "*", EMPTY, "region:=act`", EMPTY, EMPTY, [0]).error()
    );
    let mut results = search!(coll1, "*", EMPTY, "region:=act", EMPTY, EMPTY, [0]).get();
    assert_eq!(3, results["found"].i());
    assert_eq!("4", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    //now add curations
    let mut curation_json = parse(
        r#"{
       "id": "001-electronics",
       "rule": { "filter_by": "region:={region} && category:=`Electronics`" },
       "includes": [{"id": "1", "position": 1}],
       "sort_by": "popularity:desc",
       "stop_processing": true
    }"#,
    );

    let mut curation_rule = curation_t::default();
    let mut curation_rule2 = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "001-electronics", &mut curation_rule);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut curation_json2 = parse(
        r#"{
       "id": "002-electronics-or-office",
       "rule": { "filter_by": "region:={region} && (category:=`Electronics` || category:= `Office`) " },
       "includes": [{"id": "2", "position": 1}],
       "sort_by": "popularity:desc",
       "stop_processing": true
    }"#,
    );

    parse_op = curation_t::parse(&curation_json2, "002-electronics-or-office", &mut curation_rule2);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json2);

    // should match with curation2 only even though curation1 can be matched with filter_query
    results = search!(
        coll1,
        "*",
        EMPTY,
        "region:=act && (category:=`Electronics` || category:=`Office`) ",
        EMPTY,
        EMPTY,
        [0]
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
    assert_eq!(true, results["hits"][0]["curated"].b());

    //this should match with curation1 only
    results = search!(coll1, "*", EMPTY, "region:=act && category:=`Electronics`", EMPTY, EMPTY, [0]).get();

    assert_eq!(2, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["hits"][1]["document"]["id"].s());
    assert_eq!(true, results["hits"][0]["curated"].b());

    //should not match any curation even though subset of both curations
    results = search!(coll1, "*", EMPTY, "region:=act", EMPTY, EMPTY, [0]).get();

    assert_eq!(3, results["found"].i());
    assert_eq!("4", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
}

#[test]
fn DynamicFilterStandaloneParenTokenDeath() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
          "name": "products",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "category", "type": "string"},
              {"name": "region", "type": "string"},
              {"name": "popularity", "type": "int32", "sort": true}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    // Add test documents
    assert!(
        coll1.add(r#"{"id":"1","title":"USB-C Charger","category":"Electronics","region":"act","popularity":50}"#).ok()
    );
    assert!(
        coll1.add(r#"{"id":"2","title":"Office Stapler","category":"Office","region":"act","popularity":30}"#).ok()
    );
    assert!(coll1.add(r#"{"id":"3","title":"Notebook","category":"Office","region":"nsw","popularity":70}"#).ok());
    assert!(
        coll1
            .add(r#"{"id":"4","title":"Bluetooth Speaker","category":"Electronics","region":"act","popularity":90}"#)
            .ok()
    );

    // Curation with a space after "( to force "(" to be a standalone token.
    let mut curation_json = parse(
        r#"
        {
        "id": "crash-standalone-paren",
        "rule": { "filter_by": "region:={region} && ( category:=`Electronics` )" },
        "includes": [],
        "sort_by": "popularity:desc",
        "stop_processing": true
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "crash-standalone-paren", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "*", EMPTY, "region:=act && ( category:=`Electronics` )", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());
    assert_eq!("4", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
}

#[test]
fn DynamicOverridePlaceHolderFieldNameTypo() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
          "name": "products",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "categoryType", "type": "string"},
              {"name": "region", "type": "string"},
              {"name": "popularity", "type": "int32", "sort": true}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    // Add test documents
    assert!(
        coll1
            .add(r#"{"id":"1","title":"Office Charger","categoryType":"Electronics","region":"act","popularity":50}"#)
            .ok()
    );
    assert!(
        coll1.add(r#"{"id":"2","title":"Office Stapler","categoryType":"Office","region":"act","popularity":30}"#).ok()
    );
    assert!(coll1.add(r#"{"id":"3","title":"Notebook","categoryType":"Office","region":"nsw","popularity":70}"#).ok());
    assert!(
        coll1
            .add(
                r#"{"id":"4","title":"Bluetooth Speaker","categoryType":"Electronics","region":"act","popularity":90}"#
            )
            .ok()
    );

    let mut curation_json = parse(
        r#"
        {
        "id": "placeholder_field",
        "rule": {
            "query": "{categoryType}",
            "match": "contains"
          },
          "filter_by": "categoryType:={categoryType}",
          "filter_curated_hits": false,
          "stop_processing": false,
          "metadata": {
            "text": "placeholder_field filter triggered"
          }
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "placeholder_field", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "Office", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("placeholder_field filter triggered", results["metadata"]["text"].s());
}

#[test]
fn DiversityOverrideParsing() {
    let mut env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "tags",
                "fields": [
                    {"name": "app_id", "type": "string"},
                    {"name": "ui_elements.group_id", "type": "string[]"},
                    {"name": "embedding", "type": "float[]", "num_dim": 768}
                ]
            }"#,
    );
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut ov_manager = env.curation_manager();

    let mut tags_coll = collection_create_op.get();
    tags_coll.set_curation_sets(["index"]);

    let mut json = parse(
        r#"{
                  "diversity": {
                    "similarity_metric": [
                      {
                        "field": "flow_id",
                        "method": "equality",
                        "weight": 0.6
                      },
                      {
                        "field": "app_id",
                        "method": "equality"
                      },
                      {
                        "field": "ui_elements.group_id",
                        "method": "jaccard",
                        "weight": 0.1
                      },
                      {
                        "field": "embedding",
                        "method": "vector_distance"
                      }
                    ]
                  }
                }"#,
    );

    let mut diversity = DiversityShim::default();
    let mut op = diversity_parse(&json, &mut diversity);
    assert!(op.ok(), "{}", op.error());

    assert_eq!(4 as usize, diversity.similarity_equation.size());
    assert_eq!("flow_id", diversity.similarity_equation[0].field);
    assert_eq!(similarity_methods::equality, diversity.similarity_equation[0].method);
    assert_float_eq(0.6, diversity.similarity_equation[0].weight);

    assert_eq!("app_id", diversity.similarity_equation[1].field);
    assert_eq!(similarity_methods::equality, diversity.similarity_equation[1].method);
    assert_float_eq(1, diversity.similarity_equation[1].weight);

    assert_eq!("ui_elements.group_id", diversity.similarity_equation[2].field);
    assert_eq!(similarity_methods::jaccard, diversity.similarity_equation[2].method);
    assert_float_eq(0.1, diversity.similarity_equation[2].weight);

    assert_eq!("embedding", diversity.similarity_equation[3].field);
    assert_eq!(similarity_methods::vector_distance, diversity.similarity_equation[3].method);
    assert_float_eq(1, diversity.similarity_equation[3].weight);

    json["id"] = json!("foo");
    json["rule"]["tags"].push_back("screen_pattern_rule");

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut req_params =
        params(&[(&*("collection"), &*("tags")), (&*("q"), &*("*")), (&*("curation_tags"), &*("screen_pattern_rule"))]);

    let mut curation = curation_t::default();
    op = curation_t::parse_with(&json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());
    let mut create_op = ov_manager.upsert_curation_item("index", &json);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("`flow_id` field not found in the schema.", search_op.error());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "flow_id", "type": "string", "sort": true}
        ]
    }"#,
    );
    let mut alter_op = tags_coll.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    op = curation_t::parse_with(&json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());
    create_op = ov_manager.upsert_curation_item("index", &json);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Enable sorting/faceting on `app_id` field to use in diversity.", search_op.error());

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "app_id", "drop": true},
            {"name": "app_id", "type": "string", "facet": true}
        ]
    }"#,
    );
    alter_op = tags_coll.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    op = curation_t::parse_with(&json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());
    create_op = ov_manager.upsert_curation_item("index", &json);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Enable faceting on `ui_elements.group_id` array field to use in diversity.", search_op.error());

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "ui_elements.group_id", "drop": true},
            {"name": "ui_elements.group_id", "type": "string[]", "facet": true}
        ]
    }"#,
    );
    alter_op = tags_coll.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    op = curation_t::parse_with(&json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());
    assert_eq!("foo", curation.id);
    assert_eq!(1 as usize, curation.rule.tags.size());
    assert_eq!("screen_pattern_rule", curation.rule.tags.iter().next().unwrap());
    assert_eq!(4 as usize, ts_engine::curation::diversity_metrics(&curation.diversity).len());

    create_op = ov_manager.upsert_curation_item("index", &json);
    assert!(create_op.ok(), "{}", create_op.error());

    //emulate restart
    drop(collection_create_op);
    drop(tags_coll);
    drop(coll_mul_fields);
    env.restart();
    let ov_manager = env.curation_manager();

    let mut tags_coll = env.get_collection("tags").unwrap();
    let mut get_op = ov_manager.get_curation_item("index", "foo");
    assert!(get_op.ok(), "{}", get_op.error());

    op = curation_t::parse_with(&json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());

    assert_eq!("foo", curation.id);
    assert_eq!(1 as usize, curation.rule.tags.size());
    assert_eq!("screen_pattern_rule", curation.rule.tags.iter().next().unwrap());
    assert_eq!(4 as usize, ts_engine::curation::diversity_metrics(&curation.diversity).len());

    //diversity weights should accept only numbers
    json = parse(
        r#"{
                  "diversity": {
                    "similarity_metric": [
                      {
                        "field": "flow_id",
                        "method": "equality",
                        "weight": 6
                      }
                    ]
                  }
    }"#,
    );

    let mut diversity2 = DiversityShim::default();
    op = diversity_parse(&json, &mut diversity2);
    assert!(op.ok(), "{}", op.error());

    json = parse(
        r#"{
                  "diversity": {
                    "similarity_metric": [
                      {
                        "field": "flow_id",
                        "method": "equality",
                        "weight": "6"
                      }
                    ]
                  }
    }"#,
    );

    op = diversity_parse(&json, &mut diversity2);
    assert!(!op.ok());

    let mut diversity3 = DiversityShim::default();
    json = parse(
        r#"{
                  "diversity": {
                    "similarity_metric": [
                      {
                        "field": "flow_id",
                        "method": "equality",
                        "weight": "true"
                      }
                    ]
                  }
    }"#,
    );

    op = diversity_parse(&json, &mut diversity3);
    assert!(!op.ok());

    json = parse(
        r#"{
                  "diversity": {
                    "similarity_metric": [
                      {
                        "field": "flow_id",
                        "method": "equality",
                        "weight": true
                      }
                    ]
                  }
    }"#,
    );

    op = diversity_parse(&json, &mut diversity3);
    assert!(!op.ok());

    json = parse(
        r#"{
                  "diversity": {
                    "similarity_metric": [
                      {
                        "field": "flow_id",
                        "method": "equality",
                        "weight": "32.1244, 25.1242"
                      }
                    ]
                  }
    }"#,
    );

    op = diversity_parse(&json, &mut diversity3);
    assert!(!op.ok());
}

#[test]
fn DiversityOverride() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "tags",
                "fields": [
                    {"name": "tags", "type": "string[]", "facet": true},
                    {"name": "embedding", "type": "float[]", "num_dim": 4, "optional": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(r#"{"tags": ["gold", "silver"], "embedding": [0.851758, 0.909671, 0.823431, 0.372063]}"#),
        parse(r#"{"tags": ["FINE PLATINUM"]}"#),
        parse(r#"{"tags": ["bronze", "gold"], "embedding": [0.97826, 0.933157, 0.39557, 0.306488]}"#),
        parse(r#"{"tags": ["silver"], "embedding": [0.97826, 0.933157, 0.39557, 0.306488]}"#),
        parse(r#"{"tags": ["silver", "gold", "bronze"]}"#),
        parse(r#"{"tags": ["silver", "FINE PLATINUM"], "embedding": [0.230606, 0.634397, 0.514009, 0.399594]}"#),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut ov_manager = env.curation_manager();

    let mut tags_coll = collection_create_op.get();
    tags_coll.set_curation_sets(["index"]);
    for json in documents.iter() {
        let mut add_op = tags_coll.add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[(&*("collection"), &*("tags")), (&*("q"), &*("*"))]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(6 as usize, res_obj["hits"].size());
    for i in 0..6 {
        assert_eq!((5 - i).to_string(), res_obj["hits"][i]["document"]["id"]);
    }

    let mut json = parse(
        r#"{
                  "id": "foo",
                  "rule": {
                    "tags": [
                      "screen_pattern_rule"
                    ]
                  },
                  "diversity": {
                    "similarity_metric": [
                      {
                        "field": "tags",
                        "method": "jaccard"
                      }
                    ]
                  }
                }"#,
    );
    let mut curation = curation_t::default();
    let mut op = curation_t::parse_with(&json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &json);

    req_params =
        params(&[(&*("collection"), &*("tags")), (&*("q"), &*("*")), (&*("curation_tags"), &*("screen_pattern_rule"))]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(6 as usize, res_obj["hits"].size());
    assert_eq!("5", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][4]["document"]["id"]);
    assert_eq!("4", res_obj["hits"][5]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("*")),
        (&*("curation_tags"), &*("screen_pattern_rule")),
        (&*("diversity_lambda"), &*("1")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(6 as usize, res_obj["hits"].size());
    for i in 0..6 {
        assert_eq!((5 - i).to_string(), res_obj["hits"][i]["document"]["id"]);
    }

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("*")),
        (&*("curation_tags"), &*("screen_pattern_rule")),
        (&*("page"), &*("1")),
        (&*("per_page"), &*("2")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("5", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("*")),
        (&*("curation_tags"), &*("screen_pattern_rule")),
        (&*("page"), &*("2")),
        (&*("per_page"), &*("2")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("0", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][1]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("*")),
        (&*("curation_tags"), &*("screen_pattern_rule")),
        (&*("page"), &*("3")),
        (&*("per_page"), &*("2")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("4", res_obj["hits"][1]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("*")),
        (&*("curation_tags"), &*("screen_pattern_rule")),
        (&*("page"), &*("4")),
        (&*("per_page"), &*("2")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(0 as usize, res_obj["hits"].size());

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("*")),
        (&*("curation_tags"), &*("screen_pattern_rule")),
        (&*("diversity_limit"), &*("3")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(6, res_obj["found"].i());
    assert_eq!(6 as usize, res_obj["hits"].size());
    for i in 0..6 {
        assert_eq!((5 - i).to_string(), res_obj["hits"][i]["document"]["id"]);
    }

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("*")),
        (&*("curation_tags"), &*("screen_pattern_rule")),
        (&*("diversity_limit"), &*("4")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!("5", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("2", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("4", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][4]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][5]["document"]["id"]);

    json = parse(
        r#"{
              "id": "bar",
              "rule": {
                "tags": [
                  "vector_rule"
                ]
              },
              "diversity": {
                "similarity_metric": [
                  {
                    "field": "embedding",
                    "method": "vector_distance"
                  }
                ]
              }
            }"#,
    );
    op = curation_t::parse_with(&json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &json);

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("gold")),
        (&*("query_by"), &*("tags")),
        (&*("vector_query"), &*("embedding:([0.96826, 0.94, 0.39557, 0.306488])")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("4", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("5", res_obj["hits"][4]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("tags")),
        (&*("q"), &*("gold")),
        (&*("query_by"), &*("tags")),
        (&*("vector_query"), &*("embedding:([0.96826, 0.94, 0.39557, 0.306488])")),
        (&*("curation_tags"), &*("vector_rule")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("4", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("5", res_obj["hits"][2]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][3]["document"]["id"]);
    assert_eq!("3", res_obj["hits"][4]["document"]["id"]);
}

#[test]
fn DiversityForwardOnlyIteratorBug() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "diversity_iter",
                "fields": [
                    {"name": "sort_order", "type": "int32", "sort": true},
                    {"name": "tag_groups", "type": "string[]", "facet": true}
                ]
            }"#,
    );

    // Doc 0 & 1 share tags "a","b" => Jaccard(0,1) = |{a,b}|/|{a,b,c,d}| = 0.5
    // Docs 2,3,4 share nothing with Doc 0 => Jaccard(0,N) = 0
    let mut documents: Vec<Value> = vec![
        parse(r#"{"sort_order": 1, "tag_groups": ["a", "b", "c"]}"#),
        parse(r#"{"sort_order": 2, "tag_groups": ["a", "b", "d"]}"#),
        parse(r#"{"sort_order": 3, "tag_groups": ["e", "f"]}"#),
        parse(r#"{"sort_order": 4, "tag_groups": ["g", "h"]}"#),
        parse(r#"{"sort_order": 5, "tag_groups": ["i", "j"]}"#),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut ov_manager = env.curation_manager();

    let mut coll = collection_create_op.get();
    coll.set_curation_sets(["index"]);
    for json in documents.iter() {
        let mut add_op = coll.add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    // Create curation rule with Jaccard diversity on tag_groups
    let mut curation_json = parse(
        r#"{
                "id": "diversity_iter_rule",
                "rule": {
                    "tags": ["diverse"]
                },
                "diversity": {
                    "similarity_metric": [
                        {
                            "field": "tag_groups",
                            "method": "jaccard"
                        }
                    ]
                }
            }"#,
    );
    let mut curation = curation_t::default();
    let mut op = curation_t::parse_with(&curation_json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    // Baseline: sort_by ascending, NO diversity (lambda=1)
    let mut req_params = params(&[
        (&*("collection"), &*("diversity_iter")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("tag_groups")),
        (&*("sort_by"), &*("sort_order:asc")),
        (&*("curation_tags"), &*("diverse")),
        (&*("diversity_lambda"), &*("1")),
        (&*("diversity_limit"), &*("10")),
    ]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    // With no diversity, order follows sort_order:asc => 0, 1, 2, 3, 4
    assert_eq!("0", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);

    // MAX diversity (lambda=0): position 1 should NOT be doc "1" (Jaccard=0.5 with doc "0")
    // It should be doc "2", "3", or "4" (Jaccard=0 with doc "0", maximally different)
    req_params = params(&[
        (&*("collection"), &*("diversity_iter")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("tag_groups")),
        (&*("sort_by"), &*("sort_order:asc")),
        (&*("curation_tags"), &*("diverse")),
        (&*("diversity_lambda"), &*("0")),
        (&*("diversity_limit"), &*("10")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    // Position 0 is still doc "0" (first in sort order, highest relevance with lambda=0)
    assert_eq!("0", res_obj["hits"][0]["document"]["id"]);
    // Position 1 must NOT be doc "1" -- it has Jaccard=0.5 with doc "0" (most similar)
    // With max diversity, any of docs "2","3","4" (Jaccard=0) should come first
    assert_ne!("1", res_obj["hits"][1]["document"]["id"].s());

    env.drop_collection("diversity_iter");
}

#[test]
fn TextSortBucketDiversification() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "test",
                "fields": [
                    {"name": "field", "type": "string", "sort": true},
                    {"name": "mmr_field", "type": "int32", "sort": true, "facet": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(r#"{"field": "maximum", "mmr_field": 1}"#),
        parse(r#"{"field": "max", "mmr_field": 0}"#),
        parse(r#"{"field": "maximum", "mmr_field": 1}"#),
    ];
    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut coll = collection_create_op.get();
    for json in documents.iter() {
        let mut add_op = coll.add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("test")),
        (&*("q"), &*("maxi")),
        (&*("query_by"), &*("field")),
        (&*("sort_by"), &*("_text_match(bucket_size: 3):desc, mmr_field:desc")),
        (&*("typo_tokens_threshold"), &*("3")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"]);
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][2]["document"]["id"]);

    let mut json = parse(
        r#"{
                  "id": "foo",
                  "rule": {
                    "tags": [
                      "screen_pattern_rule"
                    ]
                  },
                  "diversity": {
                    "similarity_metric": [
                      {
                        "field": "mmr_field",
                        "method": "equality"
                      }
                    ]
                  }
                }"#,
    );
    let mut curation = curation_t::default();
    let mut op = curation_t::parse_with(&json, "", &mut curation, "", EMPTY, EMPTY);
    assert!(op.ok(), "{}", op.error());

    let mut ov_manager = env.curation_manager();
    ov_manager.upsert_curation_item("index", &json);
    coll.set_curation_sets(["index"]);

    req_params = params(&[
        (&*("collection"), &*("test")),
        (&*("q"), &*("maxi")),
        (&*("query_by"), &*("field")),
        (&*("sort_by"), &*("_text_match(bucket_size: 3):desc, mmr_field:desc")),
        (&*("typo_tokens_threshold"), &*("3")),
        (&*("curation_tags"), &*("screen_pattern_rule")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"]);
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);
}

#[test]
fn StemmingWithCuration() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
          "name": "products",
          "fields": [
              {"name": "title", "type": "string", "stem": true},
              {"name": "categoryType", "type": "string"},
              {"name": "region", "type": "string"},
              {"name": "popularity", "type": "int32", "sort": true}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    // Add test documents
    assert!(
        coll1
            .add(
                r#"{"id":"1","title":"Bluetooth Speakers","categoryType":"Electronics","region":"act","popularity":90}"#
            )
            .ok()
    );
    assert!(
        coll1
            .add(r#"{"id":"2","title":"Child Play","categoryType":"Electronics","region":"act","popularity":90}"#)
            .ok()
    );
    assert!(
        coll1
            .add(
                r#"{"id":"3","title":"Children Notebooks","categoryType":"Electronics","region":"act","popularity":90}"#
            )
            .ok()
    );
    assert!(
        coll1.add(r#"{"id":"4","title":"Person Info","categoryType":"Office","region":"nsw","popularity":60}"#).ok()
    );
    assert!(
        coll1.add(r#"{"id":"5","title":"People Info","categoryType":"Office","region":"nsw","popularity":60}"#).ok()
    );
    assert!(coll1.add(r#"{"id":"6","title":"Diabetes","categoryType":"Office","region":"nsw","popularity":60}"#).ok());

    //check with stemming dictionary for irregular plurals
    let mut json_lines: Vec<String> = vec![];
    let mut json_line = ("{\"word\": \"people\", \"root\":\"person\"}").to_string();
    json_lines.push_back(json_line);
    json_line = "{\"word\": \"children\", \"root\":\"child\"}".to_string();
    json_lines.push_back(json_line);
    json_line = "{\"word\": \"diabetes\", \"root\":\"diabet\"}".to_string();
    json_lines.push_back(json_line);

    assert!(env.stemmer_manager().upsert_stemming_dictionary("set1", &json_lines).ok());

    let mut curation_json = parse(
        r#"
        {
        "id": "stemmer",
        "rule": {
            "query": "Children",
            "match": "exact",
            "stem" : true,
            "stemming_dictionary": "set1"
          },
          "includes": [
                {"id": "1", "position": 1}
         ]
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "stemming", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "Children", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s()); //added by curation rule
    assert_eq!("3", results["hits"][1]["document"]["id"].s());

    results.clear();
    res_op = search!(coll1, "Child", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(3, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s()); //added by curation rule
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("3", results["hits"][2]["document"]["id"].s());

    curation_json = parse(
        r#"
        {
        "id": "stemmer2",
        "rule": {
            "query": "People",
            "match": "exact",
            "stem" : true,
            "stemming_dictionary": "set1"
          },
          "includes": [
                {"id": "1", "position": 1}
         ]
        }
    "#,
    );

    parse_op = curation_t::parse(&curation_json, "stemming2", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    res_op = search!(coll1, "Person", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(2, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s()); //added by curation rule
    assert_eq!("4", results["hits"][1]["document"]["id"].s());

    results.clear();
    res_op = search!(coll1, "People", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(2, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s()); //added by curation rule
    assert_eq!("5", results["hits"][1]["document"]["id"].s());

    //curations rule should match, if search field has stemming enabled and curation rule has disabled
    curation_json = parse(
        r#"
        {
        "id": "stemmer3",
        "rule": {
            "query": "Diabetes",
            "match": "contains",
            "stem" : false,
            "stemming_dictionary": "set1"
          },
          "includes": [
                {"id": "1", "position": 1}
         ]
        }
    "#,
    );

    parse_op = curation_t::parse(&curation_json, "stemming3", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    results.clear();
    res_op = search!(coll1, "Diabetes", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(2, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s()); //added by curation rule
    assert_eq!("6", results["hits"][1]["document"]["id"].s());
}

#[test]
fn CurationSetShouldNotStripPhraseQueryOperators() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
          "name": "phrase_products",
          "fields": [
              {"name": "title", "type": "string", "stem": true},
              {"name": "points", "type": "int32", "sort": true}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    coll.set_curation_sets(["index"]);

    assert!(coll.add(r#"{"id":"1","title":"Child Play","points":10}"#).ok());
    assert!(coll.add(r#"{"id":"2","title":"Play Child","points":5}"#).ok());

    let mut res_op = search!(coll, r#""Child Play""#, ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(1, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    let mut curation_json = parse(
        r#"
        {
        "id": "phrase-unrelated",
        "rule": {
            "query": "Unrelated",
            "match": "exact"
          },
          "includes": [
                {"id": "1", "position": 1}
         ]
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "phrase-unrelated", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    res_op = search!(coll, r#""Child Play""#, ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(1, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
}

#[test]
fn CurationIncludesPreservePinnedReferenceFacetIdentity() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut listings_schema = parse(
        r#"{
        "name": "curated_listings",
        "fields": [
            {"name": "listing_id", "type": "string"},
            {"name": "title", "type": "string"},
            {"name": "is_hidden", "type": "int32"}
        ]
    }"#,
    );
    let mut listings_create_op = env.create_collection_json(listings_schema.clone());
    assert!(listings_create_op.ok(), "{}", listings_create_op.error());
    let mut listings = listings_create_op.get();
    listings.set_curation_sets(["index"]);

    let mut listing_docs: Vec<Value> = vec![
        parse(r#"{"id":"l1","listing_id":"l1","title":"backpack red","is_hidden":0}"#),
        parse(r#"{"id":"l2","listing_id":"l2","title":"backpack blue","is_hidden":0}"#),
        parse(r#"{"id":"l3","listing_id":"l3","title":"backpack green","is_hidden":0}"#),
    ];
    for listing in listing_docs.iter() {
        let mut add_op = listings.add(listing.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut offers_schema = parse(
        r#"{
        "name": "curated_offers",
        "fields": [
            {"name": "listing_ref", "type": "string", "reference": "curated_listings.listing_id"},
            {"name": "in_stock", "type": "bool"},
            {"name": "price", "type": "int32", "facet": true}
        ]
    }"#,
    );
    let mut offers_create_op = env.create_collection_json(offers_schema.clone());
    assert!(offers_create_op.ok(), "{}", offers_create_op.error());
    let mut offer_docs: Vec<Value> = vec![
        parse(r#"{"listing_ref":"l1","in_stock":true,"price":10}"#),
        parse(r#"{"listing_ref":"l2","in_stock":true,"price":20}"#),
        parse(r#"{"listing_ref":"l3","in_stock":true,"price":30}"#),
    ];
    for offer in offer_docs.iter() {
        let mut add_op = offers_create_op.get().add(offer.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut curation_manager = env.curation_manager();
    let mut curation = parse(
        r#"{
        "id": "pinned-reference-facet-includes",
        "rule": {"query": "backpack blue", "match": "exact"},
        "includes": [{"id": "l1", "position": 1}],
        "filter_curated_hits": true,
        "remove_matched_tokens": false
    }"#,
    );
    assert!(curation_manager.upsert_curation_item("index", &curation).ok());

    let mut req_params = params(&[
        (&*("collection"), &*("curated_listings")),
        (&*("q"), &*("backpack blue")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*("$curated_offers(in_stock:=true && price:>0) && is_hidden:=0")),
        (&*("facet_by"), &*("$curated_offers(price)")),
        (&*("enable_curations"), &*("true")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"]);
    assert_eq!("l1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("l2", res_obj["hits"][1]["document"]["id"]);
    assert_eq!(true, res_obj["hits"][0]["curated"]);
    assert_eq!("$curated_offers(price)", res_obj["facet_counts"][0]["field_name"]);
    assert_eq!(2 as usize, res_obj["facet_counts"][0]["counts"].size());

    let mut facet_counts: std::collections::BTreeMap<String, i64> = Default::default();
    for count in res_obj["facet_counts"][0]["counts"].iter() {
        facet_counts.insert((count["value"].s()).to_string(), (count["count"].i()).into());
    }
    assert_eq!(1, facet_counts["10"]);
    assert_eq!(1, facet_counts["20"]);
    assert_eq!(2, res_obj["facet_counts"][0]["stats"]["total_values"].i());

    curation["remove_matched_tokens"] = json!(true);
    assert!(curation_manager.upsert_curation_item("index", &curation).ok());

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"]);
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("l1", res_obj["hits"][0]["document"]["id"]);
    assert_eq!(true, res_obj["hits"][0]["curated"]);
    assert_eq!("$curated_offers(price)", res_obj["facet_counts"][0]["field_name"]);
    assert_eq!(3 as usize, res_obj["facet_counts"][0]["counts"].size());
    facet_counts.clear();
    for count in res_obj["facet_counts"][0]["counts"].iter() {
        facet_counts.insert((count["value"].s()).to_string(), (count["count"].i()).into());
    }
    assert_eq!(1, facet_counts["10"]);
    assert_eq!(1, facet_counts["20"]);
    assert_eq!(1, facet_counts["30"]);
    assert_eq!(3, res_obj["facet_counts"][0]["stats"]["total_values"].i());
}

#[test]
fn StaticFilterCurationsShouldRemoveStemmedRuleTokens() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
          "name": "stemmed_filter_products",
          "fields": [
              {"name": "title", "type": "string", "stem_dictionary": "set1"},
              {"name": "category", "type": "string", "facet": true},
              {"name": "points", "type": "int32", "sort": true}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    coll.set_curation_sets(["index"]);

    let mut json_lines: Vec<String> = strs(&[r#"{"word": "diabetes", "root":"diabet"}"#]);
    assert!(env.stemmer_manager().upsert_stemming_dictionary("set1", &json_lines).ok());

    assert!(coll.add(r#"{"id":"1","title":"Wellness Handbook","category":"office","points":50}"#).ok());
    assert!(coll.add(r#"{"id":"2","title":"Diabetes Management","category":"office","points":40}"#).ok());
    assert!(coll.add(r#"{"id":"3","title":"Diabetes Recipes","category":"kitchen","points":30}"#).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let mut res_op = search!(coll, "Diabetes", ["title"], "", EMPTY, sort_fields, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());

    let mut curation_json = parse(
        r#"
        {
        "id": "stemmed-filter",
        "rule": {
            "query": "Diabetes",
            "match": "exact",
            "stem" : false
          },
          "remove_matched_tokens": true,
          "filter_by": "category:=office"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "stemmed-filter", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    res_op = search!(coll, "Diabetes", ["title"], "", EMPTY, sort_fields, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(2, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);
}

#[test]
fn SynonymsMatchWithCuration() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
          "name": "products",
          "fields": [
              {"name": "title", "type": "string", "stem": true},
              {"name": "categoryType", "type": "string"},
              {"name": "region", "type": "string"},
              {"name": "popularity", "type": "int32", "sort": true}
          ],
          "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    // Add test documents
    assert!(
        coll1
            .add(r#"{"id":"1","title":"Office Chargers","categoryType":"Electronics","region":"act","popularity":50}"#)
            .ok()
    );
    assert!(
        coll1
            .add(r#"{"id":"2","title":"Office Staplers","categoryType":"Office","region":"act","popularity":30}"#)
            .ok()
    );
    assert!(coll1.add(r#"{"id":"3","title":"Notebook","categoryType":"Office","region":"nsw","popularity":70}"#).ok());
    assert!(
        coll1
            .add(
                r#"{"id":"4","title":"Bluetooth Speakers","categoryType":"Electronics","region":"act","popularity":90}"#
            )
            .ok()
    );
    assert!(
        coll1
            .add(r#"{"id":"5","title":"Office Notebooks","categoryType":"Electronics","region":"act","popularity":90}"#)
            .ok()
    );
    assert!(
        coll1.add(r#"{"id":"6","title":"Payment Card","categoryType":"Office","region":"act","popularity":80}"#).ok()
    );

    let mut curation_json = parse(
        r#"
        {
        "id": "synonyms",
        "rule": {
            "query": "Speaker",
            "match": "exact",
            "synonyms" : true
          },
          "includes": [
                {"id": "4", "position": 1}
         ]
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "stemming", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut synonym = parse(
        r#"{
        "id": "notebook-syn",
        "synonyms": ["notebook", "speaker"]
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym).ok());

    let mut res_op = search!(coll1, "Notebook", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(3, results["found"].i());
    assert_eq!("4", results["hits"][0]["document"]["id"].s()); //added by curation rule
    assert_eq!("3", results["hits"][1]["document"]["id"].s());
    assert_eq!("5", results["hits"][2]["document"]["id"].s());

    //multipel token synonym
    curation_json = parse(
        r#"
        {
        "id": "synonyms2",
        "rule": {
            "query": "credit card",
            "match": "exact",
            "synonyms" : true
          },
          "includes": [
                {"id": "4", "position": 1}
         ]
        }
    "#,
    );

    parse_op = curation_t::parse(&curation_json, "stemming2", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut synonym2 = parse(
        r#"{
        "id": "card-synonyms",
        "synonyms": ["credit card", "payment card", "cc"]
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym2).ok());

    res_op = search!(coll1, "payment card", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(2, results["found"].i());
    assert_eq!("4", results["hits"][0]["document"]["id"].s()); //added by curation rule
    assert_eq!("6", results["hits"][1]["document"]["id"].s());
}

#[test]
fn ToJsonSerializesSynonymsStemFields() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    // curation with synonyms + stem + stemming_dictionary
    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back(r#"{"word": "shoes", "root": "shoe"}"#);
    assert!(env.stemmer_manager().upsert_stemming_dictionary("test-dict", &json_lines).ok());

    let mut curation_json = parse(
        r#"{
        "id": "test-all-fields",
        "rule": {
            "query": "running shoes",
            "match": "exact",
            "synonyms": true,
            "stem": true,
            "stemming_dictionary": "test-dict"
        },
        "includes": [{"id": "0", "position": 1}]
    }"#,
    );

    let mut curation = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "test-all-fields", &mut curation);
    assert!(parse_op.ok(), "{}", parse_op.error());

    let mut serialized = curation.to_json();
    assert!(serialized["rule"]["synonyms"].b());
    assert!(serialized["rule"]["stem"].b());
    assert_eq!("test-dict", serialized["rule"]["stemming_dictionary"].s());

    // curation with only synonyms (no stem)
    curation_json = parse(
        r#"{
        "id": "test-synonyms-only",
        "rule": {
            "query": "sneakers",
            "match": "exact",
            "synonyms": true
        },
        "includes": [{"id": "0", "position": 1}]
    }"#,
    );

    let mut curation2 = curation_t::default();
    parse_op = curation_t::parse(&curation_json, "test-synonyms-only", &mut curation2);
    assert!(parse_op.ok(), "{}", parse_op.error());

    serialized = curation2.to_json();
    assert!(serialized["rule"]["synonyms"].b());
    assert!(!serialized["rule"]["stem"].b());
    assert_eq!(0, serialized["rule"].count("stemming_dictionary"));

    // curation with only stem (no synonyms, no dictionary)
    curation_json = parse(
        r#"{
        "id": "test-stem-only",
        "rule": {
            "query": "walking",
            "match": "exact",
            "stem": true
        },
        "includes": [{"id": "0", "position": 1}]
    }"#,
    );

    let mut curation3 = curation_t::default();
    parse_op = curation_t::parse(&curation_json, "test-stem-only", &mut curation3);
    assert!(parse_op.ok(), "{}", parse_op.error());

    serialized = curation3.to_json();
    assert!(!serialized["rule"]["synonyms"].b());
    assert!(serialized["rule"]["stem"].b());
    assert_eq!(0, serialized["rule"].count("stemming_dictionary"));

    // curation with neither synonyms nor stem (defaults)
    curation_json = parse(
        r#"{
        "id": "test-defaults",
        "rule": {
            "query": "boots",
            "match": "exact"
        },
        "includes": [{"id": "0", "position": 1}]
    }"#,
    );

    let mut curation4 = curation_t::default();
    parse_op = curation_t::parse(&curation_json, "test-defaults", &mut curation4);
    assert!(parse_op.ok(), "{}", parse_op.error());

    serialized = curation4.to_json();
    assert!(!serialized["rule"]["synonyms"].b());
    assert!(!serialized["rule"]["stem"].b());
    assert_eq!(0, serialized["rule"].count("stemming_dictionary"));
}

#[test]
fn OverridesWithRerankHybridSearches() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
        "name": "articles",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "content", "type": "string"},
            {"name": "embedding", "type": "float[]",
                "embed": {
                        "from": ["title", "content"],
                        "model_config": {
                            "model_name": "ts/clip-vit-b-p32"
                        }
                }
            }
        ]
    }"#,
    );
    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    // Add test documents
    assert!(coll1.add(r#"{"id": "1", "title": "University Libraries", "content": "The library system includes Main Library and other specialized collections"}"#).ok());
    assert!(coll1.add(r#"{"id": "2", "title": "Library Services Guide", "content": "A comprehensive guide to using the library resources"}"#).ok());
    assert!(coll1.add(r#"{"id": "3", "title": "Campus Dining Options", "content": "Explore the various dining halls and restaurants on campus"}"#).ok());
    assert!(coll1.add(r#"{"id": "4", "title": "Student Life at University", "content": "Overview of student organizations and campus activities"}"#).ok());

    let mut curation_json = parse(
        r#"{
            "id": "rerank_hybrid",
            "rule": {
                "query": "library",
                "match": "contains"
            },
            "includes": [{
                "id": "1", "position": 1
            }]
        }"#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "rerank_hybrid", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut req_params = params(&[
        (&*("collection"), &*("articles")),
        (&*("q"), &*("library")),
        (&*("query_by"), &*("title, content, embedding")),
        (&*("query_by_weights"), &*("10,5,1")),
    ]);

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);

    //now search with rerank-hybrid-matches
    req_params = params(&[
        (&*("collection"), &*("articles")),
        (&*("q"), &*("library")),
        (&*("query_by"), &*("title, content, embedding")),
        (&*("query_by_weights"), &*("10,5,1")),
        (&*("rerank_hybrid_matches"), &*("true")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"]);
}

#[test]
fn FilterCurationsWithSemanticOnlySearch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut schema = parse(
        r#"{
        "name": "semantic_curation_products",
        "fields": [
            {"name": "product_name", "type": "string"},
            {"name": "color", "type": "string", "facet": true},
            {"name": "embedding", "type": "float[]",
                "embed": {
                    "from": ["product_name"],
                    "model_config": {
                        "model_name": "ts/e5-small"
                    }
                }
            }
        ]
    }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut coll_op = env.create_collection_json(schema.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();
    coll.set_curation_sets(["index"]);

    assert!(coll.add(r#"{"id": "1", "product_name": "test product one", "color": "red"}"#).ok());
    assert!(coll.add(r#"{"id": "2", "product_name": "test product two", "color": "blue"}"#).ok());
    assert!(coll.add(r#"{"id": "3", "product_name": "another product", "color": "red"}"#).ok());

    let mut curation_json = parse(
        r#"{
        "id": "semantic-filter",
        "rule": {
            "query": "test",
            "match": "contains"
        },
        "filter_by": "color:=red",
        "stop_processing": true,
        "remove_matched_tokens": true
    }"#,
    );

    assert!(ov_manager.upsert_curation_item("index", &curation_json).ok());

    let mut results = search!(
        coll,
        "test",
        ["embedding"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        ["embedding"]
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    let mut first_id = results["hits"][0]["document"]["id"].s();
    let mut second_id = results["hits"][1]["document"]["id"].s();
    assert!((first_id == "1" && second_id == "3") || (first_id == "3" && second_id == "1"));
}

#[test]
fn DynamicFilterRuleBeforeStaticRuleKeepsIndexInSync() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_dynamic_then_static",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "brand", "type": "string"},
              {"name": "category", "type": "string"},
              {"name": "price", "type": "float"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"shoes","brand":"nike","category":"footwear","price":10}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"sneakers","brand":"nike","category":"footwear","price":10}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"shoes","brand":"nike","category":"bags","price":10}"#).ok());

    let mut dynamic_curation_json = parse(
        r#"
        {
          "id": "a-dyn",
          "rule": {
              "filter_by": "brand:={brand}"
          },
          "sort_by": "price:desc",
          "stop_processing": false
        }
    "#,
    );

    let mut dynamic_ov = curation_t::default();
    let mut parse_op = curation_t::parse(&dynamic_curation_json, "a-dyn", &mut dynamic_ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &dynamic_curation_json);

    let mut static_curation_json = parse(
        r#"
        {
          "id": "b-static",
          "rule": {
              "query": "shoes",
              "match": "exact"
          },
          "filter_by": "category:=footwear"
        }
    "#,
    );

    let mut static_ov = curation_t::default();
    parse_op = curation_t::parse(&static_curation_json, "b-static", &mut static_ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &static_curation_json);

    let mut res_op =
        search!(coll1, "shoes", ["title"], "brand:=nike && price:>0", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);
}

#[test]
fn CollectionLevelSymbolsGateFilterBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("price", field_types::FLOAT, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env
        .create_collection_with(
            "coll_sym",
            1,
            &fields,
            "points",
            vec![Arg::from((0).clone()), Arg::from(("").clone()), Arg::from((["-"]).clone())],
        )
        .get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("nonstick pan");
    doc1["price"] = json!(399.99);
    doc1["points"] = json!(30);
    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("nonstick spray");
    doc2["price"] = json!(20.00);
    doc2["points"] = json!(5);
    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "sym-rule",
       "rule": { "query": "non-stick", "match": "exact" },
       "remove_matched_tokens": false,
       "filter_by": "price:>55"
    }"#,
    );
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(
        coll1,
        "nonstick",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        ""
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    ov_manager.delete_curation_item("index", "sym-rule");
    env.drop_collection("coll_sym");
}

#[test]
fn FieldLevelSymbolsGateFilterBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_field_symbols_filter",
          "fields": [
              {"name": "title", "type": "string", "symbols_to_index": ["+"]},
              {"name": "category", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"c tutorial","category":"c"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"c++ tutorial","category":"cpp"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "exact-cpp",
          "rule": {
              "query": "c++",
              "match": "exact"
          },
          "remove_matched_tokens": false,
          "filter_by": "category:=cpp"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "exact-cpp", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "c", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(1, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1"]), ids);
}

#[test]
fn ExclusionOperatorDoesNotApplyFilterBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_exclusion_filter",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "brand", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"running shoes","brand":"nike"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"running shoes","brand":"adidas"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"nike running shoes","brand":"nike"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-nike",
          "rule": {
              "query": "nike",
              "match": "contains"
          },
          "filter_by": "brand:=nike"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-nike", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op =
        search!(coll1, "running shoes -nike", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);
}

#[test]
fn ChainedFilterRulesConsumeTokensInOrder() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_chained_filter_rules",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "category", "type": "string"},
              {"name": "brand", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"nike shoes","category":"shoes","brand":"adidas"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"running","category":"shoes","brand":"nike"}"#).ok());

    let mut shoes_curation_json = parse(
        r#"
        {
          "id": "a-shoes",
          "rule": {
              "query": "shoes",
              "match": "contains"
          },
          "filter_by": "category:=shoes",
          "stop_processing": false
        }
    "#,
    );

    let mut shoes_ov = curation_t::default();
    let mut parse_op = curation_t::parse(&shoes_curation_json, "a-shoes", &mut shoes_ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &shoes_curation_json);

    let mut nike_curation_json = parse(
        r#"
        {
          "id": "b-nike",
          "rule": {
              "query": "nike shoes",
              "match": "exact"
          },
          "filter_by": "brand:=nike"
        }
    "#,
    );

    let mut nike_ov = curation_t::default();
    parse_op = curation_t::parse(&nike_curation_json, "b-nike", &mut nike_ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &nike_curation_json);

    let mut res_op = search!(coll1, "nike shoes", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(1, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1"]), ids);
}

#[test]
fn FilterByAppliedWhenTriggerQueryHasStopword() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut stopwordsManager = env.stopwords_manager();
    stopwordsManager.init(store);

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("price", field_types::FLOAT, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_curation_sets(["index"]);

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Comfortable Shoes for men");
    doc1["price"] = json!(399.99);
    doc1["points"] = json!(30);
    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Cheap Shoes for men");
    doc2["price"] = json!(20.00);
    doc2["points"] = json!(5);
    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut sw = parse(r#"{"stopwords": ["for"], "locale": "en"}"#);
    assert!(stopwordsManager.upsert_stopword("sw_set", &sw).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut curation_json = parse(
        r#"{
       "id": "rule-1",
       "rule": { "query": "shoes for men", "match": "exact" },
       "remove_matched_tokens": false,
       "filter_by": "price:>55"
    }"#,
    );

    let mut curation_rule = curation_t::default();
    assert!(curation_t::parse(&curation_json, "rule-1", &mut curation_rule).ok());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut results = search!(
        coll1,
        "shoes for men",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "sw_set",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        ""
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "cheap",
        ["name"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "sw_set",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        ""
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    stopwordsManager.delete_stopword("sw_set");
    env.drop_collection("coll1");
}

#[test]
fn StopwordOnlyRuleDoesNotApplyFilterBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();
    let mut stopwordsManager = env.stopwords_manager();
    stopwordsManager.init(store);

    let mut schema = parse(
        r#"{
          "name": "products_stopword_only_rule",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "brand", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"Shoes for men","brand":"nike"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Shoes for men","brand":"adidas"}"#).ok());

    let mut sw = parse(r#"{"stopwords": ["for"], "locale": "en"}"#);
    assert!(stopwordsManager.upsert_stopword("sw_rule_set", &sw).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-for",
          "rule": {
              "query": "for",
              "match": "contains"
          },
          "filter_by": "brand:=nike"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-for", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(
        coll1,
        "shoes for men",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false,
        10000,
        4,
        7,
        fallback,
        4,
        [off],
        100,
        100,
        2,
        2,
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        30000,
        2,
        "sw_rule_set",
        EMPTY,
        EMPTY,
        "right_to_left",
        true,
        true,
        false,
        "",
        "",
        ""
    );
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);

    stopwordsManager.delete_stopword("sw_rule_set");
}

#[test]
fn ContainsRuleStemmedMatchAppliesFilterBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_stem_filter",
          "fields": [
              {"name": "title", "type": "string", "stem": false},
              {"name": "category_l2", "type": "string"},
              {"name": "target_demographic", "type": "string"},
              {"name": "gender", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"Pink Summer Top","category_l2":"tops","target_demographic":"Adult","gender":"female"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Pink Casual Top","category_l2":"tops","target_demographic":"Adult","gender":"female"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"Pink Kids Top","category_l2":"girls clothing","target_demographic":"Teen","gender":"female"}"#).ok());
    assert!(coll1.add(r#"{"id":"4","title":"Pink Blouse","category_l2":"tops","target_demographic":"Adult","gender":"female"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-tops",
          "rule": {
              "query": "tops",
              "match": "contains",
              "stem": true
          },
          "filter_curated_hits": true,
          "stop_processing": true,
          "filter_by": "category_l2:=`tops` && target_demographic:=`Adult` && gender:=`female`"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-tops", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "pink tops", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(3, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2", "4"]), ids);

    results.clear();
    res_op = search!(coll1, "pink top", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(3, results["found"].i());

    ids.clear();
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2", "4"]), ids);
}

#[test]
fn ContainsRuleDictionaryStemmedMatchAppliesFilterBy() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_dict_stem_filter",
          "fields": [
              {"name": "title", "type": "string", "stem": false},
              {"name": "category_l2", "type": "string"},
              {"name": "target_demographic", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back("{\"word\": \"people\", \"root\":\"person\"}");
    assert!(env.stemmer_manager().upsert_stemming_dictionary("people_set", &json_lines).ok());

    assert!(
        coll1.add(r#"{"id":"1","title":"People Person Tee","category_l2":"tops","target_demographic":"Adult"}"#).ok()
    );
    assert!(
        coll1
            .add(r#"{"id":"2","title":"Person People Hoodie","category_l2":"tops","target_demographic":"Adult"}"#)
            .ok()
    );
    assert!(coll1.add(r#"{"id":"3","title":"People Person Onesie","category_l2":"girls clothing","target_demographic":"Teen"}"#).ok());
    assert!(coll1.add(r#"{"id":"4","title":"Linen Shirt","category_l2":"tops","target_demographic":"Adult"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-people",
          "rule": {
              "query": "people",
              "match": "contains",
              "stem": true,
              "stemming_dictionary": "people_set"
          },
          "filter_curated_hits": true,
          "stop_processing": true,
          "filter_by": "category_l2:=`tops` && target_demographic:=`Adult`"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-people", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "people", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(3, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2", "4"]), ids);

    results.clear();
    res_op = search!(coll1, "person", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(3, results["found"].i());

    ids.clear();
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2", "4"]), ids);
}

#[test]
fn ExactStemRuleRemovesMatchedTokenInBothForms() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_stem_remove",
          "fields": [
              {"name": "title", "type": "string", "stem": false},
              {"name": "category_l2", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"Pink Blouse","category_l2":"tops"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Summer Top","category_l2":"tops"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"Kids Top","category_l2":"girls clothing"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "exact-tops",
          "rule": {
              "query": "tops",
              "match": "exact",
              "stem": true
          },
          "filter_by": "category_l2:=`tops`"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "exact-tops", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "tops", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);

    results.clear();
    res_op = search!(coll1, "top", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(2, results["found"].i());

    ids.clear();
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);
}

#[test]
fn DictionaryStemRuleOnStemmingFieldMatchesRootForm() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_dict_stem_field_root",
          "fields": [
              {"name": "title", "type": "string", "stem": true},
              {"name": "category_l2", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back("{\"word\": \"people\", \"root\":\"person\"}");
    assert!(env.stemmer_manager().upsert_stemming_dictionary("people_set", &json_lines).ok());

    assert!(coll1.add(r#"{"id":"1","title":"People Person Tee","category_l2":"adult"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Person People Hoodie","category_l2":"adult"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"People Person Onesie","category_l2":"kids"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "exact-people",
          "rule": {
              "query": "people",
              "match": "exact",
              "stem": true,
              "stemming_dictionary": "people_set"
          },
          "remove_matched_tokens": false,
          "filter_by": "category_l2:=`adult`"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "exact-people", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "person", ["title"], "", EMPTY, EMPTY, [0]);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());
    for hit in results["hits"].iter() {
        assert_ne!("3", hit["document"]["id"].s());
    }
}

#[test]
fn DictionaryStemRuleOnStemmingFieldRemovesMatchedToken() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_dict_stem_field_remove",
          "fields": [
              {"name": "title", "type": "string", "stem": true},
              {"name": "category_l2", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back("{\"word\": \"people\", \"root\":\"person\"}");
    assert!(env.stemmer_manager().upsert_stemming_dictionary("people_set", &json_lines).ok());

    assert!(coll1.add(r#"{"id":"1","title":"People Person Tee","category_l2":"adult"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Hoodie","category_l2":"adult"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"Person Onesie","category_l2":"kids"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "exact-people",
          "rule": {
              "query": "people",
              "match": "exact",
              "stem": true,
              "stemming_dictionary": "people_set"
          },
          "filter_by": "category_l2:=`adult`"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "exact-people", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "person", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);
}

#[test]
fn MultiWordStemRuleRemovesAllMatchedTokens() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_multi_word_stem",
          "fields": [
              {"name": "title", "type": "string", "stem": false},
              {"name": "category_l2", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"Pink Summer Top","category_l2":"tops"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Pink Casual Top","category_l2":"tops"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"Pink Kids Top","category_l2":"girls clothing"}"#).ok());
    assert!(coll1.add(r#"{"id":"4","title":"Linen Blouse","category_l2":"tops"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-pink-tops",
          "rule": {
              "query": "pink tops",
              "match": "contains",
              "stem": true
          },
          "filter_by": "category_l2:=`tops`"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-pink-tops", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "pink top", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(3, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2", "4"]), ids);
}

#[test]
fn NonStemRuleKeepsLiteralRemoval() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_non_stem_rule",
          "fields": [
              {"name": "title", "type": "string", "stem": false},
              {"name": "category_l2", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"Pink Summer Top","category_l2":"tops"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Pink Casual Top","category_l2":"tops"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"Pink Kids Top","category_l2":"girls clothing"}"#).ok());
    assert!(coll1.add(r#"{"id":"4","title":"Pink Blouse","category_l2":"tops"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-tops-literal",
          "rule": {
              "query": "tops",
              "match": "contains"
          },
          "filter_by": "category_l2:=`tops`"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-tops-literal", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "pink top", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(3, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2", "3"]), ids);

    results.clear();
    res_op = search!(coll1, "pink tops", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(3, results["found"].i());

    ids.clear();
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2", "4"]), ids);

    results.clear();
    res_op = search!(coll1, "pink tops top", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(2, results["found"].i());

    ids.clear();
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);
}

#[test]
fn StemRuleRemovesOnlyMatchedTokenNotStemCollisions() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_stem_collision",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "category", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"lab experiment","category":"tours"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"lab","category":"tours"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-experience",
          "rule": {
              "query": "experience",
              "match": "contains",
              "stem": true
          },
          "filter_by": "category:=tours"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-experience", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op =
        search!(coll1, "lab experiment experience", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(1, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1"]), ids);
}

#[test]
fn ReplaceQueryKeepsFilterByAndReplacement() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_replace_query_filter",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "category", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"Running Shoes","category":"footwear"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Trail Running Socks","category":"footwear"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"Running Shoes Kids","category":"kids"}"#).ok());
    assert!(coll1.add(r#"{"id":"4","title":"Running Shorts","category":"apparel"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "replace-shoes",
          "rule": {
              "query": "shoes",
              "match": "exact"
          },
          "replace_query": "running shoes",
          "filter_by": "category:=footwear"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "replace-shoes", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "shoes", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1"]), ids);
    assert_eq!(1, results["found"].i());
}

#[test]
fn ContainsRuleReplaceQueryKeepsReplacementVerbatim() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_contains_replace_query",
          "fields": [
              {"name": "title", "type": "string"},
              {"name": "category", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"Running Shoes","category":"footwear"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"Trail Running Socks","category":"footwear"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"Running Shoes Kids","category":"kids"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-replace-shoes",
          "rule": {
              "query": "shoes",
              "match": "contains"
          },
          "replace_query": "running shoes",
          "filter_by": "category:=footwear"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-replace-shoes", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "shoes", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(1, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1"]), ids);
}

#[test]
fn ReplaceQueryRuleMatchedOnlyInFilterPassRemovesTrigger() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let ov_manager = env.curation_manager();
    let manager = env.synonym_manager();
    let store = ();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut ov_manager = env.curation_manager();

    let mut schema = parse(
        r#"{
          "name": "products_replace_filter_pass_only",
          "fields": [
              {"name": "title", "type": "string", "stem": true},
              {"name": "category", "type": "string"}
          ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();
    coll1.set_curation_sets(["index"]);

    assert!(coll1.add(r#"{"id":"1","title":"red shoes","category":"footwear"}"#).ok());
    assert!(coll1.add(r#"{"id":"2","title":"red sandals","category":"footwear"}"#).ok());
    assert!(coll1.add(r#"{"id":"3","title":"boots","category":"footwear"}"#).ok());

    let mut curation_json = parse(
        r#"
        {
          "id": "contains-shoe",
          "rule": {
              "query": "shoe",
              "match": "contains"
          },
          "replace_query": "boots",
          "filter_by": "category:=footwear"
        }
    "#,
    );

    let mut ov = curation_t::default();
    let mut parse_op = curation_t::parse(&curation_json, "contains-shoe", &mut ov);
    assert!(parse_op.ok(), "{}", parse_op.error());
    ov_manager.upsert_curation_item("index", &curation_json);

    let mut res_op = search!(coll1, "red shoes", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(2, results["found"].i());

    let mut ids: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        ids.push_back(hit["document"]["id"].s());
    }
    ids.sort();
    assert_eq!(strs(&["1", "2"]), ids);
}
