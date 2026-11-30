//! v31 `test/collection_specific_test.cpp`, ported (see `src/lib.rs`).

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

use std::collections::BTreeMap;
use ts_v31_tests::*;

/// `CollectionSpecificTest::setupPhraseFilterCollection`: `phrase_filter`, 12 "in stock item<i>" documents.
fn setupPhraseFilterCollection(env: &Env) {
    let op = env.create_collection_json(parse(
        r#"{"name": "phrase_filter", "fields": [{"name": "title", "type": "string"}, {"name": "category", "type": "string", "facet": true}]}"#,
    ));
    assert!(op.ok(), "{}", op.error());
    let collection = op.get();
    for i in 0..12 {
        let doc = json!({"id": i.to_string(), "title": format!("in stock item{i}"), "category": if i % 2 == 0 { "kitchen" } else { "garden" }});
        assert!(collection.add(doc.dump()).ok());
    }
}

/// `CollectionSpecificTest::searchPhraseWithEmptyFilter`: a phrase search whose filter matches nothing.
fn searchPhraseWithEmptyFilter(env: &Env, mut p: BTreeMap<String, String>) -> Value {
    for (k, v) in [
        ("collection", "phrase_filter"),
        ("query_by", "title"),
        ("q", "\"in stock\""),
        ("filter_by", "category:=nothing"),
    ] {
        p.entry(k.to_string()).or_insert_with(|| v.to_string());
    }
    let r = env.do_search(&p, &json!({}));
    assert!(r.ok(), "{}", r.error());
    r.get()
}

/// `CollectionSpecificTest::setupInfixFilterCollection`: `infix_filter`, 12 "restocked<i>" documents.
fn setupInfixFilterCollection(env: &Env) {
    let op = env.create_collection_json(parse(
        r#"{"name": "infix_filter", "fields": [{"name": "title", "type": "string", "infix": true}, {"name": "category", "type": "string", "facet": true}]}"#,
    ));
    assert!(op.ok(), "{}", op.error());
    let collection = op.get();
    for i in 0..12 {
        let doc = json!({"id": i.to_string(), "title": format!("restocked{i}"), "category": if i % 2 == 0 { "kitchen" } else { "garden" }});
        assert!(collection.add(doc.dump()).ok());
    }
}

/// `CollectionSpecificTest::searchInfix`: `q=stock` with `infix: always`.
fn searchInfix(env: &Env, mut p: BTreeMap<String, String>) -> Value {
    for (k, v) in [("collection", "infix_filter"), ("query_by", "title"), ("q", "stock"), ("infix", "always")] {
        p.entry(k.to_string()).or_insert_with(|| v.to_string());
    }
    let r = env.do_search(&p, &json!({}));
    assert!(r.ok(), "{}", r.error());
    r.get()
}

/// The phrase tests' search: `params` (with `q`) through `do_search`, the response (an empty object when it fails).
fn phrase_search(env: &Env, params: &BTreeMap<String, String>) -> Value {
    let r = env.do_search(params, &json!({}));
    assert!(r.ok(), "{}", r.error());
    if r.ok() { r.get() } else { json!({}) }
}

/// Each hit's `text_match` by document id.
fn phrase_scores(response: &Value) -> BTreeMap<String, i64> {
    response["hits"].iter().into_iter().map(|hit| (hit["document"]["id"].s(), hit["text_match"].i())).collect()
}
#[test]
fn SearchTextWithHyphen() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("open-access-may-become-mandatory-for-nih-funded-research");
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "open-access-may-become-mandatory-for-nih-funded-research",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [true],
        5
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    env.drop_collection("coll1");
}

#[test]
fn ExplicitHighlightFieldsConfig() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // Allow highlighting independent of query_by fields
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("author", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("The quick brown fox was too fast.");
    doc["description"] = json!("A story about a brown fox who was fast.");
    doc["author"] = json!("David Pernell");
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "brown fox pernell",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        [1],
        10000,
        true,
        false,
        true,
        "description,author"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());

    assert_eq!("description", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!(
        "A story about a <mark>brown</mark> <mark>fox</mark> who was fast.",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    assert_eq!("author", results["hits"][0]["highlights"][1]["field"].s());
    assert_eq!("David <mark>Pernell</mark>", results["hits"][0]["highlights"][1]["snippet"].s());

    // excluded fields are NOT respected if explicit highlight fields are provided

    results = search!(
        coll1,
        "brown fox pernell",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        ["description"],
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
        [1],
        10000,
        true,
        false,
        true,
        "description,author"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());
    assert!(!results["hits"][0]["document"].contains("description"));

    assert_eq!("description", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("author", results["hits"][0]["highlights"][1]["field"].s());

    // query_by not matching field selected for highlighting

    results = search!(
        coll1,
        "fox",
        ["title", "author"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        ["description"],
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
        [1, 1],
        10000,
        true,
        false,
        true,
        "description"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("description", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!(
        "A story about a brown <mark>fox</mark> who was fast.",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );
    assert!(!results["hits"][0]["highlights"][0].contains("value"));

    // query_by not matching field selected for full highlighting

    results = search!(
        coll1,
        "fox",
        ["title", "author"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        ["description"],
        10,
        "",
        30,
        4,
        "description",
        1,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1],
        10000,
        true,
        false,
        true,
        "description"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());

    assert_eq!("description", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!(
        "A story about a brown <mark>fox</mark> who was fast.",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );
    assert!(results["hits"][0]["highlights"][0].contains("value"));
    assert_eq!(
        "A story about a brown <mark>fox</mark> who was fast.",
        results["hits"][0]["highlights"][0]["value"].s()
    );

    // wildcard query with search field names

    results = search!(
        coll1,
        "*",
        ["title", "author"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        ["description"],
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
        [1, 1],
        10000,
        true,
        false,
        true,
        "description,author"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());

    // wildcard query without search field names

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        ["description"],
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
        [1, 1],
        10000,
        true,
        false,
        true,
        "description,author"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());

    // highlight field that does not exist

    results = search!(
        coll1,
        "brown fox pernell",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        [1],
        10000,
        true,
        false,
        true,
        "not-found"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());

    env.drop_collection("coll1");
}

#[test]
fn ExactSingleFieldMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Fast Electric Charger");
    doc1["description"] = json!("A product you should buy.");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Omega Chargex");
    doc2["description"] = json!("Chargex is a great product.");
    doc2["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "charger",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        10
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["typo_prefix_score"]);
    assert_eq!(2, results["hits"][1]["text_match_info"]["typo_prefix_score"]);

    // with typo_tokens_threshold = 1, only exact token match is fetched
    results = search!(
        coll1,
        "charger",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        1
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["typo_prefix_score"]);

    env.drop_collection("coll1");
}

#[test]
fn CheckProgressiveTypoSearching() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    // two records, one with single typo and the other with 2 typos
    // only the single typo record is returned with typo_tokens_threshold of 1

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Fast Conveniant Charger");
    doc1["description"] = json!("A product you should buy.");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Omega");
    doc2["description"] = json!("Conxeniant product.");
    doc2["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "convenient",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        1
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(2, results["hits"][0]["text_match_info"]["typo_prefix_score"]);

    // with typo_tokens_threshold = 10, both matches are fetched
    results = search!(
        coll1,
        "convenient",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        10
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!(2, results["hits"][0]["text_match_info"]["typo_prefix_score"]);
    assert_eq!(4, results["hits"][1]["text_match_info"]["typo_prefix_score"]);

    env.drop_collection("coll1");
}

#[test]
fn OrderMultiFieldFuzzyMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Moto Insta Charge");
    doc1["description"] = json!("Share information with this device.");
    doc1["points"] = json!(50);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Portable USB Store");
    doc2["description"] = json!("Use it to charge your phone.");
    doc2["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "charger",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // use weights to push title matching ahead

    results = search!(
        coll1,
        "charger",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [2, 1]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn TypoBeforeDropTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Josh Wexler");
    doc1["points"] = json!(500);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Josh Lipson");
    doc2["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(coll1, "Josh Lixson", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "Josh Lixson",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DropTokensValueWhenTokensAreSplit() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Blue Ray");
    doc1["points"] = json!(500);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(coll1, "blueray", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);

    env.drop_collection("coll1");
}

#[test]
fn FieldWeighting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("The Quick Brown Fox");
    doc1["description"] = json!("Share information with this device.");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Random Title");
    doc2["description"] = json!("The Quick Brown Fox");
    doc2["points"] = json!(50);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "brown fox",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 4]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldArrayRepeatingTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("attrs", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("E182-72/4");
    doc1["description"] = json!("Nexsan Technologies 18 SAN Array - 18 x HDD Supported - 18 x HDD Installed");
    doc1["attrs"] = json!(json!(["Hard Drives Supported > 18", "Hard Drives Installed > 18", "SSD Supported > 18"]));
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("RV345-K9-NA");
    doc2["description"] = json!("Cisco RV345P Router - 18 Ports");
    doc2["attrs"] = json!(json!(["Number of Ports > 18", "Product Type > Router"]));
    doc2["points"] = json!(50);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "rv345 cisco 18",
        ["title", "description", "attrs"],
        "",
        EMPTY,
        EMPTY,
        [1],
        10,
        1,
        FREQUENCY,
        [true, true, true]
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn ExactMatchOnPrefix() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Yeshivah Gedolah High School");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("GED");
    doc2["points"] = json!(50);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "ged",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        5,
        "",
        1
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn TypoPrefixSearchWithoutPrefixEnabled() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Cisco SG25026HP Gigabit Smart Switch");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "SG25026H",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        5,
        "",
        1
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn PrefixWithTypos() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("PRÍNCIPE - Restaurante e Snack Bar");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(coll1, "maria", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, "maria", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn PrefixVsExactMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Equivalent Ratios"]),
        strs(&["Simplifying Ratios 1"]),
        strs(&["Rational and Irrational Numbers"]),
        strs(&["Simplifying Ratios 2"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "ration",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [1],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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

    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());

    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("3", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
    assert_eq!("0", results["hits"][3]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn PrefixWithTypos2() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Av. Mal. Humberto Delgado 206, 4760-012 Vila Nova de Famalicão, Portugal");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(coll1, "maria", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, "maria", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn ImportDocumentWithIntegerID() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!(100);
    doc1["title"] = json!("East India House on Wednesday evening");
    doc1["points"] = json!(100);

    let mut add_op = coll1.add(doc1.dump());
    assert!(!add_op.ok());
    assert_eq!("Document's `id` field should be a string.", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn CreateManyCollectionsAndDeleteOneOfThem() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    for i in 0..=10 {
        let mut coll_name = (format!("{}{}", "coll", (i).to_string())).to_string();
        env.drop_collection(&coll_name);
        assert!(env.create_collection(&coll_name, 1, &fields, "points").ok());
    }

    let mut coll1 = env.get_collection("coll1").unwrap();
    let mut coll10 = env.get_collection("coll10").unwrap();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("The quick brown fox was too fast.");
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());
    assert!(coll10.add(doc.dump()).ok());

    env.drop_collection("coll1");

    // Record with id "0" should exist in coll10
    assert!(coll10.get("0").ok());

    for i in 0..=10 {
        let mut coll_name = (format!("{}{}", "coll", (i).to_string())).to_string();
        env.drop_collection(&coll_name);
    }
}

#[test]
fn DeleteOverridesOnDiskDuringCollDropAndSynonymsShouldBeSaved() {
    let env = Env::new();
    // The fixture's sets (`setupCollection`).
    env.synonym_manager().add_synonym_index("index", env.synonym_index("index"));
    env.curation_manager().add_curation_index("index", env.curation_index("index"));
    let fields = vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];
    for i in 0..=10 {
        let coll_name = format!("coll{i}");
        env.drop_collection(&coll_name);
        assert!(env.create_collection(&coll_name, 1, &fields, "points").ok());
    }

    let mut curation_json = json!({"id": "exclude-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});
    curation_json["excludes"] = json!([{"id": "4"}, {"id": "11"}]);
    let mut curation = curation_t::default();
    curation_t::parse(&curation_json, "", &mut curation);
    env.curation_manager().upsert_curation_item("index", &curation_json);

    // add synonym
    env.synonym_manager()
        .upsert_synonym_item("index", json!({"id": "ipod-synonyms", "synonyms": ["ipod", "i pod", "pod"]}));

    env.drop_collection("coll1");

    // curations should have been deleted from the store (`CurationIndex::OLD_COLLECTION_OVERRIDE_PREFIX`)
    let mut stored_values: Vec<String> = Vec::new();
    env.store_scan_fill("$CO", &mut stored_values);
    assert!(stored_values.is_empty());

    // synonyms should not be deleted from the store (`SynonymIndex::COLLECTION_SYNONYM_PREFIX`)
    env.store_scan_fill("$NCY", &mut stored_values);
    assert!(!stored_values.is_empty());

    let get_op = env.synonym_manager().get_synonym_index("index");
    assert!(get_op.ok());
    assert_eq!(1, get_op.get().list(0, 0).unwrap().len());
}

#[test]
fn SingleCharMatchFullFieldHighlight() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Which of the following is a probable sign of infection?");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "a 3-month",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "title",
        1
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    assert_eq!(
        "Which of the following is <mark>a</mark> probable sign of infection?",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    assert_eq!(
        "Which of the following is <mark>a</mark> probable sign of infection?",
        results["hits"][0]["highlights"][0]["value"].s()
    );

    env.drop_collection("coll1");
}

#[test]
fn TokensSpreadAcrossFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Foo bar baz");
    doc1["description"] = json!("Share information with this device.");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Foo Random");
    doc2["description"] = json!("The Bar Fox");
    doc2["points"] = json!(250);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "foo bar",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false, false],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [4, 1]
    )
    .get();

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn GuardAgainstIdFieldInSchema() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // The "id" field, if defined in the schema should be ignored

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("id", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut schema = json!({});
    schema["name"] = json!("books");
    schema["fields"] = json!(json!([]));
    cxx_at(&mut schema["fields"], 0)["name"] = json!("title");
    cxx_at(&mut schema["fields"], 0)["type"] = json!("string");
    cxx_at(&mut schema["fields"], 1)["name"] = json!("id");
    cxx_at(&mut schema["fields"], 1)["type"] = json!("string");
    cxx_at(&mut schema["fields"], 2)["name"] = json!("points");
    cxx_at(&mut schema["fields"], 2)["type"] = json!("int32");

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    assert_eq!(0, coll1.get_schema().count("id"));

    env.drop_collection("coll1");
}

#[test]
fn HandleBadCharactersInStringGracefully() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    let mut doc_str = ("不推荐。\",\"price\":10.12,\"ratings\":5}").to_string();

    let mut add_op = coll1.add(&doc_str);
    assert!(!add_op.ok());

    env.drop_collection("coll1");
}

#[test]
fn HighlightSecondaryFieldWithPrefixMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Functions and Equations");
    doc1["description"] = json!("Use a function to solve an equation.");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Function of effort");
    doc2["description"] = json!("Learn all about it.");
    doc2["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "function",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    assert_eq!(2 as usize, results["hits"][1]["highlights"].size());

    assert_eq!("<mark>Function</mark>s and Equations", results["hits"][1]["highlights"][0]["snippet"].s());

    assert_eq!("Use a <mark>function</mark> to solve an equation.", results["hits"][1]["highlights"][1]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn HighlightWithDropTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("description", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["description"] = json!(
        "HPE Aruba AP-575 802.11ax Wireless Access Point - TAA Compliant - 2.40 GHz, 5 GHz - MIMO Technology - 1 x Network (RJ-45) - Gigabit Ethernet - Bluetooth 5"
    );
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "HPE Aruba AP-575 Technology Gigabit Bluetooth 5",
        ["description"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "description",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>"
    )
    .get();

    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    assert_eq!(
        "<mark>HPE</mark> <mark>Aruba</mark> <mark>AP-575</mark> 802.11ax Wireless Access Point - TAA Compliant - 2.40 GHz, <mark>5</mark> GHz - MIMO <mark>Technology</mark> - 1 x Network (RJ-45) - <mark>Gigabit</mark> Ethernet - <mark>Bluetooth</mark> <mark>5</mark>",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    env.drop_collection("coll1");
}

#[test]
fn HighlightLongFieldWithDropTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("description", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["description"] = json!(
        "Tripp Lite USB C to VGA Multiport Video Adapter Converter w/ USB-A Hub, USB-C PD Charging Port & Gigabit Ethernet Port, Thunderbolt 3 Compatible, USB Type C to VGA, USB-C, USB Type-C - for Notebook/Tablet PC - 2 x USB Ports - 2 x USB 3.0 - Network (RJ-45) - VGA - Wired"
    );
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "wired charging gigabit port",
        ["description"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "description",
        1,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>"
    )
    .get();

    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    assert_eq!(
        "Tripp Lite USB C to VGA Multiport Video Adapter Converter w/ USB-A Hub, USB-C PD <mark>Charging</mark> <mark>Port</mark> & <mark>Gigabit</mark> Ethernet <mark>Port</mark>, Thunderbolt 3 Compatible, USB Type C to VGA, USB-C, USB Type-C - for Notebook/Tablet PC - 2 x USB <mark>Port</mark>s - 2 x USB 3.0 - Network (RJ-45) - VGA - <mark>Wired</mark>",
        results["hits"][0]["highlights"][0]["value"].s()
    );

    env.drop_collection("coll1");
}

#[test]
fn HighlightWithTypoTokensAndPrefixSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("username", field_types::STRING, false),
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["username"] = json!("Pandaabear");
    doc1["name"] = json!("Panda's Basement");
    doc1["tags"] = json!(json!(["Foobar", "Panda's Basement"]));
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["username"] = json!("Pandaabear");
    doc2["name"] = json!("Pandaabear Basic");
    doc2["tags"] = json!(json!(["Pandaabear Basic"]));
    doc2["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "pandaabear bas",
        ["username", "name"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        1,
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
        "</mark>"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());

    assert_eq!("<mark>Pandaabear</mark> <mark>Bas</mark>ic", results["hits"][0]["highlights"][0]["snippet"].s());

    assert_eq!("<mark>Pandaabear</mark>", results["hits"][0]["highlights"][1]["snippet"].s());

    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!(2 as usize, results["hits"][1]["highlights"].size());

    assert_eq!("<mark>Pandaabear</mark>", results["hits"][1]["highlights"][0]["snippet"].s());
    assert_eq!("Panda's <mark>Bas</mark>ement", results["hits"][1]["highlights"][1]["snippet"].s());

    results = search!(
        coll1,
        "pandaabear bas",
        ["username", "name"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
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
        "</mark>"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("<mark>Pandaabear</mark> <mark>Bas</mark>ic", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("<mark>Pandaabear</mark>", results["hits"][0]["highlights"][1]["snippet"].s());

    assert_eq!(2 as usize, results["hits"][1]["highlights"].size());
    assert_eq!("<mark>Pandaabear</mark>", results["hits"][1]["highlights"][0]["snippet"].s());
    assert_eq!("Panda's <mark>Bas</mark>ement", results["hits"][1]["highlights"][1]["snippet"].s());

    results = search!(
        coll1,
        "pandaabear bas",
        ["username", "tags"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        1,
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
        "</mark>"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("<mark>Pandaabear</mark> <mark>Bas</mark>ic", results["hits"][0]["highlights"][0]["snippets"][0].s());
    assert_eq!("<mark>Pandaabear</mark>", results["hits"][0]["highlights"][1]["snippet"].s());

    assert_eq!(2 as usize, results["hits"][1]["highlights"].size());
    assert_eq!("<mark>Pandaabear</mark>", results["hits"][1]["highlights"][0]["snippet"].s());
    assert_eq!("Panda's <mark>Bas</mark>ement", results["hits"][1]["highlights"][1]["snippets"][0].s());

    env.drop_collection("coll1");
}

#[test]
fn PrefixSearchOnlyOnLastToken() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("concat", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["concat"] = json!(
        "SPZ005 SPACEPOLE Spz005 Space Pole Updated!!! Accessories Stands & Equipment Cabinets POS Terminal Stand Spacepole 0 SPZ005"
    );
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "spz space",
        ["concat"],
        "",
        EMPTY,
        EMPTY,
        [1],
        10,
        1,
        FREQUENCY,
        [true],
        0,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "concat",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>"
    )
    .get();

    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());

    env.drop_collection("coll1");
}

#[test]
fn TokenStartingWithSameLetterAsPrevToken() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("John Jack");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("John Williams");
    doc2["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "john j",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn CrossFieldMatchingExactMatchOnSingleField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("John");
    doc1["description"] = json!("Vegetable Farmer");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("John");
    doc2["description"] = json!("Organic Vegetable Farmer");
    doc2["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "john vegetable farmer",
        ["name", "description"],
        "",
        EMPTY,
        EMPTY,
        [0, 0],
        10,
        1,
        FREQUENCY,
        [true, true],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!(0, results["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    results = search!(
        coll1,
        "john vegatable farmer",
        ["name", "description"],
        "",
        EMPTY,
        EMPTY,
        [1, 1],
        10,
        1,
        FREQUENCY,
        [true, true],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!(0, results["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    env.drop_collection("coll1");
}

#[test]
fn HighlightEmptyArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("John");
    doc1["tags"] = json!([]);
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "john",
        ["name", "tags"],
        "",
        EMPTY,
        EMPTY,
        [0, 0],
        10,
        1,
        FREQUENCY,
        [true, true],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("name", results["hits"][0]["highlights"][0]["field"]);

    env.drop_collection("coll1");
}

#[test]
fn CustomSeparators() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "points",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((["-"]).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("alpha-beta-gamma-omega-zeta");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "gamma",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("name", results["hits"][0]["highlights"][0]["field"]);
    assert_eq!("alpha-beta-<mark>gamma</mark>-omega-zeta", results["hits"][0]["highlights"][0]["snippet"]);

    results = search!(
        coll1,
        "gamma-omega",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("name", results["hits"][0]["highlights"][0]["field"]);
    assert_eq!(
        "alpha-beta-<mark>gamma</mark>-<mark>omega</mark>-zeta",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    // ensure that symbols are validated

    let mut coll_def = json!({});
    coll_def["fields"] = json!(json!([{"name": "foo", "type": "string", "facet": false}]));
    coll_def["name"] = json!("foo");
    coll_def["token_separators"] = json!(json!(["foo"]));

    let mut coll_op = env.create_collection_json(coll_def.clone());

    assert!(!coll_op.ok());
    assert_eq!("`token_separators` should be an array of character symbols.", coll_op.error());

    coll_def["token_separators"] = json!("f");
    coll_op = env.create_collection_json(coll_def.clone());

    assert!(!coll_op.ok());
    assert_eq!("`token_separators` should be an array of character symbols.", coll_op.error());

    coll_def["token_separators"] = json!(123);
    coll_op = env.create_collection_json(coll_def.clone());

    assert!(!coll_op.ok());
    assert_eq!("`token_separators` should be an array of character symbols.", coll_op.error());

    env.drop_collection("coll1");
}

#[test]
fn CustomSymbolsForIndexing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "points",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((["+"]).clone()),
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut coll_summary = coll1.get_summary_json();
    assert_eq!(1 as usize, coll_summary["symbols_to_index"].size());
    assert_eq!(0 as usize, coll_summary["token_separators"].size());

    assert_eq!("+", coll_summary["symbols_to_index"][0].s());

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Yes, C++ is great!");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Yes, C is great!");
    doc2["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "c++",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("name", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("Yes, <mark>C++</mark> is great!", results["hits"][0]["highlights"][0]["snippet"].s());

    // without custom symbols, + should not be indexed, so the "C" record will show up first

    let mut coll2 = env
        .create_collection_with("coll2", 1, &fields, "points", vec![Arg::from((0).clone()), Arg::from(("").clone())])
        .get();

    assert!(coll2.add(doc1.dump()).ok());
    assert!(coll2.add(doc2.dump()).ok());

    results = search!(
        coll2,
        "c++",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // ensure that symbols are validated

    let mut coll_def = json!({});
    coll_def["fields"] = json!(json!([{"name": "foo", "type": "string", "facet": false}]));
    coll_def["name"] = json!("foo");
    coll_def["symbols_to_index"] = json!(json!(["foo"]));

    let mut coll_op = env.create_collection_json(coll_def.clone());

    assert!(!coll_op.ok());
    assert_eq!("`symbols_to_index` should be an array of character symbols.", coll_op.error());

    coll_def["symbols_to_index"] = json!("f");
    coll_op = env.create_collection_json(coll_def.clone());

    assert!(!coll_op.ok());
    assert_eq!("`symbols_to_index` should be an array of character symbols.", coll_op.error());

    coll_def["symbols_to_index"] = json!(123);
    coll_op = env.create_collection_json(coll_def.clone());

    assert!(!coll_op.ok());
    assert_eq!("`symbols_to_index` should be an array of character symbols.", coll_op.error());

    env.drop_collection("coll1");
}

#[test]
fn CustomSeparatorsHandleQueryVariations() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "points",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((["-", ".", "*", "&", "/"]).clone()),
            ],
        )
        .get();

    let mut coll_summary = coll1.get_summary_json();
    assert_eq!(0 as usize, coll_summary["symbols_to_index"].size());
    assert_eq!(5 as usize, coll_summary["token_separators"].size());

    assert_eq!("-", coll_summary["token_separators"][0].s());
    assert_eq!(".", coll_summary["token_separators"][1].s());
    assert_eq!("*", coll_summary["token_separators"][2].s());
    assert_eq!("&", coll_summary["token_separators"][3].s());
    assert_eq!("/", coll_summary["token_separators"][4].s());

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("1&1 Internet Limited");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("bofrost*dienstl");
    doc2["points"] = json!(100);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("just...grilled");
    doc3["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut results = search!(
        coll1,
        "bofrost*dienstl",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>bofrost</mark>*<mark>dienstl</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    results = search!(
        coll1,
        "bofrost * dienstl",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>bofrost</mark>*<mark>dienstl</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    results = search!(
        coll1,
        "bofrost dienstl",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>bofrost</mark>*<mark>dienstl</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    results = search!(
        coll1,
        "1&1",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>1</mark>&<mark>1</mark> Internet Limited", results["hits"][0]["highlights"][0]["snippet"].s());

    results = search!(
        coll1,
        "1 & 1",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>1</mark>&<mark>1</mark> Internet Limited", results["hits"][0]["highlights"][0]["snippet"].s());

    results = search!(
        coll1,
        "just grilled",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>just</mark>...<mark>grilled</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn TypoCorrectionWithFaceting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("brand", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "points",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Salt");
    doc1["brand"] = json!("Salpices");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Turmeric");
    doc2["brand"] = json!("Salpices");
    doc2["points"] = json!(100);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Turmeric");
    doc3["brand"] = json!("Salpices");
    doc3["points"] = json!(100);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["name"] = json!("Tomato");
    doc4["brand"] = json!("Saltato");
    doc4["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());

    let mut results = search!(
        coll1,
        "salt",
        ["name", "brand"],
        "",
        ["brand"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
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
        true
    )
    .get();

    assert_eq!(3, results["facet_counts"][0]["counts"][0]["count"].i());

    results = search!(
        coll1,
        "salt",
        ["name", "brand"],
        "brand: Salpices",
        ["brand"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        true
    )
    .get();

    assert_eq!(3, results["facet_counts"][0]["counts"][0]["count"].i());

    // without exhaustive search, count be just 1 for non-filtered query

    results = search!(
        coll1,
        "salt",
        ["name", "brand"],
        "",
        ["brand"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        1,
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
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        false
    )
    .get();

    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldVerbatimMatchesShouldBeWeighted() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // 2 exact matches on low weighted fields should not overpower a single exact match on high weighted field
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, false),
        field!("label", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Amazing Twin");
    doc1["category"] = json!("kids");
    doc1["label"] = json!("kids");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Kids");
    doc2["category"] = json!("children");
    doc2["label"] = json!("children");
    doc2["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "kids",
        ["name", "category", "label"],
        "",
        EMPTY,
        EMPTY,
        [0, 0, 0],
        10,
        1,
        FREQUENCY,
        [false, false, false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [6, 1, 1]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn ZeroWeightedField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Energy Kids");
    doc1["category"] = json!("kids");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Amazing Twin");
    doc2["category"] = json!("kids");
    doc2["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "kids",
        ["category", "name"],
        "",
        EMPTY,
        EMPTY,
        [0, 0],
        10,
        1,
        FREQUENCY,
        [false, false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 0]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn ImportDocumentWithRepeatingIDInTheSameBatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Levis");
    doc1["points"] = json!(3);

    let mut doc2 = json!({});
    doc2["id"] = json!("0");
    doc2["name"] = json!("Amazing from Levis");
    doc2["points"] = json!(5);

    let mut import_records: Vec<String> = vec![];
    import_records.push_back(doc1.dump());
    import_records.push_back(doc2.dump());

    let mut document = json!({});
    let mut import_response = coll1.add_many(&mut import_records, &mut document, vec![]);

    assert!(!import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    assert!(parse(&import_records[0])["success"].b());
    assert!(!parse(&import_records[1])["success"].b());
    assert_eq!("A document with id 0 already exists.", parse(&import_records[1])["error"].s());

    let mut results = search!(
        coll1,
        "levis",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [0],
        1000,
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("Levis", results["hits"][0]["document"]["name"].s());

    // should allow updates though
    import_records.clear();
    import_records.push_back(doc1.dump());
    import_records.push_back(doc2.dump());
    import_response =
        coll1.add_many(&mut import_records, &mut document, vec![Arg::from((index_operation_t::UPDATE).clone())]);

    assert!(import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    // should allow upserts also
    import_records.clear();
    import_records.push_back(doc1.dump());
    import_records.push_back(doc2.dump());
    import_response =
        coll1.add_many(&mut import_records, &mut document, vec![Arg::from((index_operation_t::UPSERT).clone())]);

    assert!(import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    // repeated ID is NOT rejected if the first ID is not indexed due to some error
    import_records.clear();
    doc1.erase("name");
    doc1["id"] = json!("100");
    doc2["id"] = json!("100");

    import_records.push_back(doc1.dump());
    import_records.push_back(doc2.dump());

    import_response = coll1.add_many(&mut import_records, &mut document, vec![]);

    assert!(!import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    assert!(!parse(&import_records[0])["success"].b());
    assert_eq!(
        "Field `name` has been declared in the schema, but is not found in the document.",
        parse(&import_records[0])["error"].s()
    );

    assert!(parse(&import_records[1])["success"].b());

    env.drop_collection("coll1");
}

#[test]
fn UpdateOfTwoDocsWithSameIdWithinSameBatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("last_chance", field_types::BOOL, false, true), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    // second update should reflect the result of first update
    let mut updates: Vec<String> = strs(&[r#"{"id": "0", "last_chance": false}"#, r#"{"id": "0", "points": 200}"#]);

    let mut update_doc = json!({});
    let mut import_response = coll1.add_many(&mut updates, &mut update_doc, vec![Arg::from((UPDATE).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    env.drop_collection("coll1");
}

#[test]
fn UpsertOfTwoDocsWithSameIdWithinSameBatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("last_chance", field_types::BOOL, false, true), field!("points", field_types::INT32, false, true)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    // first upsert removes both fields, so second upsert should only insert "points"
    let mut upserts: Vec<String> = strs(&[r#"{"id": "0", "last_chance": true}"#, r#"{"id": "0", "points": 200}"#]);

    let mut update_doc = json!({});
    let mut import_response = coll1.add_many(&mut upserts, &mut update_doc, vec![Arg::from((UPSERT).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert!(results["hits"][0]["document"].contains("points"));
    assert!(!results["hits"][0]["document"].contains("last_chance"));
    assert_eq!(200, results["hits"][0]["document"]["points"].i());

    assert_eq!(1 as usize, coll1._get_index()._get_numerical_index()["points"].size());
    assert_eq!(0 as usize, coll1._get_index()._get_numerical_index()["last_chance"].size());

    // update without doc id

    upserts = strs(&[r#"{"last_chance": true}"#]);

    import_response = coll1.add_many(&mut upserts, &mut update_doc, vec![Arg::from((UPDATE).clone())]);
    assert!(!import_response["success"].b());
    assert_eq!(0, import_response["num_imported"].i());

    env.drop_collection("coll1");
}

#[test]
fn UpdateUpsertOfDocWithMissingFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("last_chance", field_types::BOOL, false, true), field!("points", field_types::INT32, false, true)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["last_chance"] = json!(true);
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    // upsert doc with missing fields: should be removed from index
    let mut upserts: Vec<String> = strs(&[r#"{"id": "0"}"#]);

    let mut update_doc = json!({});
    let mut import_response = coll1.add_many(&mut upserts, &mut update_doc, vec![Arg::from((UPSERT).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(1 as usize, results["hits"][0]["document"].size());

    assert_eq!(0 as usize, coll1._get_index()._get_numerical_index()["points"].size());
    assert_eq!(0 as usize, coll1._get_index()._get_numerical_index()["last_chance"].size());

    // put the original doc back
    assert!(coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());

    // update doc with missing fields: existing fields should NOT be removed

    upserts = strs(&[r#"{"id": "0"}"#]);

    import_response = coll1.add_many(&mut upserts, &mut update_doc, vec![Arg::from((UPDATE).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());

    assert_eq!(1 as usize, coll1._get_index()._get_numerical_index()["points"].size());
    assert_eq!(1 as usize, coll1._get_index()._get_numerical_index()["last_chance"].size());

    env.drop_collection("coll1");
}

#[test]
fn FacetParallelizationVerification() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("category", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    // choose a number that's not a multiple of 4

    for i in 0..18 {
        let mut doc1 = json!({});
        doc1["id"] = json!((i).to_string());
        doc1["name"] = json!("Levis");
        doc1["category"] = json!("jeans");
        doc1["points"] = json!(3);

        assert!(coll1.add(doc1.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "levis",
        ["name"],
        "",
        ["category"],
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [0],
        1000,
        true
    )
    .get();

    assert_eq!("category", results["facet_counts"][0]["field_name"].s());
    assert_eq!(18, results["facet_counts"][0]["counts"][0]["count"]);

    env.drop_collection("coll1");
}

#[test]
fn VerbatimMatchShouldConsiderTokensMatchedAcrossAllFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // dropped tokens on a single field cannot be deemed as verbatim match

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("brand", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Hamburger");
    doc1["brand"] = json!("Burger King");
    doc1["points"] = json!(10);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Hamburger Bun");
    doc2["brand"] = json!("Trader Joe’s");
    doc2["points"] = json!(5);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "hamburger trader",
        ["name", "brand"],
        "",
        EMPTY,
        EMPTY,
        [0, 0],
        10,
        1,
        FREQUENCY,
        [false, false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1],
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Potato Wedges");
    doc3["brand"] = json!("McDonalds");
    doc3["points"] = json!(10);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["name"] = json!("Hot Potato Wedges");
    doc4["brand"] = json!("KFC Inc.");
    doc4["points"] = json!(5);

    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());

    results = search!(
        coll1,
        "potato wedges kfc",
        ["name", "brand"],
        "",
        EMPTY,
        EMPTY,
        [0, 0],
        10,
        1,
        FREQUENCY,
        [false, false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1],
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    assert_eq!(2 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn CustomNumTyposConfiguration() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // dropped tokens on a single field cannot be deemed as verbatim match

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("brand", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Hamburger");
    doc1["brand"] = json!("Burger and King");
    doc1["points"] = json!(10);

    assert!(coll1.add(doc1.dump()).ok());

    // by default a typo on 3 char tokens are ignored (min 4 length is needed)

    let mut results = search!(
        coll1,
        "asd",
        ["brand"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        1000,
        true,
        false,
        true,
        "",
        false,
        60000 * 100
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll1,
        "asd",
        ["brand"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        1000,
        true,
        false,
        true,
        "",
        false,
        60000 * 100,
        3,
        7
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    // 2 typos are not tolerated by default on 6-len word

    results = search!(
        coll1,
        "bixger",
        ["brand"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        1000,
        true,
        false,
        true,
        "",
        false,
        60000 * 100
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll1,
        "bixger",
        ["brand"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        2,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        1000,
        true,
        false,
        true,
        "",
        false,
        60000 * 100,
        3,
        6
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn RepeatingStringArrayTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut tags: Vec<String> = vec![];

    // when the first document containing a token already cannot fit compact posting list

    for i in 0..200 {
        tags.emplace_back("spools");
    }

    let mut fields: Vec<F> = vec![field!("tags", field_types::STRING_ARRAY, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["tags"] = json!(tags);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "spools", ["tags"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    // when the second document containing a token cannot fit compact posting list
    tags = strs(&["foobar"]);
    doc["tags"] = json!(tags);
    assert!(coll1.add(doc.dump()).ok());

    for i in 0..200 {
        tags.emplace_back("foobar");
    }

    doc["tags"] = json!(tags);

    assert!(coll1.add(doc.dump()).ok());

    results = search!(coll1, "foobar", ["tags"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(2 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn HighlightOnPrefixRegression() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // when the first document containing a token already cannot fit compact posting list

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!("And then there were a storm.");

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "and", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn DroppedTokensShouldNotBeUsedForPrefixSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Dog Shoemaker");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Shoe and Sock");
    doc2["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "shoe cat",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "cat shoe",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SearchShouldSplitAndJoinTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!("The nonstick pressure cooker is a great invention.");
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "non stick", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, results["hits"].size());

    results = search!(coll1, "pressurecooker", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, results["hits"].size());

    results =
        search!(coll1, "nonstick pressurecooker", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, results["hits"].size());

    results =
        search!(coll1, "the pressurecooker", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, results["hits"].size());

    results =
        search!(coll1, "pressurecooker great", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, results["hits"].size());

    // splitting requires tokens to co-occur as a phrase in the dataset

    results = search!(coll1, "the pressureis", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, "greatcooker", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, "t h e", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, results["hits"].size());

    results = search!(coll1, "c o o k e r", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, results["hits"].size());

    // three word split won't work

    results =
        search!(coll1, "nonstickpressurecooker", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(0 as usize, results["hits"].size());

    // only first 5 words of the query are used for concat/split

    results = search!(
        coll1,
        "nonstick pressure cooker is a greatinvention",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll1,
        "nonstick pressure cooker is a gr eat",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // don't join when feature is disabled
    results = search!(
        coll1,
        "non stick",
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
        6000 * 1000,
        4,
        7,
        off
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // don't split when feature is disabled
    results = search!(
        coll1,
        "pressurecooker",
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
        6000 * 1000,
        4,
        7,
        off
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // drop tokens should not happen on tokens split
    doc["title"] = json!("Pressure Copper vessel");
    assert!(coll1.add(doc.dump()).ok());

    results = search!(
        coll1,
        "pressurecopper",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        20
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("Pressure Copper vessel", results["hits"][0]["document"]["title"].s());

    env.drop_collection("coll1");
}

#[test]
fn SplitJoinTokenAlways() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // even if verbatim matches are found, do split+join anyway
    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!("Non stick cookware");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("Nonstick cookware");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("Non cookware stick");
    assert!(coll1.add(doc.dump()).ok());

    // return only query match docs as default
    let mut results = search!(coll1, "non stick", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    results = search!(coll1, "nonstick", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // in always mode, both results should be returned
    results = search!(
        coll1,
        "non stick",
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
        6000 * 1000,
        4,
        7,
        always
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    results = search!(
        coll1,
        "nonstick",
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
        6000 * 1000,
        4,
        7,
        always
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SplitJoinTokenShouldNotBePrefixSearched() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // token that's split/joined should not be used for prefix searching
    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!("Non stick cookware");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("Nonstick cookware");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("Non cookwareable");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("Non Scratchable Pottery");
    assert!(coll1.add(doc.dump()).ok());

    // "cookwareable" should not match
    let mut results = search!(coll1, "cook ware", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    results = search!(coll1, "nonscratchable", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    results =
        search!(coll1, "pottery nonscratchable", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "pottery nonscratch", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, "nonscratch", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, results["hits"].size());

    // prefix search on non-joined token should work
    results = search!(coll1, "nonscratchable po", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn TokenCountOfWordsFarApart() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // word proximity is calculated using a moving window of X tokens. If only 1 token is present in the best matched
    // window, proximity ends up being perfect. So we've to ensure that scoring uses total tokens found and not
    // window tokens found for scoring.
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("author", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&[
            "Central Arizona Project. - Hearing, Eighty-eighth Congress, Second Session, on H.R. 6796, H.R. 6797, H.R. 6798. November 9, 1964, Phoenix, Ariz",
            "JK",
        ]),
        strs(&["Project Phoenix", "JK"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["author"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "Phoenix project)",
        ["title", "author"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        1,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SingleFieldTokenCountOfWordsFarApart() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("author", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&[
            "Central Arizona Project. - Hearing, Eighty-eighth Congress, Second Session, on H.R. 6796, H.R. 6797, H.R. 6798. November 9, 1964, Phoenix, Ariz",
            "JK",
        ]),
        strs(&["Project Aim Arizona", "JK"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["author"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "Phoenix project)",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // without drop tokens

    results = search!(
        coll1,
        "Phoenix project)",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title",
        1,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SingleHyphenInQueryNotToBeTreatedAsExclusion() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Saturday Short - Thrive (with Audio Descriptions + Open Captions)");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "Saturday Short - Thrive (with Audio Descriptions + Open Captions)",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    env.drop_collection("coll1");
}

#[test]
fn DuplicateFieldsNotAllowed() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("title", field_types::INT32, true)];
    let mut create_op = env.create_collection("collection", 1, &fields, "");

    assert!(!create_op.ok());
    assert_eq!(create_op.error(), "There are duplicate field names in the schema.");
    assert_eq!(create_op.code(), 400);

    // with dynamic field
    fields =
        vec![field!("title_.*", field_types::STRING, false, true), field!("title_.*", field_types::INT32, true, true)];

    create_op = env.create_collection("collection", 1, &fields, "");

    assert!(!create_op.ok());
    assert_eq!(create_op.error(), "There are duplicate field names in the schema.");
    assert_eq!(create_op.code(), 400);

    // but allow string* with resolved field
    fields = vec![field!("title", "string*", false, true), field!("title", field_types::STRING, true)];

    create_op = env.create_collection("collection", 1, &fields, "");

    assert!(create_op.ok(), "{}", create_op.error());
}

#[test]
fn EmptyArrayShouldBeAcceptedAsFirstValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("tags", field_types::STRING_ARRAY, false, true)];

    let mut op = env.create_collection("coll1", 1, &fields, "");
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["company_name"] = json!("Amazon Inc.");
    doc["tags"] = json!(json!([]));

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn SimplePrefixQueryHighlight() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("The Hound of the Baskervilles");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "basker",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("The Hound of the <mark>Basker</mark>villes", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("The Hound of the <mark>Basker</mark>villes", results["hits"][0]["highlights"][0]["value"].s());

    results = search!(
        coll1,
        "bassker",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("The Hound of the <mark>Baskerv</mark>illes", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("The Hound of the <mark>Baskerv</mark>illes", results["hits"][0]["highlights"][0]["value"].s());

    // multiple tokens with typo in prefix

    results = search!(
        coll1,
        "hound of bassker",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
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
        true
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(
        "The <mark>Hound</mark> <mark>of</mark> the <mark>Baskerv</mark>illes",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );
    assert_eq!(
        "The <mark>Hound</mark> <mark>of</mark> the <mark>Baskerv</mark>illes",
        results["hits"][0]["highlights"][0]["value"].s()
    );

    env.drop_collection("coll1");
}

#[test]
fn PhraseSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false, true), field!("points", field_types::INT32, false, true)];
    let mut op = env.create_collection("coll1", 1, &fields, "");
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Then and there by the down"]), strs(&["Down There by the Train"]), strs(&["The State Trooper"])];

    for i in 0..records.size() {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);
        assert!(coll1.add(doc.dump()).ok());
    }

    // without phrase search

    let mut results =
        search!(coll1, r#"down there by"#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // with phrase search (with padded space before after double quote
    results =
        search!(coll1, r#"" down there by ""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(
        "<mark>Down</mark> <mark>There</mark> <mark>by</mark> the Train",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    // phrase search with exclusion
    results =
        search!(coll1, r#""by the" -train"#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(
        "Then and there <mark>by</mark> <mark>the</mark> down",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    // exclusion of an entire phrase
    results =
        search!(coll1, r#"-"by the down""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!(0 as usize, results["hits"][0]["highlights"].size());
    assert_eq!(0 as usize, results["hits"][1]["highlights"].size());

    results = search!(coll1, r#"-"by the""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // phrase search with token with no matching doc
    results =
        search!(coll1, r#""by the dinosaur""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(0 as usize, results["hits"].size());

    // phrase search with no matching document
    results =
        search!(coll1, r#""by the state""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(0 as usize, results["hits"].size());

    // phrase search with filter condition
    results =
        search!(coll1, r#""there by the""#, ["title"], "points:>=1", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10)
            .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // exclude phrase with tokens that don't have any document matched
    results =
        search!(coll1, r#"-"by the dinosaur""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(3 as usize, results["hits"].size());

    // phrase with normal non-matching token
    results =
        search!(coll1, r#""by the" state"#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, r#""by the" and"#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(1 as usize, results["hits"].size());

    // phrase with normal matching token
    results = search!(coll1, r#""by the" and"#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // order of tokens in phrase must be respected
    results =
        search!(coll1, r#""train by the""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(0 as usize, results["hits"].size());

    results =
        search!(coll1, r#""train the by""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, r#""train the""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(0 as usize, results["hits"].size());

    results =
        search!(coll1, r#""trooper state""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(0 as usize, results["hits"].size());

    // two phrases
    results =
        search!(coll1, r#""by the" "then and""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(
        "<mark>Then</mark> <mark>and</mark> there <mark>by</mark> <mark>the</mark> down",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    results =
        search!(coll1, r#""by the" "there by""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(2 as usize, results["hits"].size());

    // two phrases with filter
    results = search!(
        coll1,
        r#""by the" "there by""#,
        ["title"],
        "points:>=1",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // single token phrase
    results =
        search!(coll1, r#""trooper""#, ["title"], "points:>=1", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn PinnedHitDoesNotAdmitPhraseMatchesWhenFilterMatchesNothing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    setupPhraseFilterCollection(&env);

    let mut result = searchPhraseWithEmptyFilter(&env, params(&[("pinned_hits", "5:1")]));

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("5", result["hits"][0]["document"]["id"].s());
}

#[test]
fn HiddenHitDoesNotAdmitPhraseMatchesWhenFilterMatchesNothing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    setupPhraseFilterCollection(&env);

    let mut result = searchPhraseWithEmptyFilter(&env, params(&[("hidden_hits", "7")]));

    assert_eq!(0, result["found"].i());
    assert!(result["hits"].empty());
}

#[test]
fn FacetsExcludePhraseMatchesWhenFilterMatchesNothing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    setupPhraseFilterCollection(&env);

    let mut result = searchPhraseWithEmptyFilter(
        &env,
        params(&[("pinned_hits", "5:1"), ("facet_by", "category"), ("per_page", "0")]),
    );

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["facet_counts"].size());
    assert_eq!(1 as usize, result["facet_counts"][0]["counts"].size());
    assert_eq!("garden", result["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, result["facet_counts"][0]["counts"][0]["count"].i());
}

#[test]
fn GroupedHitsExcludePhraseMatchesWhenFilterMatchesNothing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    setupPhraseFilterCollection(&env);

    let mut result = searchPhraseWithEmptyFilter(&env, params(&[("pinned_hits", "5:1"), ("group_by", "category")]));

    let mut ids: Vec<String> = vec![];
    for group in result["grouped_hits"].iter() {
        for hit in group["hits"].iter() {
            ids.push_back(hit["document"]["id"].s());
        }
    }

    assert_eq!(strs(&["5"]), ids);
}

#[test]
fn PinnedHitDoesNotAdmitInfixMatchesWhenFilterMatchesNothing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    setupInfixFilterCollection(&env);

    // Without a filter, every document is an infix match.
    assert_eq!(12, searchInfix(&env, params(&[]))["found"].i());

    let mut result = searchInfix(&env, params(&[("filter_by", "category:=nothing"), ("pinned_hits", "5:1")]));

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("5", result["hits"][0]["document"]["id"].s());
}

#[test]
fn HiddenHitDoesNotAdmitInfixMatchesWhenFilterMatchesNothing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    setupInfixFilterCollection(&env);

    let mut result = searchInfix(&env, params(&[("filter_by", "category:=nothing"), ("hidden_hits", "7")]));

    assert_eq!(0, result["found"].i());
    assert!(result["hits"].empty());
}

#[test]
fn FacetsExcludeInfixMatchesWhenFilterMatchesNothing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    setupInfixFilterCollection(&env);

    let mut result = searchInfix(
        &env,
        params(&[
            ("filter_by", "category:=nothing"),
            ("pinned_hits", "5:1"),
            ("facet_by", "category"),
            ("per_page", "0"),
        ]),
    );

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["facet_counts"].size());
    assert_eq!(1 as usize, result["facet_counts"][0]["counts"].size());
    assert_eq!("garden", result["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, result["facet_counts"][0]["counts"][0]["count"].i());
}

#[test]
fn GroupedHitsExcludeInfixMatchesWhenFilterMatchesNothing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    setupInfixFilterCollection(&env);

    let mut result = searchInfix(
        &env,
        params(&[("filter_by", "category:=nothing"), ("pinned_hits", "5:1"), ("group_by", "category")]),
    );

    // The pinned hit is the only hit, so it is also the only group. `found` counts the
    // groups, while `found_docs` counts the documents that matched: a curated hit is not
    // one of them, so it is 0 here.
    assert_eq!(1, result["found"].i());
    assert_eq!(0, result["found_docs"].i());
    assert_eq!(1 as usize, result["grouped_hits"].size());

    let mut group = result["grouped_hits"][0].clone();
    assert_eq!(json!(["garden"]), group["group_key"]);
    assert_eq!(1 as usize, group["hits"].size());
    assert_eq!("5", group["hits"][0]["document"]["id"].s());
}

#[test]
fn PhraseSearchMultiBlockToken() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    // the word "train"'s posting list will spread > 1 block (since 300 docs contain it)

    for i in 0..300 {
        let mut doc1 = json!({});
        doc1["title"] = json!("Train was here.");
        assert!(coll1.add(doc1.dump()).ok());
    }

    let mut doc2 = json!({});
    doc2["title"] = json!("Train is coming.");
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(coll1, r#""is train""#, ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, r#""train is""#, ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("300", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn PhraseSearchMultipleFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("description", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Dog Shoemaker");
    doc1["description"] = json!("A book about a dog and a shoemaker");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Dog and cat");
    doc2["description"] = json!("A book about two animals.");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        r#""dog shoemaker""#,
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    results = search!(
        coll1,
        r#""dog and cat""#,
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    results = search!(
        coll1,
        r#""dog and cat""#,
        ["title", "description"],
        "description: about",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn PhraseSearchMultipleFieldsWithWeights() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("description", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("And then there were none");
    doc1["description"] = json!("A tale about prisioners stuck in an island");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Mystery Island");
    doc2["description"] = json!("And then there were none - a novel");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    // weight title more than description
    let mut results = search!(
        coll1,
        r#""there were none""#,
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [10, 2]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // weight description more than title
    results = search!(
        coll1,
        r#""there were none""#,
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [2, 10]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn HandleLargeWeights() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("foo same");
    doc1["description"] = json!("bar same");
    doc1["points"] = json!(200);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("bar same");
    doc2["description"] = json!("foo same");
    doc2["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "foo same",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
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
        [1, 2],
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert!(results["hits"][0]["text_match"].i() > results["hits"][1]["text_match"].i());

    results = search!(
        coll1,
        "foo same",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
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
        [128, 130],
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert!(results["hits"][0]["text_match"].i() > results["hits"][1]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn VerbatimMatchShouldOverpowerHigherWeightedField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Basketball Shoes");
    doc1["description"] = json!("Basketball");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Nike Jordan");
    doc2["description"] = json!("Shoes");
    doc2["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "shoes",
        ["title", "description"],
        "",
        EMPTY,
        EMPTY,
        [2, 2],
        10,
        1,
        FREQUENCY,
        [true, true],
        10,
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
        [4, 1],
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DropTokensTillOneToken() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("description", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Harry");
    doc1["description"] = json!("Malcolm Roscow");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Malcolm");
    doc2["description"] = json!("Something 2");

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["title"] = json!("Roscow");
    doc3["description"] = json!("Something 3");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut results =
        search!(coll1, "harry malcolm roscow", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // with drop tokens threshold of 1

    results =
        search!(coll1, "harry malcolm roscow", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn NegationOfTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Samsung Galaxy Buds 2 White"]),
        strs(&["Samsung Galaxy Note20 Ultra Cover EF-ZN985CAEGEE, Bronze"]),
        strs(&["Samsung Galaxy S21+ cover EF-NG996PJEGEE, bijeli"]),
        strs(&["Samsung Galaxy S21+ Kožna maska EF-VG996LBEGWW, crna"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "galaxy -buds -maska -cover", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10)
            .get();

    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"].i());

    results =
        search!(coll1, "-white -bronze -bijeli", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn HyphenDetectionInQueryTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("url", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "points",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((["-", "_", "."]).clone()),
            ],
        )
        .get();

    let mut records: Vec<Vec<String>> = vec![strs(&["https://example-site.com/page_name"])];

    let mut doc = json!({});

    doc["url"] = json!(records[0][0]);
    doc["points"] = json!(0);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "https://example-site.com/page_name",
        ["url"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results =
        search!(coll1, "example-site.com/page_name", ["url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10)
            .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results =
        search!(coll1, "example-site.com/page", ["url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "example-site.com", ["url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "example-site", ["url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "site.com/page", ["url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "site", ["url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "com/page_name", ["url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn PhraseSearchOnLongText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&[
            "He goes, Sir, why don't you drive? (Laughter) I don't know where we're going. Neither do I. It will be an adventure, sir. (Laughter) The Middle East has been an adventure the past couple of years. It is going crazy with the Arab Spring and revolution and all this. Are there any Lebanese here tonight, by applause? (Cheering) Lebanese, yeah. The Middle East is going crazy. You know the Middle East is going crazy when Lebanon is the most peaceful place in the region. (Laughter) (Applause) Who would have thought? (Laughter) Oh my gosh.",
        ]),
        strs(&[
            "Bear in mind this was an ultrasound, so it would have been moving images. It is a reflex of the autonomic nervous system. Now, this is the part of the nervous system that deals with the things that we don't consciously control.",
        ]),
        strs(&[
            "So there will be a shared autonomy fleet where you buy your car and you can choose to use that car exclusively, you could choose to have it be used only by friends and family.",
        ]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "\"have it be\"", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn RepeatedTokensInArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // should have same text match score
    let mut fields: Vec<F> = vec![field!("tags", field_types::STRING_ARRAY, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["tags"] = json!(json!(["Harry Mark"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["tags"] = json!(json!(["Harry is random", "Harry Simpson"]));

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["tags"] = json!(json!(["Harry is Harry"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut results = search!(coll1, "harry", ["tags"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(results["hits"][0]["text_match"].i(), results["hits"][1]["text_match"].i());
    assert_eq!(results["hits"][1]["text_match"].i(), results["hits"][2]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn NonIndexField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false, true, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Harry");
    doc1["description"] = json!("A book.");

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(coll1, "harry", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, coll1._get_index()._get_search_index().size());

    let mut req_params =
        params(&[(&*("collection"), &*("coll1")), (&*("q"), &*("*")), (&*("include_fields"), &*("*, "))]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    env.do_search_into(&mut req_params, &embedded_params, &mut json_res);

    results = parse(&json_res);
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());
    assert_eq!(1, results["hits"][0]["document"].count("description"));

    req_params = params(&[(&*("collection"), &*("coll1")), (&*("q"), &*("*")), (&*("include_fields"), &*("*, title"))]);

    env.do_search_into(&mut req_params, &embedded_params, &mut json_res);

    results = parse(&json_res);
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["hits"][0]["document"].size());
    assert_eq!(1, results["hits"][0]["document"].count("title"));

    env.drop_collection("coll1");
}

#[test]
fn HighlightPrefixProperly() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> = vec![strs(&["Cinderella: the story."]), strs(&["The story of a girl."])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "cindrella o", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>Cinderella</mark>: the story.", results["hits"][0]["highlights"][0]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn DontHighlightPunctuation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["??Ensure! readability, use a legible font."]),
        strs(&["Too much clutter-- use readability.js to clean up the page."]),
        strs(&["'DMonte Harris"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "readability", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    assert_eq!(
        "??Ensure! <mark>readability</mark>, use a legible font.",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );
    assert_eq!(
        "Too much clutter-- use <mark>readability</mark>.js to clean up the page.",
        results["hits"][1]["highlights"][0]["snippet"].s()
    );

    results = search!(coll1, "clutter", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(
        "Too much <mark>clutter</mark>-- use readability.js to clean up the page.",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    results = search!(coll1, "ensure", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(
        "??<mark>Ensure</mark>! readability, use a legible font.",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    results = search!(coll1, "dmonte", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("'<mark>DMonte</mark> Harris", results["hits"][0]["highlights"][0]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn ExactMatchWithoutClosingSymbol() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Hampi"]), strs(&["Mahabalipuram"]), strs(&["Taj Mahal"]), strs(&["Mysore Palace"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut req_params =
        params(&[(&*("collection"), &*("coll1")), (&*("q"), &*("\"Hamp")), (&*("query_by"), &*("title"))]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);

    let mut result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("0", result["hits"][0]["document"]["id"]);
    assert_eq!("Hampi", result["hits"][0]["document"]["title"]);

    req_params = params(&[(&*("collection"), &*("coll1")), (&*("q"), &*("\"Mah")), (&*("query_by"), &*("title"))]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);

    result = parse(&json_res);
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("2", result["hits"][0]["document"]["id"]);
    assert_eq!("Taj Mahal", result["hits"][0]["document"]["title"]);
    assert_eq!("1", result["hits"][1]["document"]["id"]);
    assert_eq!("Mahabalipuram", result["hits"][1]["document"]["title"]);
}

#[test]
fn TruncationFilteringTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!(
            "url",
            field_types::STRING,
            false,
            false,
            true,
            "",
            -1,
            -1,
            false,
            0,
            0,
            cosine,
            "",
            Value::Null,
            false,
            true,
            false,
            "",
            Value::Null,
            false,
            Value::Null,
            Value::Null,
            100
        ), // truncate at 100 (default)
        field!(
            "long_url",
            field_types::STRING,
            false,
            false,
            true,
            "",
            -1,
            -1,
            false,
            0,
            0,
            cosine,
            "",
            Value::Null,
            false,
            true,
            false,
            "",
            Value::Null,
            false,
            Value::Null,
            Value::Null,
            0
        ), // no truncation
        field!(
            "short_url",
            field_types::STRING,
            false,
            false,
            true,
            "",
            -1,
            -1,
            false,
            0,
            0,
            cosine,
            "",
            Value::Null,
            false,
            true,
            false,
            "",
            Value::Null,
            false,
            Value::Null,
            Value::Null,
            50
        ), // truncate at 50
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut docs: Vec<Value> = vec![
        json!({"id": "1", "url": "https://www.nothing.com/en/products/transducers/force/c10", "long_url": "https://www.nothing.com/en/products/transducers/force/c10", "short_url": "https://www.nothing.com/en/products/transducers/force/c10"}),
        json!({"id": "2", "url": "https://www.nothing.com/en/products/transducers/inertial-sensors/inertial-measurement-units--imu-/3dm-cv5-imu/p-34523-23423", "long_url": "https://www.nothing.com/en/products/transducers/inertial-sensors/inertial-measurement-units--imu-/3dm-cv5-imu/p-34523-23423", "short_url": "https://www.nothing.com/en/products/transducers/inertial-sensors/inertial-measurement-units--imu-/3dm-cv5-imu/p-34523-23423"}),
        json!({"id": "3", "url": "https://www.example.com/very/long/url/path/that/goes/on/and/on/and/should/be/truncated/at/100/characters", "long_url": "https://www.example.com/very/long/url/path/that/goes/on/and/on/and/should/be/truncated/at/100/characters", "short_url": "https://www.example.com/very/long/url/path/that/goes/on/and/on/and/should/be/truncated/at/100/characters"}),
    ];

    for doc in docs.iter() {
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    // filter by exact URL match with truncation (should find only exact match)
    let mut req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("url:=`https://www.nothing.com/en/products/transducers/force/c10`")),
    ]);

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("1", result["hits"][0]["document"]["id"]);

    // filter by exact URL match with longer URL (should find only exact match)
    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("url:=`https://www.nothing.com/en/products/transducers/inertial-sensors/inertial-measurement-units--imu-/3dm-cv5-imu/p-34523-23423`"),
        ),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("2", result["hits"][0]["document"]["id"]);

    // filter by exact URL match with no truncation (should find exact match)
    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("long_url:=`https://www.nothing.com/en/products/transducers/force/c10`")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("1", result["hits"][0]["document"]["id"]);

    // filter by exact URL match with aggressive truncation (should find exact match)
    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("short_url:=`https://www.nothing.com/en/products/transducers/force/c10`")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("1", result["hits"][0]["document"]["id"]);

    // filter by very long URL that gets truncated (should find exact match)
    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("url:=`https://www.example.com/very/long/url/path/that/goes/on/and/on/and/should/be/truncated/at/100/characters`"),
        ),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("3", result["hits"][0]["document"]["id"]);
}

#[test]
fn TruncationEdgeCasesTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!(
            "text",
            field_types::STRING,
            false,
            false,
            true,
            "",
            -1,
            -1,
            false,
            0,
            0,
            cosine,
            "",
            Value::Null,
            false,
            true,
            false,
            "",
            Value::Null,
            false,
            Value::Null,
            Value::Null,
            5
        ), // truncate at 5
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    // exactly 5 characters (should not be truncated)
    let mut doc1 = json!({"id": "1", "text": "Hello"});

    // 6 characters (should be truncated to 5)
    let mut doc2 = json!({"id": "2", "text": "Hello World"});

    // very long text
    let mut doc3 =
        json!({"id": "3", "text": "This is a very long text that should definitely be truncated at 5 characters"});

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    // exact match for 5-character text (should find only doc1)
    let mut req_params =
        params(&[(&*("collection"), &*("coll1")), (&*("q"), &*("*")), (&*("filter_by"), &*("text:=`Hello`"))]);

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("1", result["hits"][0]["document"]["id"]);

    // exact match for 6-character text (should find only doc2, even though it gets truncated)
    req_params =
        params(&[(&*("collection"), &*("coll1")), (&*("q"), &*("*")), (&*("filter_by"), &*("text:=`Hello World`"))]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("2", result["hits"][0]["document"]["id"]);

    // exact match for very long text (should find only doc3, even though it gets truncated)
    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("text:=`This is a very long text that should definitely be truncated at 5 characters`")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("3", result["hits"][0]["document"]["id"]);
}

#[test]
fn PhraseConjunctionRequiredForEachPhrase() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{"name":"phrase_conjunction","fields":[
        {"name":"title","type":"string"}, {"name":"other","type":"string"},
        {"name":"parts","type":"string[]"}]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut collection = created.get();
    for doc in [
            r#"{"id":"1","title":"full stack javascript developer alpha beta", "other":"full stack javascript developer", "parts":["full stack", "javascript developer"]}"#,
            r#"{"id":"2","title":"full stack developer gamma delta", "other":"nothing", "parts":["full stack javascript developer"]}"#,
            r#"{"id":"3","title":"javascript extra developer epsilon zeta", "other":"nothing", "parts":["unrelated"]}"#].iter() {
        assert!(collection.add(&doc).ok());
    }
    let check = |q: &str, fields: &str, expected: std::collections::BTreeSet<String>| {
        let mut params = params(&[
            (&*("collection"), &*("phrase_conjunction")),
            (&*("q"), &*(q)),
            (&*("query_by"), &*(fields)),
            (&*("drop_tokens_threshold"), &*("0")),
            (&*("typo_tokens_threshold"), &*("0")),
            (&*("num_typos"), &*("0")),
            (&*("prefix"), &*("false")),
        ]);
        let mut embedded = json!({});
        let mut result = String::new();
        let mut op = env.do_search_into(&mut params, &embedded, &mut result);
        assert!(op.ok(), "{}", op.error());
        let mut json = parse(&result);
        let mut actual = std::collections::BTreeSet::<String>::new();
        for hit in json["hits"].iter() {
            actual.insert(hit["document"]["id"].s());
        }
        assert_eq!(expected.size() as i64, json["found"].i());
        assert_eq!(expected, actual);
    };
    for q in [
        "\"full stack\" \"foobar\"",
        "\"foobar\" \"full stack\"",
        "\"full stack\" \"javascript foobar developer\"",
        "\"javascript foobar developer\" \"full stack\"",
        "\"full stack\" \"developer javascript\"",
        "\"developer javascript\" \"full stack\"",
        "\"full stack\" \"javascript epsilon\"",
        "\"javascript epsilon\" \"full stack\"",
        "\"full stack\" \"alpha gamma\"",
        "\"alpha gamma\" \"full stack\"",
        "\"alpha beta\" \"gamma delta\" \"full stack\"",
        "\"gamma delta\" \"alpha beta\" \"full stack\"",
        "\"alpha beta\" \"full stack\" \"gamma delta\"",
    ]
    .iter()
    {
        check(&q, "title", set(&[]));
    }
    for q in ["\"full stack\" \"!!!\"", "\"!!!\" \"full stack\"", "\"full stack\" \"\"", "\"\" \"full stack\""].iter() {
        check(&q, "title", set(&["1", "2"]));
    }
    check("\"!!!\"", "title", set(&[]));
    check("\"\"", "title", set(&[]));
    check("\"full stack\" \"javascript developer\"", "title", set(&["1"]));
    check("\"full stack\" \"javascript developer\" \"alpha beta\"", "title", set(&["1"]));
    check("\"full stack\"", "title", set(&["1", "2"]));
    check("alpha beta", "title", set(&["1"]));
    check("\"full stack\" alpha", "title", set(&["1"]));
    check("\"full stack\" \"alpha beta\"", "other,title", set(&["1"]));
    check("\"full stack\" \"alpha beta\"", "title,other", set(&["1"]));
    check("\"full stack\" \"javascript developer\"", "other,title", set(&["1"]));
    check("\"full stack\" \"javascript developer\"", "title,other", set(&["1"]));
    check("\"full stack javascript\"", "parts", set(&["2"]));
}

#[test]
fn PhraseConjunctionContinuesAcrossFieldsAfterEmptyMatches() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{"name":"phrase_fields","fields":[
        {"name":"title","type":"string"}, {"name":"other","type":"string"}]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut collection = created.get();
    for doc in [
        r#"{"id":"1","title":"red blue", "other":"red blue green gold blue red"}"#,
        r#"{"id":"2","title":"green gold", "other":"nothing"}"#,
        r#"{"id":"3","title":"red blue", "other":"nothing"}"#,
    ]
    .iter()
    {
        assert!(collection.add(&doc).ok());
    }
    for q in ["\"green gold\" \"blue red\"", "\"red blue\" \"green gold\" \"red blue\""].iter() {
        for fields in ["title,other", "other,title"].iter() {
            let mut params = params(&[
                (&*("collection"), &*("phrase_fields")),
                (&*("q"), &*(q)),
                (&*("query_by"), &*(fields)),
                (&*("drop_tokens_threshold"), &*("0")),
                (&*("typo_tokens_threshold"), &*("0")),
                (&*("num_typos"), &*("0")),
                (&*("prefix"), &*("false")),
            ]);
            let mut embedded = json!({});
            let mut result = String::new();
            let mut op = env.do_search_into(&mut params, &embedded, &mut result);
            assert!(op.ok(), "{}", op.error());
            let mut json = parse(&result);
            assert_eq!(1, json["found"].i());
            assert_eq!(1 as usize, json["hits"].size());
            assert_eq!("1", json["hits"][0]["document"]["id"].s());
        }
    }
}

#[test]
fn PhraseConjunctionAcrossFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{"name":"split_phrase_fields","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"},
        {"name":"skills","type":"string"}, {"name":"parts","type":"string[]"}]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut collection = created.get();
    for doc in [
            r#"{"id":"1","title":"full stack","description":"javascript developer","skills":"distributed systems full stack", "parts":["full stack", "javascript developer"]}"#,
            r#"{"id":"2","title":"full stack","description":"other work","skills":"unrelated", "parts":["full", "stack javascript", "developer"]}"#,
            r#"{"id":"3","title":"other work","description":"javascript developer","skills":"unrelated", "parts":["unrelated"]}"#].iter() {
        assert!(collection.add(&doc).ok());
    }
    let check = |q: &str, fields: &str, expected: std::collections::BTreeSet<String>| {
        let mut params = params(&[
            (&*("collection"), &*("split_phrase_fields")),
            (&*("q"), &*(q)),
            (&*("query_by"), &*(fields)),
            (&*("drop_tokens_threshold"), &*("0")),
            (&*("typo_tokens_threshold"), &*("0")),
            (&*("num_typos"), &*("0")),
            (&*("prefix"), &*("false")),
            (&*("enable_synonyms"), &*("false")),
        ]);
        let mut embedded = json!({});
        let mut result = String::new();
        let mut op = env.do_search_into(&mut params, &embedded, &mut result);
        assert!(op.ok(), "{}", op.error());
        let mut json = parse(&result);
        let mut actual = std::collections::BTreeSet::<String>::new();
        for hit in json["hits"].iter() {
            actual.insert(hit["document"]["id"].s());
        }
        assert_eq!(expected.size() as i64, json["found"].i());
        assert_eq!(expected, actual);
    };
    for q in ["\"full stack\" \"javascript developer\"", "\"javascript developer\" \"full stack\""].iter() {
        check(&q, "title,description", set(&["1"]));
        check(&q, "description,title", set(&["1"]));
    }
    check("\"full stack\" \"javascript developer\"", "title,description,skills", set(&["1"]));
    check("\"full stack\" \"javascript developer\" \"distributed systems\"", "title,description,skills", set(&["1"]));
    check("\"distributed systems\" \"javascript developer\" \"full stack\"", "skills,description,title", set(&["1"]));
    check("\"full stack\" \"javascript developer\"", "parts", set(&["1"]));
    check("\"stack javascript\"", "parts", set(&["2"]));
    check("\"full stack javascript\"", "parts", set(&[]));
    check("\"stack javascript\"", "title,description", set(&[]));
    check("\"missing phrase\" \"full stack\" \"javascript developer\"", "title,description", set(&[]));
    check("\"full stack\" \"missing phrase\" \"javascript developer\"", "title,description", set(&[]));
    check("\"full stack\" \"javascript developer\" \"missing phrase\"", "title,description", set(&[]));
    check("\"full stack\" javascript", "title,description", set(&["1"]));
    check("\"full stack\"", "title,description", set(&["1", "2"]));
    check("\"javascript developer\"", "title,description", set(&["1", "3"]));
}

#[test]
fn PhraseConjunctionFieldWeights() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{"name":"phrase_weights","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"}]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut collection = created.get();
    assert!(collection.add(r#"{"id":"split","title":"alpha beta","description":"gamma delta"}"#).ok());
    assert!(collection.add(r#"{"id":"same","title":"nothing","description":"alpha beta gamma delta"}"#).ok());
    let mut params = params(&[
        (&*("collection"), &*("phrase_weights")),
        (&*("q"), &*("\"alpha beta\" \"gamma delta\"")),
        (&*("query_by"), &*("title,description")),
        (&*("query_by_weights"), &*("10,2")),
        (&*("num_typos"), &*("0")),
        (&*("prefix"), &*("false")),
        (&*("drop_tokens_threshold"), &*("0")),
        (&*("typo_tokens_threshold"), &*("0")),
    ]);
    let mut embedded = json!({});
    let mut result = String::new();
    let mut op = env.do_search_into(&mut params, &embedded, &mut result);
    assert!(op.ok(), "{}", op.error());
    let mut json = parse(&result);
    assert_eq!(2, json["found"].i());
    assert_eq!("split", json["hits"][0]["document"]["id"].s());
    assert_eq!("same", json["hits"][1]["document"]["id"].s());
    assert!((json["hits"][0]["text_match"].i()) > (json["hits"][1]["text_match"].i()));
}

#[test]
fn PhraseConjunctionWeightCap() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{"name":"phrase_weight_cap","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"}]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut collection = created.get();
    for i in 0..=10000 {
        let mut doc = json!({"id": (i).to_string(), "title": "alpha beta", "description": "gamma delta"});
        assert!(collection.add(doc.dump()).ok());
    }
    let mut params = params(&[
        (&*("collection"), &*("phrase_weight_cap")),
        (&*("q"), &*("\"alpha beta\" \"gamma delta\"")),
        (&*("query_by"), &*("title,description")),
        (&*("filter_by"), &*("id:=[9999,10000]")),
        (&*("num_typos"), &*("0")),
        (&*("prefix"), &*("false")),
        (&*("drop_tokens_threshold"), &*("0")),
        (&*("typo_tokens_threshold"), &*("0")),
    ]);
    let mut embedded = json!({});
    let mut result = String::new();
    let mut op = env.do_search_into(&mut params, &embedded, &mut result);
    assert!(op.ok(), "{}", op.error());
    let mut json = parse(&result);
    assert_eq!(2, json["found"].i());
    assert_eq!("9999", json["hits"][0]["document"]["id"].s());
    assert_eq!("10000", json["hits"][1]["document"]["id"].s());
    assert!((json["hits"][0]["text_match"].i()) > (json["hits"][1]["text_match"].i()));
}

#[test]
fn PhraseConjunctionScoringWithFiltersAndGroups() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{"name":"phrase_score_filter","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"},
        {"name":"category","type":"string","facet":true}]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut collection = created.get();
    for doc in [
        r#"{"id":"0","title":"alpha beta","description":"gamma delta","category":"A"}"#,
        r#"{"id":"1","title":"nothing","description":"alpha beta gamma delta","category":"A"}"#,
        r#"{"id":"2","title":"nothing","description":"alpha beta gamma delta","category":"B"}"#,
        r#"{"id":"3","title":"alpha beta","description":"gamma delta","category":"B"}"#,
    ]
    .iter()
    {
        assert!(collection.add(&doc).ok());
    }
    let mut params = params(&[
        (&*("collection"), &*("phrase_score_filter")),
        (&*("q"), &*("\"alpha beta\" \"gamma delta\"")),
        (&*("query_by"), &*("title,description")),
        (&*("query_by_weights"), &*("10,2")),
        (&*("num_typos"), &*("0")),
        (&*("prefix"), &*("false")),
        (&*("drop_tokens_threshold"), &*("0")),
        (&*("typo_tokens_threshold"), &*("0")),
    ]);
    let search = |mut request: std::collections::BTreeMap<String, String>| {
        let mut embedded = json!({});
        let mut result = String::new();
        let mut op = env.do_search_into(&mut request, &embedded, &mut result);
        assert!(op.ok(), "{}", op.error());
        return (if op.ok() { parse(&result) } else { json!({}) });
    };
    let mut all = search(params.clone());
    assert_eq!(4, all["found"].i());
    let mut scores: std::collections::BTreeMap<String, i64> = Default::default();
    for hit in all["hits"].iter() {
        scores.insert((hit["document"]["id"].s()).to_string(), (hit["text_match"].i()).into());
    }
    assert!((scores["3"]) > (scores["1"]));

    params.insert(("filter_by").to_string(), ("id:=[1,2,3]").into());
    params.insert(("hidden_hits").to_string(), ("2").into());
    let mut filtered = search(params.clone());
    assert_eq!(2, filtered["found"].i());
    assert_eq!("3", filtered["hits"][0]["document"]["id"].s());
    assert_eq!("1", filtered["hits"][1]["document"]["id"].s());
    assert_eq!(scores["3"], filtered["hits"][0]["text_match"].i());
    assert_eq!(scores["1"], filtered["hits"][1]["text_match"].i());

    params.erase("filter_by");
    params.erase("hidden_hits");
    params.insert(("group_by").to_string(), ("category").into());
    params.insert(("group_limit").to_string(), ("1").into());
    let mut grouped = search(params.clone());
    assert_eq!(2 as usize, grouped["grouped_hits"].size());
    let mut group_ids = std::collections::BTreeSet::<String>::new();
    for group in grouped["grouped_hits"].iter() {
        let mut hit = group["hits"][0].clone();
        let mut id = hit["document"]["id"].s();
        group_ids.insert(id.clone());
        assert_eq!(scores[&id], hit["text_match"].i());
    }
    assert_eq!((set(&["0", "3"])), group_ids);
}

#[test]
fn PhraseConjunctionWeightCapUnionAcrossPhrases() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{"name":"phrase_cap_union","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"}]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut collection = created.get();
    for i in 0..=20000 {
        let mut title = (if i == 0 || i == 20000 {
            "alpha beta gamma delta"
        } else {
            (if i < 10000 { "alpha beta" } else { "gamma delta" })
        })
        .to_string();
        let mut description =
            (if i == 20000 { "nothing" } else { (if i < 10000 { "gamma delta" } else { "alpha beta" }) }).to_string();
        let mut doc = json!({"id": (i).to_string(), "title": title, "description": description});
        assert!(collection.add(doc.dump()).ok());
    }
    let mut params = params(&[
        (&*("collection"), &*("phrase_cap_union")),
        (&*("q"), &*("\"alpha beta\" \"gamma delta\"")),
        (&*("query_by"), &*("title,description")),
        (&*("query_by_weights"), &*("10,2")),
        (&*("filter_by"), &*("id:=[9999,10000,19999,20000]")),
        (&*("num_typos"), &*("0")),
        (&*("prefix"), &*("false")),
        (&*("drop_tokens_threshold"), &*("0")),
        (&*("typo_tokens_threshold"), &*("0")),
    ]);
    let mut embedded = json!({});
    let mut result = String::new();
    let mut op = env.do_search_into(&mut params, &embedded, &mut result);
    assert!(op.ok(), "{}", op.error());
    let mut json = parse(&result);
    assert_eq!(4, json["found"].i());
    let mut scores: std::collections::BTreeMap<String, i64> = Default::default();
    for hit in json["hits"].iter() {
        scores.insert((hit["document"]["id"].s()).to_string(), (hit["text_match"].i()).into());
    }
    assert_eq!(4 as usize, scores.size());
    assert_eq!(scores["9999"], scores["10000"]);
    assert!((scores["10000"]) > (scores["19999"]));
    assert!((scores["19999"]) > (scores["20000"]));
    assert_eq!(0, scores["20000"]);
}

#[test]
fn PhraseConjunctionScoresSurviveShrinkingIntersection() {
    let env = Env::new();
    let created = env.create_collection_json(parse(
        r#"{"name":"phrase_score_shrink","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"}]}"#,
    ));
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    for doc in [
        r#"{"id":"1","title":"alpha beta","description":"gamma delta epsilon zeta"}"#,
        r#"{"id":"2","title":"alpha beta gamma delta","description":"nothing"}"#,
        r#"{"id":"3","title":"epsilon zeta","description":"gamma delta"}"#,
        r#"{"id":"4","title":"nothing","description":"alpha beta gamma delta epsilon zeta"}"#,
        r#"{"id":"5","title":"alpha beta epsilon zeta","description":"gamma delta"}"#,
    ] {
        assert!(collection.add(doc).ok());
    }
    let search = |q: &str| {
        phrase_search(
            &env,
            &params(&[
                ("collection", "phrase_score_shrink"),
                ("q", q),
                ("query_by", "title,description"),
                ("query_by_weights", "10,2"),
                ("num_typos", "0"),
                ("prefix", "false"),
                ("drop_tokens_threshold", "0"),
                ("typo_tokens_threshold", "0"),
            ]),
        )
    };
    let two = search("\"alpha beta\" \"gamma delta\"");
    let three = search("\"alpha beta\" \"gamma delta\" \"epsilon zeta\"");
    assert_eq!(4, two["found"].i());
    assert_eq!(3, three["found"].i());
    let (two_scores, three_scores) = (phrase_scores(&two), phrase_scores(&three));
    assert_eq!(set(&["1", "4", "5"]), three_scores.keys().cloned().collect());
    for (id, score) in &three_scores {
        assert_eq!(two_scores[id], *score);
    }
    assert!(three_scores["1"] > three_scores["4"]);
    assert!(three_scores["5"] > three_scores["4"]);
}

#[test]
fn PhraseConjunctionPrefilterPreservesScoringCap() {
    let env = Env::new();
    let created = env.create_collection_json(parse(
        r#"{"name":"phrase_prefilter_cap","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"}]}"#,
    ));
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    for i in 0..=10000 {
        let doc = json!({"id": i.to_string(), "title": "beta", "description": if i == 0 || i == 10000 { "alpha" } else { "filler" }});
        assert!(collection.add(doc.dump()).ok());
    }
    let mut p = params(&[
        ("collection", "phrase_prefilter_cap"),
        ("q", "\"alpha\" \"beta\""),
        ("query_by", "title,description"),
        ("query_by_weights", "10,2"),
        ("num_typos", "0"),
        ("prefix", "false"),
        ("drop_tokens_threshold", "0"),
        ("typo_tokens_threshold", "0"),
    ]);
    let json = phrase_search(&env, &p);
    assert_eq!(2, json["found"].i());
    let scores = phrase_scores(&json);
    assert_eq!(2, scores.len());
    assert!(scores["0"] > scores["10000"]);
    assert!(scores["10000"] > 0);
    p.insert("filter_by".into(), "id:=[0,10000]".into());
    let mut control_scores = |query: &str| {
        p.insert("q".into(), query.into());
        let control = phrase_search(&env, &p);
        assert_eq!(2, control["found"].i());
        phrase_scores(&control)
    };
    let alpha_scores = control_scores("\"alpha\"");
    let beta_scores = control_scores("\"beta\"");
    assert_eq!(2, alpha_scores.len());
    assert_eq!(2, beta_scores.len());
    assert_eq!(alpha_scores["10000"], scores["10000"]);
    assert_eq!(beta_scores["0"], scores["0"]);
}

#[test]
fn PhraseConjunctionSingleFieldScoreBoundary() {
    let env = Env::new();
    let created = env.create_collection_json(parse(
        r#"{"name":"phrase_single_boundary","fields":[{"name":"title","type":"string"}]}"#,
    ));
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    for i in 0..=20000 {
        let title = if i == 0 {
            "alpha unique"
        } else if i >= 9999 {
            "alpha beta"
        } else {
            "alpha"
        };
        assert!(collection.add(json!({"id": i.to_string(), "title": title}).dump()).ok());
    }
    let mut p = params(&[
        ("collection", "phrase_single_boundary"),
        ("query_by", "title"),
        ("num_typos", "0"),
        ("prefix", "false"),
        ("drop_tokens_threshold", "0"),
        ("typo_tokens_threshold", "0"),
        ("filter_by", "id:=[9999,10000,19998,19999,20000]"),
    ]);
    let mut search = |p: &mut BTreeMap<String, String>, q: &str| {
        p.insert("q".into(), q.into());
        phrase_search(&env, p)
    };
    let alpha = search(&mut p, "\"alpha\"");
    let beta = search(&mut p, "\"beta\"");
    let both = search(&mut p, "\"alpha\" \"beta\"");
    let reversed = search(&mut p, "\"beta\" \"alpha\"");
    let (alpha_scores, beta_scores, both_scores) = (phrase_scores(&alpha), phrase_scores(&beta), phrase_scores(&both));
    assert_eq!(5, alpha_scores.len());
    assert_eq!(5, beta_scores.len());
    assert_eq!(5, both_scores.len());
    assert!(alpha_scores["9999"] > 0);
    assert_eq!(0, alpha_scores["10000"]);
    assert!(beta_scores["19998"] > 0);
    assert_eq!(0, beta_scores["19999"]);
    assert_eq!(beta_scores, both_scores);
    assert_eq!(both_scores, phrase_scores(&reversed));
    p.insert("filter_by".into(), "id:=0".into());
    let unique = search(&mut p, "\"unique\"");
    assert_eq!(1, unique["found"].i());
    assert!(unique["hits"][0]["text_match"].i() > 0);
    assert_eq!(0, search(&mut p, "\"unique\" \"absent\"")["found"].i());
}
