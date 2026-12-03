//! v31 `test/collection_specific_more_test.cpp`, ported (see `src/lib.rs`).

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

/// v31 `find_doc_by_id`: the hit whose document has `doc_id`, or null.
fn find_doc_by_id(results: impl std::borrow::Borrow<Value>, doc_id: &str) -> Value {
    let results = results.borrow();
    results["hits"]
        .as_array()
        .and_then(|hits| hits.iter().find(|h| h["document"]["id"] == doc_id).cloned())
        .unwrap_or(Value::Null)
}
#[test]
fn MaxCandidatesShouldBeRespected() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![field!("company", field_types::STRING, true)];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    for i in 0..200 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["company"] = json!(format!("{}{}", "prefix", (i).to_string()));
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "prefix",
        ["company"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        fallback,
        1000
    )
    .get();

    assert_eq!(200, results["found"].i());
    env.drop_collection("coll1");
}

#[test]
fn PrefixExpansionWhenExactMatchExists() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("author", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("The Little Prince [by] Antoine de Saint Exupéry : teacher guide");
    doc1["author"] = json!("Barbara Valdez");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Little Prince");
    doc2["author"] = json!("Antoine de Saint-Exupery");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "little prince antoine saint",
        ["title", "author"],
        "",
        EMPTY,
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
        "title",
        5,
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
    env.drop_collection("coll1");
}

#[test]
fn PrefixExpansionOnSingleField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut tokens: Vec<String> = strs(&[
        "Mark Jack",
        "John Jack",
        "John James",
        "John Joseph",
        "John Jim",
        "John Jordan",
        "Mark Nicholas",
        "Mark Abbey",
        "Mark Boucher",
        "Mark Bicks",
        "Mark Potter",
    ]);

    for i in 0..tokens.size() {
        let mut title = (tokens[i]).to_string();
        let mut doc = json!({});
        doc["title"] = json!(title);
        doc["points"] = json!(i);
        coll1.add(doc.dump());
    }

    // max candidates as default 4
    let mut results = search!(coll1, "mark j", ["title"], "", EMPTY, EMPTY, [0], 100, 1, MAX_SCORE, [true]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "mark b", ["title"], "", EMPTY, EMPTY, [0], 100, 1, MAX_SCORE, [true]).get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("9", results["hits"][0]["document"]["id"].s());
    assert_eq!("8", results["hits"][1]["document"]["id"].s());

    results = search!(coll1, "mark b", ["title"], "points: < 9", EMPTY, EMPTY, [0], 100, 1, MAX_SCORE, [true]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("8", results["hits"][0]["document"]["id"].s());
}

#[test]
fn TypoCorrectionShouldUseMaxCandidates() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    for i in 0..20 {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "Independent", (i).to_string()));
        doc["points"] = json!(i);
        coll1.add(doc.dump());
    }

    let mut max_candidates = 20;
    let mut results = search!(
        coll1,
        "independent",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        30,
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
        off,
        max_candidates
    )
    .get();

    assert_eq!(20 as usize, results["hits"].size());
}

#[test]
fn PrefixExpansionOnMultiField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("location", field_types::STRING, false),
        field!("name", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut names: Vec<String> =
        strs(&["John Stewart", "John Smith", "John Scott", "John Stone", "John Romero", "John Oliver", "John Adams"]);

    let mut locations: Vec<String> =
        strs(&["Switzerland", "Seoul", "Sydney", "Surat", "Stockholm", "Salem", "Sevilla"]);

    for i in 0..names.size() {
        let mut doc = json!({});
        doc["location"] = json!(locations[i]);
        doc["name"] = json!(names[i]);
        doc["points"] = json!(i);
        coll1.add(doc.dump());
    }

    let mut results = search!(
        coll1,
        "john s",
        ["location", "name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        off,
        4
    )
    .get();

    // tokens are ordered by max_score and prefix continuation on the same field is prioritized
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
    assert_eq!("0", results["hits"][3]["document"]["id"].s());

    // when more than 4 candidates are requested, "s" matches with other fields are returned
    results = search!(
        coll1,
        "john s",
        ["location", "name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        off,
        10
    )
    .get();

    assert_eq!(7 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
    assert_eq!("0", results["hits"][3]["document"]["id"].s());
    assert_eq!("6", results["hits"][4]["document"]["id"].s());
}

#[test]
fn ArrayElementMatchShouldBeMoreImportantThanTotalMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("author", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Harry Potter and the Prisoner of Azkaban");
    doc1["author"] = json!("Rowling");
    doc1["tags"] = json!(json!(["harry", ""]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Fantastic beasts and where to find them");
    doc2["author"] = json!("Rowling");
    doc2["tags"] = json!(json!(["harry", "potter", "prisoner", "azkaban", "beasts", "guide", "rowling"]));

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["title"] = json!("Fantastic beasts and where to find them");
    doc3["author"] = json!("Rowling");
    doc3["tags"] = json!(json!(["harry potter", "prisoner azkaban", "beasts", "guide", "rowling"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut results = search!(
        coll1,
        "harry potter rowling prisoner azkaban",
        ["title", "author", "tags"],
        "",
        EMPTY,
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
        "title",
        5,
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

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
}

#[test]
fn ArrayMatchAcrossElementsMustNotMatter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("author", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Por do sol immateur");
    doc1["author"] = json!("Vermelho");
    doc1["tags"] = json!(json!(["por do sol", "immateur", "gemsor", "praia", "sol", "vermelho", "suyay"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Sunset Rising");
    doc2["author"] = json!("Vermelho");
    doc2["tags"] = json!(json!(["sunset", "por do sol", "praia", "somao", "vermelho"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "praia por sol vermelho",
        ["title", "author", "tags"],
        "",
        EMPTY,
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
        "title",
        5,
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
}

#[test]
fn MatchedSegmentMoreImportantThanTotalMatches() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("author", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("One Two Three Four Five Six Seven Eight Nine Ten Eleven Twelve Thirteen Fourteen");
    doc1["author"] = json!("Rowling");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("One Four Five Six Seven Eight Nine Ten Eleven Twelve Thirteen Fourteen Three Rowling");
    doc2["author"] = json!("Two");

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["title"] = json!("One Three Four Five Six Seven Eight Nine Ten Eleven Twelve Thirteen Fourteen Two Rowling");
    doc3["author"] = json!("Foo");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut results = search!(
        coll1,
        "one two three rowling",
        ["title", "author"],
        "",
        EMPTY,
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
        "title",
        5,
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

    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
}

#[test]
fn VerbatimMatchNotOnPartialTokenMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("tags", field_types::STRING_ARRAY, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Thirteen Fourteen");
    doc1["tags"] = json!(json!(["foo", "bar", "Hundred", "Thirteen Fourteen"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("One Eleven Thirteen Fourteen Three");
    doc2["tags"] = json!(json!(["foo", "bar", "Hundred", "One Eleven Thirteen Fourteen Three"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "hundred thirteen fourteen",
        ["tags"],
        "",
        EMPTY,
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
        "title",
        5,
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
}

#[test]
fn SortByStringEmptyValuesConfigFirstField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("points", field_types::INT32, false, true),
        field!("points2", field_types::INT32, false, true),
        field!("points3", field_types::INT32, false, true),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    for i in 0..4 {
        let mut doc = json!({});
        if i == 2 {
            doc["points"] = json!(Value::Null);
        } else {
            doc["points"] = json!(i);
        }
        doc["points2"] = json!(100);
        doc["points3"] = json!(100);
        coll1.add(doc.dump());
    }

    // without any order config: missing integers always end up last
    sort_fields = vec![sort_by("points", "asc")];
    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    sort_fields = vec![sort_by("points", "desc")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // ascending
    sort_fields = vec![sort_by("points(missing_values: first)", "ASC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields = vec![sort_by("points(missing_values: last)", "ASC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // descending
    sort_fields = vec![sort_by("points(missing_values: first)", "DESC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields = vec![sort_by("points(missing_values: last)", "DESC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // bad syntax
    sort_fields = vec![sort_by("points(foo: bar)", "desc")];
    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]);
    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `points`", res_op.error());

    sort_fields = vec![sort_by("points(missing_values: bar)", "desc")];
    res_op = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]);
    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `points`", res_op.error());
}

#[test]
fn SortByStringEmptyValuesConfigSecondField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("points", field_types::INT32, false, true),
        field!("points2", field_types::INT32, false, true),
        field!("points3", field_types::INT32, false, true),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    for i in 0..4 {
        let mut doc = json!({});
        if i == 2 {
            doc["points"] = json!(Value::Null);
        } else {
            doc["points"] = json!(i);
        }
        doc["points2"] = json!(100);
        doc["points3"] = json!(100);
        coll1.add(doc.dump());
    }

    // without any order config: missing integers always end up last
    sort_fields = vec![sort_by("points2", "asc"), sort_by("points", "asc")];
    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    sort_fields = vec![sort_by("points2", "asc"), sort_by("points", "desc")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // ascending
    sort_fields = vec![sort_by("points2", "asc"), sort_by("points(missing_values: first)", "ASC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields = vec![sort_by("points2", "asc"), sort_by("points(missing_values: last)", "ASC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // descending
    sort_fields = vec![sort_by("points2", "asc"), sort_by("points(missing_values: first)", "DESC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields = vec![sort_by("points2", "asc"), sort_by("points(missing_values: last)", "DESC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());
}

#[test]
fn SortByStringEmptyValuesConfigThirdField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("points", field_types::INT32, false, true),
        field!("points2", field_types::INT32, false, true),
        field!("points3", field_types::INT32, false, true),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    for i in 0..4 {
        let mut doc = json!({});
        if i == 2 {
            doc["points"] = json!(Value::Null);
        } else {
            doc["points"] = json!(i);
        }
        doc["points2"] = json!(100);
        doc["points3"] = json!(100);
        coll1.add(doc.dump());
    }

    // without any order config: missing integers always end up last
    sort_fields = vec![sort_by("points2", "asc"), sort_by("points3", "asc"), sort_by("points", "asc")];
    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    sort_fields = vec![sort_by("points2", "asc"), sort_by("points3", "asc"), sort_by("points", "desc")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // ascending
    sort_fields =
        vec![sort_by("points2", "asc"), sort_by("points3", "asc"), sort_by("points(missing_values: first)", "ASC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields =
        vec![sort_by("points2", "asc"), sort_by("points3", "asc"), sort_by("points(missing_values: last)", "ASC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // descending
    sort_fields =
        vec![sort_by("points2", "asc"), sort_by("points3", "asc"), sort_by("points(missing_values: first)", "DESC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields =
        vec![sort_by("points2", "asc"), sort_by("points3", "asc"), sort_by("points(missing_values: last)", "DESC")];
    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());
}

#[test]
fn WrongTypoCorrection() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Gold plated arvin");

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "earrings",
        ["title"],
        "",
        EMPTY,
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
        "title",
        5,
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

    assert_eq!(0 as usize, results["hits"].size());
    env.drop_collection("coll1");
}

#[test]
fn PositionalTokenRanking() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut tokens: Vec<String> =
        strs(&["Alpha Beta Gamma", "Omega Alpha Theta", "Omega Theta Alpha", "Indigo Omega Theta Alpha"]);

    for i in 0..tokens.size() {
        let mut title = (tokens[i]).to_string();
        let mut doc = json!({});
        doc["title"] = json!(title);
        doc["points"] = json!(i);
        coll1.add(doc.dump());
    }

    let mut results = search!(
        coll1,
        "alpha",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        true
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("3", results["hits"][3]["document"]["id"].s());

    results = search!(
        coll1,
        "alpha",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        false
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
    assert_eq!("0", results["hits"][3]["document"]["id"].s());

    results = search!(
        coll1,
        "theta alpha",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        false
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    results = search!(
        coll1,
        "theta alpha",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        true
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("3", results["hits"][2]["document"]["id"].s());
}

#[test]
fn PositionalTokenRankingWithArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("tags", field_types::STRING_ARRAY, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["tags"] = json!(json!(["alpha foo", "gamma", "beta alpha"]));
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["tags"] = json!(json!(["omega", "omega beta alpha"]));
    doc2["points"] = json!(200);

    coll1.add(doc1.dump());
    coll1.add(doc2.dump());

    let mut results = search!(
        coll1,
        "alpha",
        ["tags"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        false
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    results = search!(
        coll1,
        "alpha",
        ["tags"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
}

#[test]
fn ExactFilteringOnArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("tags", field_types::STRING_ARRAY, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["tags"] = json!(json!(["§ 23", "§ 34d EStG", "§ 23 Satz EStG"]));
    doc1["points"] = json!(100);

    coll1.add(doc1.dump());

    let mut results = search!(
        coll1,
        "*",
        ["tags"],
        "tags:=§ 23 EStG",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        false
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll1,
        "*",
        ["tags"],
        "tags:=§ 23",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        false
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());

    results = search!(
        coll1,
        "*",
        ["tags"],
        "tags:=§ 23 Satz",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        false
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());
}

#[test]
fn ExactFilteringOnArray2() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "capability", "type": "string[]", "facet": true}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["capability"] = json!(json!(["Encoding capabilities for network communications", "Obfuscation capabilities"]));
    coll1.add(doc1.dump());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "capability:=Encoding capabilities",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        MAX_SCORE,
        [true],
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
        false,
        false
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());
}

#[test]
fn SplitTokensCrossFieldMatching() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("brand", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Vitamin C1");
    doc1["brand"] = json!("Paulas Choice");

    assert!(coll1.add(doc1.dump()).ok());

    let mut results =
        search!(coll1, "paulaschoice c1", ["name", "brand"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
    env.drop_collection("coll1");
}

#[test]
fn PrefixSearchOnSpecificFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("brand", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    // atleast 4 tokens that begin with "girl" to trigger this regression
    let mut names: Vec<String> =
        strs(&["Jungle Girl", "Jungle Girlz", "Jam Foo1", "Jam Foo2", "Jam Foo3", "Jam Foo4", "Jam Foo"]);

    let mut brands: Vec<String> = strs(&["Foobar", "Foobar2", "Girlx", "Girly", "Girlz", "Girlz", "Girlzz"]);

    for i in 0..names.size() {
        let mut doc1 = json!({});
        doc1["name"] = json!(names[i]);
        doc1["brand"] = json!(brands[i]);
        assert!(coll1.add(doc1.dump()).ok());
    }

    let mut results =
        search!(coll1, "jungle girl", ["name", "brand"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false, true], 0)
            .get();

    assert_eq!(1 as usize, results["hits"].size());

    results = search!(coll1, "jam foo", ["name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("6", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "jam foo", ["name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();

    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn OrderWithThreeSortFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("type", field_types::INT32, false),
        field!("valid_from", field_types::INT64, false),
        field!("created_at", field_types::INT64, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["name"] = json!("should be 1st");
    doc1["type"] = json!(2);
    doc1["valid_from"] = json!(1655741107972i64);
    doc1["created_at"] = json!(1655741107724i64);

    assert!(coll1.add(doc1.dump()).ok());

    doc1["name"] = json!("should be 2nd");
    doc1["type"] = json!(1);
    doc1["valid_from"] = json!(1656309617303i64);
    doc1["created_at"] = json!(1656309617194i64);

    assert!(coll1.add(doc1.dump()).ok());

    doc1["name"] = json!("should be 3rd");
    doc1["type"] = json!(0);
    doc1["valid_from"] = json!(0);
    doc1["created_at"] = json!(1656309677131i64);

    assert!(coll1.add(doc1.dump()).ok());

    sort_fields = vec![sort_by("type", "desc"), sort_by("valid_from", "desc"), sort_by("created_at", "desc")];

    let mut results = search!(coll1, "s", ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn LongString() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![field!("name", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut name = String::new();
    for i in 0..100 {
        name.push_str(&(format!("{}{}{}", "foo", (i).to_string(), " ")));
    }

    let mut doc1 = json!({});
    doc1["name"] = json!(name);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(coll1, name, ["name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn RelevanceConsiderAllFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("f1", field_types::STRING, false),
        field!("f2", field_types::STRING, false),
        field!("f3", field_types::STRING, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["f1"] = json!("alpha");
    doc1["f2"] = json!("alpha");
    doc1["f3"] = json!("alpha");

    assert!(coll1.add(doc1.dump()).ok());

    doc1["f1"] = json!("alpha");
    doc1["f2"] = json!("alpha");
    doc1["f3"] = json!("beta");

    assert!(coll1.add(doc1.dump()).ok());

    doc1["f1"] = json!("alpha");
    doc1["f2"] = json!("beta");
    doc1["f3"] = json!("gamma");

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "alpha",
        ["f1", "f2", "f3"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [3, 2, 1]
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());

    // verify match score component values
    assert_eq!("578730123373578267", results["hits"][0]["text_match_info"]["score"].s());
    assert_eq!(3, results["hits"][0]["text_match_info"]["fields_matched"].i());
    assert_eq!(2, results["hits"][1]["text_match_info"]["fields_matched"].i());
    assert_eq!(1, results["hits"][2]["text_match_info"]["fields_matched"].i());

    assert_eq!(1, results["hits"][0]["text_match_info"]["tokens_matched"].i());
    assert_eq!(1, results["hits"][1]["text_match_info"]["tokens_matched"].i());
    assert_eq!(1, results["hits"][2]["text_match_info"]["tokens_matched"].i());

    assert_eq!("1108091342849", results["hits"][0]["text_match_info"]["best_field_score"].s());
    assert_eq!("1108091342849", results["hits"][1]["text_match_info"]["best_field_score"].s());
    assert_eq!("1108091342849", results["hits"][2]["text_match_info"]["best_field_score"].s());

    assert_eq!(3, results["hits"][0]["text_match_info"]["best_field_weight"].i());
    assert_eq!(3, results["hits"][1]["text_match_info"]["best_field_weight"].i());
    assert_eq!(3, results["hits"][2]["text_match_info"]["best_field_weight"].i());

    env.drop_collection("coll1");
}

#[test]
fn CrossFieldWeightIsNotAugmentated() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("type", field_types::STRING, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["title"] = json!("Nike Shoerack");
    doc1["type"] = json!("shoe_rack");

    assert!(coll1.add(doc1.dump()).ok());

    doc1["title"] = json!("Nike Air Force 1");
    doc1["type"] = json!("shoe");

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "nike shoe",
        ["type", "title"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [5, 1]
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn HighlightWithAccentedChars() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![field!(".*", field_types::AUTO, false)];
    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from((field_types::AUTO).clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((true).clone()),
            ],
        )
        .get();

    let mut nested_doc = parse(
        r#"{
      "title": "Rāpeti Early Learning Centre",
      "companies": [
        {"title": "Rāpeti Early Learning Centre"}
      ]
    }"#,
    );

    assert!(coll1.add(nested_doc.dump()).ok());

    let mut results =
        search!(coll1, "rap", ["title", "companies"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("<mark>Rāp</mark>eti Early Learning Centre", results["hits"][0]["highlights"][0]["snippet"].s());

    let mut highlight_doc = parse(
        r#"{
      "companies": [
        {
          "title": {
            "matched_tokens": [
              "Rāp"
            ],
            "snippet": "<mark>Rāp</mark>eti Early Learning Centre"
          }
        }
      ],
      "title": {
        "matched_tokens": [
          "Rāp"
        ],
        "snippet": "<mark>Rāp</mark>eti Early Learning Centre"
      }
    }"#,
    );

    assert_eq!(highlight_doc.dump(), results["hits"][0]["highlight"].dump());
}

#[test]
fn FieldWeightNormalization() {
    let env = Env::new();
    let fields = vec![
        field!("title", field_types::STRING, false),
        field!("brand", field_types::STRING, false),
        field!("type", field_types::STRING, false),
    ];
    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    // v31 `search_field_t(name, str_name, weight, num_typos, prefix, infix)`.
    let sf = |name: &str, weight: i64| ts_search::text::SearchField {
        name: name.into(),
        str_name: name.into(),
        weight,
        num_typos: 2,
        prefix: true,
        is_array: false,
        locale: String::new(),
        infix: ts_query::params::Enable::Off,
        infix_index: false,
    };
    let process = |raw: Vec<ts_search::text::SearchField>, query_by_weights: &[u32]| -> Vec<(String, i64)> {
        ts_engine::search::weigh_fields(raw, query_by_weights).into_iter().map(|f| (f.name, f.weight)).collect()
    };

    let weighted = process(vec![sf("title", 110), sf("brand", 25), sf("type", 55)], &[110, 25, 55]);
    assert_eq!(3, weighted.len());
    assert_eq!(("title".to_string(), 15), weighted[0]);
    assert_eq!(("type".to_string(), 14), weighted[1]);
    assert_eq!(("brand".to_string(), 13), weighted[2]);

    // same weights
    let weighted = process(vec![sf("title", 15), sf("brand", 15), sf("type", 15)], &[15, 15, 15]);
    assert_eq!(vec![("title".to_string(), 15), ("brand".to_string(), 15), ("type".to_string(), 15)], weighted);

    // same weights large
    let weighted = process(vec![sf("title", 800), sf("brand", 800), sf("type", 800)], &[800, 800, 800]);
    assert_eq!(vec![("title".to_string(), 15), ("brand".to_string(), 15), ("type".to_string(), 15)], weighted);

    // weights desc ordered but exceed max weight
    let weighted = process(vec![sf("title", 603), sf("brand", 602), sf("type", 601)], &[603, 602, 601]);
    assert_eq!(vec![("title".to_string(), 15), ("brand".to_string(), 14), ("type".to_string(), 13)], weighted);

    // number of fields > 15 (must cap least important fields to weight 0)
    let raw: Vec<_> = (0..17).map(|i| sf(&format!("field{}", 17 - i), 17 - i)).collect();
    let weights: Vec<u32> = (0..17).map(|i| 17 - i as u32).collect();
    let weighted = process(raw, &weights);
    assert_eq!(("field3".to_string(), 1), weighted[14]);
    assert_eq!(("field2".to_string(), 0), weighted[15]);
    assert_eq!(("field1".to_string(), 0), weighted[16]);

    // when weights are not given
    let raw: Vec<_> = (0..17).map(|i| sf(&format!("field{}", 17 - i), 0)).collect();
    let weighted = process(raw, &[]);
    assert_eq!(("field3".to_string(), 1), weighted[14]);
    assert_eq!(("field2".to_string(), 0), weighted[15]);
    assert_eq!(("field1".to_string(), 0), weighted[16]);

    env.drop_collection("coll1");
}

#[test]
fn SearchingForMinusCharacter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    // when the minus character is part of symbols_to_index it should not be used as exclusion operator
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
                Arg::from((["-"]).clone()),
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["name"] = json!("y = -x + 3 + 2 * x");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    doc1["name"] = json!("foo bar");
    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(coll1, "-x + 3", ["name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());

    results = search!(coll1, "-", ["name"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, results["hits"].size());
}

#[test]
fn UpsertUpdateEmplaceShouldAllRemoveIndex() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "title1", "type": "string", "optional": true},
          {"name": "title2", "type": "string", "optional": true},
          {"name": "title3", "type": "string", "optional": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "title1": "Foo",
        "title2": "Bar",
        "title3": "Baz",
        "data": "abcdefghijk"
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    // via upsert

    let mut doc_update = parse(
        r#"{
        "id": "0",
        "title2": "Bar",
        "title3": "Baz"
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(coll1, "foo", ["title1"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    results = search!(coll1, "bar", ["title2"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(3 as usize, results["hits"][0]["document"].size());

    // via update, existing index should not be removed because update can send partial doc

    doc_update = parse(
        r#"{
        "id": "0",
        "title3": "Baz"
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(coll1, "bar", ["title2"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());

    // via emplace, existing index should not be removed because emplace could send partial doc

    doc_update = parse(
        r#"{
        "id": "0"
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(coll1, "baz", ["title3"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1, results["found"].i());
}

#[test]
fn UpdateWithEmptyArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "tags", "type": "string[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "tags": ["alpha", "beta", "gamma"]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut doc2 = parse(
        r#"{
        "id": "1",
        "tags": ["one", "two"]
    }"#,
    );

    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    // via update

    let mut doc_update = parse(
        r#"{
        "id": "0",
        "tags": []
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(coll1, "alpha", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    // via upsert

    doc_update = parse(
        r#"{
        "id": "1",
        "tags": []
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(coll1, "one", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn UpdateArrayWithNullValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "tags", "type": "string[]", "optional": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "tags": ["alpha", "beta", "gamma"]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut doc2 = parse(
        r#"{
        "id": "1",
        "tags": ["one", "two"]
    }"#,
    );

    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    // via update

    let mut doc_update = parse(
        r#"{
        "id": "0",
        "tags": null
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(coll1, "alpha", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    // update document with no value (optional field) with a null value
    let mut doc3 = parse(
        r#"{
        "id": "2"
    }"#,
    );

    assert!(coll1.add_with(doc3.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    results = search!(coll1, "alpha", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    doc_update = parse(
        r#"{
        "id": "2",
        "tags": null
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    // via upsert

    doc_update = parse(
        r#"{
        "id": "1",
        "tags": null
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(coll1, "one", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn ReplaceArrayElement() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "tags", "type": "string[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "id": "0",
        "tags": ["alpha", "beta", "gamma"]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut doc2 = parse(
        r#"{
        "id": "1",
        "tags": ["one", "two", "three"]
    }"#,
    );

    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    // via update

    let mut doc_update = parse(
        r#"{
        "id": "0",
        "tags": ["alpha", "gamma"]
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(coll1, "beta", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());

    // via upsert

    doc_update = parse(
        r#"{
        "id": "1",
        "tags": ["one", "three"]
    }"#,
    );
    assert!(coll1.add_with(doc_update.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search!(coll1, "two", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0, results["found"].i());
}

#[test]
fn UnorderedWeightingOfFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "brand", "type": "string"},
            {"name": "sku", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("42f05db9-373a-4372-9bd0-ff4b5aaba28d");
    doc["brand"] = json!("brand");
    doc["sku"] = json!("rgx761");

    assert!(coll1.add(doc.dump()).ok());

    // with num_typos

    let mut res_op = search!(
        coll1,
        "rg0761",
        ["title", "brand", "sku"],
        "",
        EMPTY,
        EMPTY,
        [2, 2, 0],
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [10, 7, 10]
    );

    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(0 as usize, res_op.get()["hits"].size());

    // with prefix
    res_op = search!(
        coll1,
        "rgx",
        ["title", "brand", "sku"],
        "",
        EMPTY,
        EMPTY,
        [2, 2, 0],
        10,
        1,
        FREQUENCY,
        [true, true, false],
        0,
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
        [10, 7, 10]
    );

    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(0 as usize, res_op.get()["hits"].size());
}

#[test]
fn IncludeFieldsOnlyId() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("Sample Title");
    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0, ["id"]);

    assert!(res_op.ok(), "{}", res_op.error());
    let mut res = res_op.get();

    assert_eq!(1 as usize, res["hits"][0]["document"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn QueryWithOnlySpecialChars() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("Sample Title");
    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(coll1, "--", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]);

    assert!(res_op.ok(), "{}", res_op.error());
    let mut res = res_op.get();

    assert_eq!(0 as usize, res["hits"].size());

    assert_eq!(0, res["found"].i());

    res_op = search!(coll1, "@", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]);

    assert!(res_op.ok(), "{}", res_op.error());
    res = res_op.get();

    assert_eq!(0 as usize, res["hits"].size());
    assert_eq!(0, res["found"].i());
}

#[test]
fn HandleStringFieldWithObjectValueEarlier() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    // index a "bad" document with title as an object field

    let mut doc = json!({});
    doc["id"] = json!("12345");
    doc["title"] = json!(parse(r#"{"id": 12345}"#));

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    // now add another document where `title` is a string
    doc["id"] = json!("12346");
    doc["title"] = json!("Title 2");
    add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    // try to update the former document
    doc["id"] = json!("12345");
    doc["title"] = json!("Title 1");
    add_op = coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
}

#[test]
fn CopyDocHelper() {
    let src = parse(r#"{"baz": {"name": "John"}, "foo.bar": 12345}"#);
    let dst = ts_search::highlight::copy_highlight_doc(["foo.bar", "baz", "not-found"], true, src.as_object().unwrap());
    assert_eq!(2, dst.len());
    assert!(dst.contains_key("baz"));
    assert!(dst.contains_key("foo.bar"));

    // when both nested & flattened forms are present, copy only flat form for collection without nesting enabled
    let src = parse(r#"{"baz": {"name": "John"}, "baz.name": "John"}"#);
    let dst = ts_search::highlight::copy_highlight_doc(["baz.name"], false, src.as_object().unwrap());
    assert_eq!(1, dst.len());
    assert!(dst.contains_key("baz.name"));
}

#[test]
fn HighlightFieldWithBothFlatAndNestedForm() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "name.first", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["name.first"] = json!("John");
    doc["name"]["first"] = json!("John");

    assert!(coll1.add(doc.dump()).ok());

    let mut res =
        search!(coll1, "john", ["name.first"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10, EMPTY, EMPTY).get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("<mark>John</mark>", res["hits"][0]["highlight"]["name.first"]["snippet"].s());
}

#[test]
fn HighlightWordWithSymbols() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("var(--icon-secondary-neutral); For components with");

    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(
        coll1,
        "favicon",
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
        "locations.address",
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
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(
        "<mark>var(--icon</mark>-secondary-neutral); For components with",
        res["hits"][0]["highlight"]["title"]["snippet"].s()
    );
}

#[test]
fn HighlightObjectShouldBeEmptyWhenNoHighlightFieldFound() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "brand", "type": "string"},
            {"name": "sku", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("42f05db9-373a-4372-9bd0-ff4b5aaba28d");
    doc["brand"] = json!("brand");
    doc["sku"] = json!("rgx761");

    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(
        coll1,
        "brand",
        ["title", "brand", "sku"],
        "",
        EMPTY,
        EMPTY,
        [2, 2, 0],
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
        "locations.address",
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
        "title"
    );

    assert!(res_op.ok(), "{}", res_op.error());
    let mut res = res_op.get();
    assert_eq!(1 as usize, res["hits"].size());

    assert!(res["hits"][0]["highlight"]["snippet"].empty());
}

#[test]
fn WildcardSearchWithNoSortingField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    // search on empty collection
    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]);

    assert!(res_op.ok(), "{}", res_op.error());
    let mut res = res_op.get();
    assert_eq!(0 as usize, res["hits"].size());
    assert_eq!(0, res["found"].i());

    let mut doc = json!({});
    doc["title"] = json!("Sample Title 1");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("Sample Title 2");
    assert!(coll1.add(doc.dump()).ok());

    res_op = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]);

    assert!(res_op.ok(), "{}", res_op.error());
    res = res_op.get();
    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(2, res["found"].i());

    assert_eq!("1", res["hits"][0]["document"]["id"].s());
    assert_eq!("0", res["hits"][1]["document"]["id"].s());
}

#[test]
fn AutoSchemaWithObjectValueAsFirstDoc() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    // when a value is `object` initially and then is integer, updating that object should not cause errors
    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Sample Title 1");
    doc["num"] = json!(json!({}));
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("Sample Title 2");
    doc["num"] = json!(42);
    assert!(coll1.add(doc.dump()).ok());

    // now try updating first doc
    doc["id"] = json!("0");
    doc["title"] = json!("Sample Title 1");
    doc["num"] = json!(100);
    assert!(coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut res = search!(coll1, "*", EMPTY, "num:100", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(1 as usize, res["hits"].size());
}

#[test]
fn MustExcludeOutOf() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("Sample Title 1");
    assert!(coll1.add(doc.dump()).ok());

    let include_fields = EMPTY;
    let mut res_op =
        search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0, include_fields, ["out_of"]);

    assert!(res_op.ok(), "{}", res_op.error());
    let mut res = res_op.get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(0, res.count("out_of"));
}

#[test]
fn ValidateQueryById() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("doc-1");
    doc["title"] = json!("Sample Title 1");
    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(coll1, "doc-1", ["id"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0);
    assert!(!res_op.ok());
    assert_eq!("Cannot use `id` as a query by field.", res_op.error());
}

#[test]
fn ConsiderDroppedTokensDuringTextMatchScoring() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "name", "type": "string"},
                {"name": "brand", "type": "string"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["brand"] = json!("Neutrogena");
    doc["name"] = json!("Neutrogena Ultra Sheer Oil-Free Face Serum With Vitamin E + SPF 60");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["brand"] = json!("Neutrogena");
    doc["name"] = json!("Neutrogena Ultra Sheer Liquid Sunscreen SPF 70");
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(
        coll1,
        "Neutrogena Ultra Sheer Moisturizing Face Serum",
        ["brand", "name"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        5,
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
        [3, 2],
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
        0,
        0,
        0,
        2,
        false,
        "",
        true,
        0,
        max_weight
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());
}

#[test]
fn ConsiderDroppedTokensDuringTextMatchScoring2() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "name", "type": "string"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["name"] = json!("Elizabeth Arden 5th Avenue Eau de Parfum 125ml");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["name"] = json!("Avène Sun Very High Protection Mineral Cream SPF50+ 50ml");
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(
        coll1,
        "avène eau mineral",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        5,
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
        [3],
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
        0,
        0,
        0,
        2,
        false,
        "",
        true,
        0,
        max_weight
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());
    assert_eq!("0", res["hits"][1]["document"]["id"].s());
}

#[test]
fn DisableFieldCountForScoring() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "name", "type": "string"},
                {"name": "brand", "type": "string"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["name"] = json!("Alpha beta gamma");
    doc["brand"] = json!("Alpha beta gamma");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["name"] = json!("Alpha beta gamma");
    doc["brand"] = json!("Theta");
    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(
        coll1,
        "beta",
        ["name", "brand"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        5,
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
        [3, 3],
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
        0,
        0,
        0,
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
        true
    );

    let mut res = search!(
        coll1,
        "beta",
        ["name", "brand"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        5,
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
        [3, 3],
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
        0,
        0,
        0,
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
        false
    )
    .get();

    let mut score1 = (res["hits"][0]["text_match_info"]["score"].s()).parse::<u64>().unwrap();
    let mut score2 = (res["hits"][1]["text_match_info"]["score"].s()).parse::<u64>().unwrap();
    assert!(score1 == score2);

    res = search!(
        coll1,
        "beta",
        ["name", "brand"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        5,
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
        [3, 3],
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
        0,
        0,
        0,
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
        true
    )
    .get();

    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());

    score1 = (res["hits"][0]["text_match_info"]["score"].s()).parse::<u64>().unwrap();
    score2 = (res["hits"][1]["text_match_info"]["score"].s()).parse::<u64>().unwrap();
    assert!(score1 > score2);
}

#[test]
fn NonNestedFieldNameWithDot() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "category", "type": "string"},
            {"name": "category.lvl0", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["category"] = json!("Shoes");
    doc["category.lvl0"] = json!("Shoes");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["category"] = json!("Mens");
    doc["category.lvl0"] = json!("Shoes");
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(
        coll1,
        "shoes",
        ["category"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        "category",
        20,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1]
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn IncludeExcludeUnIndexedField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "title", "type": "string"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Sample Title 1");
    doc["src"] = json!("Internet");
    assert!(coll1.add(doc.dump()).ok());

    let mut res =
        search!(coll1, "sample", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0, ["src"]).get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(1 as usize, res["hits"][0]["document"].size());
    assert_eq!("Internet", res["hits"][0]["document"]["src"].s());

    // check for exclude field of indexed field

    let include_fields = EMPTY;
    res = search!(
        coll1,
        "sample",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        0,
        include_fields,
        ["src"]
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(2 as usize, res["hits"][0]["document"].size());
    assert_eq!("Sample Title 1", res["hits"][0]["document"]["title"].s());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn WildcardIncludeExclude() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
         "name": "posts",
         "enable_nested_fields": true,
         "fields": [
           {"name": "username", "type": "string", "facet": true},
           {"name": "user.rank", "type": "int32", "facet": true},
           {"name": "user.bio", "type": "string"},
           {"name": "likes", "type": "int32"},
           {"name": "content", "type": "object"}
         ],
         "default_sorting_field": "likes"
       }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut json_lines: Vec<String> = strs(&[
        r#"{"id": "124","username": "user_a","user": {"rank": 100,"bio": "Hi! I'm user_a"},"likes": 5215,"content": {"title": "title 1","body": "body 1"}}"#,
        r#"{"id": "125","username": "user_b","user": {"rank": 50,"bio": "user_b here, nice to meet you!"},"likes": 5215,"content": {"title": "title 2","body": "body 2"}}"#,
    ]);

    for json in json_lines.iter() {
        let mut add_op = coll.add(&json);
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    // include test: user* matches username, user.bio and user.rank
    let mut result = search!(
        coll,
        "user_a",
        ["username"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        ["user*"]
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());

    assert_eq!(0, result["hits"][0]["document"].count("id"));
    assert_eq!(0, result["hits"][0]["document"].count("likes"));
    assert_eq!(0, result["hits"][0]["document"].count("content"));
    assert_eq!(1, result["hits"][0]["document"].count("user"));
    assert_eq!(1, result["hits"][0]["document"]["user"].count("bio"));
    assert_eq!(1, result["hits"][0]["document"]["user"].count("rank"));
    assert_eq!(1, result["hits"][0]["document"].count("username"));

    let include_fields = EMPTY;
    // exclude test: user.* matches user.rank and user.bio
    result = search!(
        coll,
        "user_a",
        ["username"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        include_fields,
        ["user.*"]
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());

    assert_eq!(1, result["hits"][0]["document"].count("id"));
    assert_eq!(1, result["hits"][0]["document"].count("likes"));
    assert_eq!(1, result["hits"][0]["document"].count("content"));
    assert_eq!(1, result["hits"][0]["document"]["content"].count("title"));
    assert_eq!(1, result["hits"][0]["document"]["content"].count("body"));
    assert_eq!(0, result["hits"][0]["document"].count("user"));
    assert_eq!(1, result["hits"][0]["document"].count("username"));

    // No matching field for include_fields/exclude_fields
    result = search!(
        coll,
        "user_a",
        ["username"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        ["foo.*"]
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!(0 as usize, result["hits"][0]["document"].size());

    result = search!(
        coll,
        "user_a",
        ["username"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        include_fields,
        ["foo.*"]
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());

    assert_eq!(1, result["hits"][0]["document"].count("id"));
    assert_eq!(1, result["hits"][0]["document"].count("likes"));
    assert_eq!(1, result["hits"][0]["document"].count("content"));
    assert_eq!(1, result["hits"][0]["document"]["content"].count("title"));
    assert_eq!(1, result["hits"][0]["document"]["content"].count("body"));
    assert_eq!(1, result["hits"][0]["document"].count("user"));
    assert_eq!(1, result["hits"][0]["document"]["user"].count("bio"));
    assert_eq!(1, result["hits"][0]["document"]["user"].count("rank"));
    assert_eq!(1, result["hits"][0]["document"].count("username"));
}

#[test]
fn EmplaceWithNullValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "is_valid", "type": "bool", "optional": true}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["is_valid"] = json!(Value::Null);
    assert!(coll1.add_with(doc.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT).ok());
}

#[test]
fn PhraseMatchRepeatingTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Super easy super fast product");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("The really easy really fast product really");
    assert!(coll1.add(doc.dump()).ok());

    let mut res =
        search!(coll1, r#""super easy super fast""#, ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0)
            .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());

    res = search!(coll1, r#""super easy super""#, ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());

    res = search!(
        coll1,
        r#""the really easy really fast product really""#,
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        0
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());

    // these should not match
    res = search!(
        coll1,
        r#""the easy really really product fast really""#,
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        0
    )
    .get();
    assert_eq!(0 as usize, res["hits"].size());

    res = search!(
        coll1,
        r#""really the easy really fast product really""#,
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        0
    )
    .get();
    assert_eq!(0 as usize, res["hits"].size());

    res = search!(coll1, r#""super super easy fast""#, ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0)
        .get();
    assert_eq!(0 as usize, res["hits"].size());

    res = search!(coll1, r#""super super easy""#, ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, res["hits"].size());

    res = search!(coll1, r#""product fast""#, ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, res["hits"].size());
}

#[test]
fn PhraseMatchMultipleFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "author", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("A Walk to the Tide Pools");
    doc["author"] = json!("Nok Nok");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("Random Title");
    doc["author"] = json!("Tide Pools");
    assert!(coll1.add(doc.dump()).ok());

    let mut res =
        search!(coll1, r#""tide pools""#, ["title", "author"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0)
            .get();
    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());
}

#[test]
fn PhraseMatchAcrossArrayElements() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
                "name": "coll1",
                "fields": [
                    {"name": "texts", "type": "string[]"}
                ]
            }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["texts"] = json!(json!(["state of the", "of the art"]));

    assert!(coll1.add(doc.dump()).ok());

    let mut res =
        search!(coll1, r#""state of the art"#, ["texts"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10, EMPTY)
            .get();
    assert_eq!(1 as usize, res["hits"].size());

    res =
        search!(coll1, r#""state of the art""#, ["texts"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10, EMPTY)
            .get();
    assert_eq!(0 as usize, res["hits"].size());
}

#[test]
fn WeightTakingPrecendeceOverMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "brand", "type": "string"},
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Healthy Mayo");
    doc["brand"] = json!("Light Plus");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("Healthy Light Mayo");
    doc["brand"] = json!("Vegabond");
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(
        coll1,
        "light mayo",
        ["brand", "title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        5,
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
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        0,
        0,
        0,
        2,
        false,
        "",
        true,
        0,
        max_weight
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());

    assert_eq!("1108091338753", res["hits"][0]["text_match_info"]["best_field_score"].s());
    assert_eq!(15, res["hits"][0]["text_match_info"]["best_field_weight"].i());
    assert_eq!(2, res["hits"][0]["text_match_info"]["fields_matched"].i());
    assert_eq!(2, res["hits"][0]["text_match_info"]["tokens_matched"].i());

    assert_eq!("2211897868289", res["hits"][1]["text_match_info"]["best_field_score"].s());
    assert_eq!(14, res["hits"][1]["text_match_info"]["best_field_weight"].i());
    assert_eq!(1, res["hits"][1]["text_match_info"]["fields_matched"].i());
    assert_eq!(2, res["hits"][1]["text_match_info"]["tokens_matched"].i());
}

#[test]
fn IncrementingCount() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "count", "type": "int32"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    // brand new document: create + upsert + emplace should work

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Foo");
    doc["$operations"]["increment"]["count"] = json!(1);
    assert!(coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    doc.clear();
    doc["id"] = json!("1");
    doc["title"] = json!("Bar");
    doc["$operations"]["increment"]["count"] = json!(1);
    assert!(coll1.add_with(doc.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT).ok());

    doc.clear();
    doc["id"] = json!("2");
    doc["title"] = json!("Taz");
    doc["$operations"]["increment"]["count"] = json!(1);
    assert!(coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut res =
        search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 5, EMPTY, EMPTY, 10).get();

    assert_eq!(3 as usize, res["hits"].size());
    assert_eq!(1, res["hits"][0]["document"]["count"].i());
    assert_eq!(1, res["hits"][1]["document"]["count"].i());
    assert_eq!(1, res["hits"][2]["document"]["count"].i());

    // should support updates

    doc.clear();
    doc["id"] = json!("0");
    doc["title"] = json!("Foo");
    doc["$operations"]["increment"]["count"] = json!(3);
    assert!(coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    doc.clear();
    doc["id"] = json!("1");
    doc["title"] = json!("Bar");
    doc["$operations"]["increment"]["count"] = json!(3);
    assert!(coll1.add_with(doc.dump(), EMPLACE, "", dirty_values::COERCE_OR_REJECT).ok());

    doc.clear();
    doc["id"] = json!("2");
    doc["title"] = json!("Bar");
    doc["$operations"]["increment"]["count"] = json!(3);
    assert!(coll1.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());

    res = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 5, EMPTY, EMPTY, 10).get();

    assert_eq!(3 as usize, res["hits"].size());
    assert_eq!(4, res["hits"][0]["document"]["count"].i());
    assert_eq!(4, res["hits"][1]["document"]["count"].i());
    assert_eq!(4, res["hits"][2]["document"]["count"].i());
}

#[test]
fn HighlightOnFieldNameWithDot() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "org.title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["org.title"] = json!("Infinity Inc.");
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(coll1, "infinity", ["org.title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(1 as usize, res["hits"][0]["highlights"].size());
    assert_eq!("<mark>Infinity</mark> Inc.", res["hits"][0]["highlights"][0]["snippet"].s());

    let mut highlight =
        parse(r#"{"org.title":{"matched_tokens":["Infinity"],"snippet":"<mark>Infinity</mark> Inc."}}"#);
    assert_eq!(highlight.dump(), res["hits"][0]["highlight"].dump());

    // even if nested fields enabled, plain field names with dots should work fine

    schema = parse(
        r#"{
        "name": "coll2",
        "enable_nested_fields": true,
        "fields": [
            {"name": "org.title", "type": "string"}
        ]
    }"#,
    );

    let mut coll2 = env.create_collection_json(schema.clone()).get();
    assert!(coll2.add(doc.dump()).ok());

    res = search!(coll2, "infinity", ["org.title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(0 as usize, res["hits"][0]["highlights"].size());

    highlight = parse(r#"{"org.title":{"matched_tokens":["Infinity"],"snippet":"<mark>Infinity</mark> Inc."}}"#);
    assert_eq!(highlight.dump(), res["hits"][0]["highlight"].dump());
}

#[test]
fn SearchCutoffTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "desc", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    for i in 0..70 * 1000 {
        let mut doc = json!({});
        doc["title"] = json!("foobarbaz1");
        doc["desc"] = json!("2");
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut coll_op = search!(
        coll1,
        "foobarbar1 2",
        ["title", "desc"],
        "",
        EMPTY,
        EMPTY,
        [2],
        3,
        1,
        FREQUENCY,
        [false],
        5,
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
        1
    );

    assert!(coll_op.ok(), "{}", coll_op.error());
    assert_eq!(coll_op.get()["search_cutoff"], true);
}

#[test]
fn ExhaustiveSearchWithoutExplicitDropTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("alpha beta gamma");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("alpha");
    assert!(coll1.add(doc.dump()).ok());

    let mut exhaustive_search = true;
    let mut drop_tokens_threshold = 1;

    let mut res = search!(
        coll1,
        "alpha beta",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [false],
        drop_tokens_threshold,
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
        exhaustive_search
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());
}

#[test]
fn DropTokensLeftToRightFirst() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("alpha beta");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("beta gamma");
    assert!(coll1.add(doc.dump()).ok());

    let mut exhaustive_search = false;
    let mut drop_tokens_threshold = 1;

    let mut res = search!(
        coll1,
        "alpha beta gamma",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [false],
        drop_tokens_threshold,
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
        "left_to_right"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());

    res = search!(
        coll1,
        "alpha beta gamma",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [false],
        drop_tokens_threshold,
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
        "right_to_left"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());

    // search on both sides
    res = search!(
        coll1,
        "alpha gamma",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [false],
        drop_tokens_threshold,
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
        "both_sides:3"
    )
    .get();
    assert_eq!(2 as usize, res["hits"].size());

    // but must follow token limit
    res = search!(
        coll1,
        "alpha gamma",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [false],
        drop_tokens_threshold,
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
        "both_sides:1"
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());

    // validation checks
    let mut res_op = search!(
        coll1,
        "alpha gamma",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [false],
        drop_tokens_threshold,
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
        "all_sides"
    );
    assert!(!res_op.ok());
    assert_eq!("Invalid format for drop tokens mode.", res_op.error());

    res_op = search!(
        coll1,
        "alpha gamma",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [false],
        drop_tokens_threshold,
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
        "both_sides:x"
    );
    assert!(!res_op.ok());
    assert_eq!("Invalid format for drop tokens mode.", res_op.error());
}

#[test]
fn SearchForURL() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "url", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["url"] = json!(
        "https://www.cpf.gov.sg/member/infohub/cpf-clarifies/policy-faqs/why-interest-earned-on-cpf-life-premium-not-paid-to-beneficiaries"
    );
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(coll1, "https://www.cpf.gov.sg/member/infohub/cpf-clarifies/policy-faqs/why-interest-earned-on-cpf-life-premium-not-paid-to-beneficiaries", ["url"], "",
                             EMPTY, EMPTY, [2], 3, 1,
                             FREQUENCY, [true]).get();

    assert_eq!(1 as usize, res["hits"].size());
}

#[test]
fn CrossFieldTypoAndPrefixWithWeights() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "title", "type": "string"},
                {"name": "color", "type": "string"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Cool trousers");
    doc["color"] = json!("blue");
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(
        coll1,
        "trouzers",
        ["title", "color"],
        "",
        EMPTY,
        EMPTY,
        [2, 0],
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [2, 3]
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());

    res = search!(
        coll1,
        "trou",
        ["title", "color"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true, false],
        0,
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
        [2, 3]
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
}

#[test]
fn AnalyticsFullFirstQuery() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    env.set_search_analytics(true);
    let mut schema = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "title", "type": "string"},
                {"name": "color", "type": "string"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Cool cotton trousers");
    doc["color"] = json!("blue");
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(
        coll1,
        "co",
        ["title", "color"],
        "",
        EMPTY,
        EMPTY,
        [2, 0],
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [2, 3]
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("cool", res["request_params"]["first_q"].s());

    res = search!(
        coll1,
        "cool pants",
        ["title", "color"],
        "",
        EMPTY,
        EMPTY,
        [2, 0],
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
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [2, 3]
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("cool pants", res["request_params"]["first_q"].s());

    env.set_search_analytics(false);
}

#[test]
fn TruncateAterTopK() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    for i in -10..5 {
        let mut doc = json!({});
        doc["title"] = json!((i).to_string());
        doc["points"] = json!(i);
        assert!(coll1.add(doc.dump()).ok());
    }

    for i in 0..5 {
        let mut doc = json!({});
        doc["title"] = json!((10 + i).to_string());
        doc["points"] = json!(i);
        assert!(coll1.add(doc.dump()).ok());
    }

    /*     Values   Doc ids
           -10       0
           -9        1
           -8        2
           -7        3
           -6        4
           -5        5
           -4        6
           -3        7
           -2        8
           -1        9
           0         10, 15
           1         11, 16
           2         12, 17
           3         13, 18
           4         14, 19
    */

    let mut results = search!(coll1, "*", ["*"], "", EMPTY, EMPTY, [0]).get();
    assert_eq!(20, results["found"]);

    coll1.truncate_after_top_k("points", 15);

    results = search!(coll1, "*", ["*"], "", EMPTY, EMPTY, [0]).get();
    assert_eq!(15, results["found"]);

    let mut ids: Vec<String> =
        strs(&["19", "18", "17", "16", "15", "14", "13", "12", "11", "10", "9", "8", "7", "6", "5"]);
    for i in 0..results["hits"].size() {
        assert_eq!(ids[i], results["hits"][i]["document"]["id"]);
    }

    coll1.truncate_after_top_k("points", 11);

    results = search!(coll1, "*", ["*"], "", EMPTY, EMPTY, [0]).get();
    assert_eq!(11, results["found"]);

    ids = strs(&["19", "18", "17", "16", "15", "14", "13", "12", "11", "10", "9"]);
    for i in 0..results["hits"].size() {
        assert_eq!(ids[i], results["hits"][i]["document"]["id"]);
    }

    coll1.truncate_after_top_k("points", 5);

    results = search!(coll1, "*", ["*"], "", EMPTY, EMPTY, [0]).get();
    assert_eq!(5, results["found"]);

    ids = strs(&["19", "18", "14", "13", "12"]);
    for i in 0..results["hits"].size() {
        assert_eq!(ids[i], results["hits"][i]["document"]["id"]);
    }
}

#[test]
fn HybridSearchTextMatchInfo() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string", "infix": true},
                    {"name": "product_description", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair."
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients."
            }"#,
        ),
    ];

    env.set_model_dir(test_models_dir());

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut coll1 = collection_create_op.get();
    let mut results = search!(
        coll1,
        "natural products",
        ["product_name", "embedding"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        0,
        EMPTY
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    // It's a hybrid search with only vector match
    assert_eq!("0", results["hits"][0]["text_match_info"]["score"].s());
    assert_eq!("0", results["hits"][1]["text_match_info"]["score"].s());

    assert_eq!(0, results["hits"][0]["text_match_info"]["fields_matched"].i());
    assert_eq!(0, results["hits"][1]["text_match_info"]["fields_matched"].i());

    assert_eq!(0, results["hits"][0]["text_match_info"]["tokens_matched"].i());
    assert_eq!(0, results["hits"][1]["text_match_info"]["tokens_matched"].i());
}

#[test]
fn DisableTyposForNumericalTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ],
         "token_separators": ["-"]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("XYZ-12345678");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("XYZ-22345678");
    assert!(coll1.add(doc.dump()).ok());

    // with disabling typos for numerical tokens

    let mut res_op = search!(
        coll1,
        "XYZ-12345678",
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
        4,
        "",
        40,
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
        INT16_MAX,
        INT16_MAX,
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
        "",
        "",
        false
    );

    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1 as usize, res_op.get()["hits"].size());

    res_op = search!(
        coll1,
        "XYZ-12345678",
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
        4,
        "",
        400
    );

    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(2 as usize, res_op.get()["hits"].size());
}

#[test]
fn DisableHighlightForLongFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "description", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut description = String::new();
    for i in 0..70 * 1000 {
        description.push_str(&(format!("{}{}", randstring(4), " ")));
    }

    description.push_str(&("foobar"));

    let mut doc = json!({});
    doc["description"] = json!(description);
    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(
        coll1,
        "foobar",
        ["description"],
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
        ""
    );

    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1 as usize, res_op.get()["hits"].size());
    assert_eq!(0 as usize, res_op.get()["hits"][0]["highlight"].size());

    // if token is found within first 64K offsets, we will highlight
    description = "".to_string();
    for i in 0..1000 {
        description.push_str(&(format!("{}{}", randstring(4), " ")));
    }

    description.push_str(&(" bazinga "));

    for i in 0..70 * 1000 {
        description.push_str(&(format!("{}{}", randstring(4), " ")));
    }

    doc["description"] = json!(description);
    assert!(coll1.add(doc.dump()).ok());

    res_op = search!(
        coll1,
        "bazinga",
        ["description"],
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
        ""
    );

    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1 as usize, res_op.get()["hits"].size());
    assert_eq!(1 as usize, res_op.get()["hits"][0]["highlight"].size());
}

#[test]
fn MixedFieldUnicodeHighlight() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "mixed_highlight",
        "fields": [
            {"name": "field1", "type": "string", "stem": true},
            {"name": "field2", "type": "string"}
        ]
    }"#,
    );
    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut collection = create_op.get();
    assert!(collection.add(r#"{"field1":"Something","field2":"Küche"}"#).ok());

    let mut params = params(&[
        (&*("collection"), &*("mixed_highlight")),
        (&*("q"), &*("Küche")),
        (&*("query_by"), &*("field1,field2")),
        (&*("highlight_full_fields"), &*("field2")),
    ]);
    let orders = [("field1,field2", "true"), ("field2,field1", "true"), ("field2", "true"), ("field1,field2", "false")];
    for order in orders.iter() {
        params.insert(("query_by").to_string(), (order.0).into());
        params.insert(("prefix").to_string(), (order.1).into());
        let mut embedded_params = json!({});
        let mut result_json = String::new();
        let mut search_op = env.do_search_into(&mut params, &embedded_params, &mut result_json);
        assert!(search_op.ok(), "{}", search_op.error());
        let mut result = parse(&result_json);
        assert_eq!(1 as usize, result["hits"].size());
        let mut highlight = result["hits"][0]["highlight"]["field2"].clone();
        assert_eq!(json!(["Küche"]), highlight["matched_tokens"]);
        assert_eq!("<mark>Küche</mark>", highlight["snippet"]);
        assert_eq!("<mark>Küche</mark>", highlight["value"]);
    }

    params.insert(("q").to_string(), ("Küc").into());
    params.insert(("query_by").to_string(), ("field1,field2").into());
    params.insert(("prefix").to_string(), ("true").into());
    let mut embedded_params = json!({});
    let mut result_json = String::new();
    let mut search_op = env.do_search_into(&mut params, &embedded_params, &mut result_json);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&result_json);
    assert_eq!(1 as usize, result["hits"].size());
    let mut highlight = result["hits"][0]["highlight"]["field2"].clone();
    assert_eq!(json!(["Küc"]), highlight["matched_tokens"]);
    assert_eq!("<mark>Küc</mark>he", highlight["snippet"]);
    assert_eq!("<mark>Küc</mark>he", highlight["value"]);

    assert!(collection.add(r#"{"field1":"Something","field2":"Pre-orders"}"#).ok());
    params.insert(("q").to_string(), ("Pre-orders").into());
    search_op = env.do_search_into(&mut params, &embedded_params, &mut result_json);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&result_json);
    assert_eq!(1 as usize, result["hits"].size());
    let mut ascii_highlight = result["hits"][0]["highlight"]["field2"].clone();
    assert_eq!(json!(["Pre-orders"]), ascii_highlight["matched_tokens"]);
    assert_eq!("<mark>Pre-orders</mark>", ascii_highlight["snippet"]);
    assert_eq!("<mark>Pre-orders</mark>", ascii_highlight["value"]);
}

#[test]
fn HighlightSkippedSymbolsAndTypoBoundaries() {
    let env = Env::new();
    let schema = parse(
        r#"{"name":"highlight_boundaries","fields":[
        {"name":"field1","type":"string","stem":true},
        {"name":"text","type":"string","facet":true}]}"#,
    );
    let created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    // (text, query, token, marked)
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        ("Kü-che, next", "Küche", "Kü-che", "<mark>Kü-che</mark>, next"),
        ("hello Kü---che, next", "Küche", "Kü---che", "hello <mark>Kü---che</mark>, next"),
        ("K-üche", "Küche", "K-üche", "<mark>K-üche</mark>"),
        ("Kü-che", "Kü", "Kü", "<mark>Kü</mark>-che"),
        ("a中-che", "a中", "a中", "<mark>a中</mark>-che"),
        ("a𐐀-che", "a𐐀", "a𐐀", "<mark>a𐐀</mark>-che"),
        ("samsun", "smsu", "samsun", "<mark>samsun</mark>"),
        ("samsung", "smsu", "samsung", "<mark>samsung</mark>"),
        ("samsungx", "smsu", "sams", "<mark>sams</mark>ungx"),
        ("samsuné", "smsu", "samsuné", "<mark>samsuné</mark>"),
        ("samsun中", "smsu", "samsun中", "<mark>samsun中</mark>"),
        ("samsun😀", "smsu", "samsun😀", "<mark>samsun😀</mark>"),
    ];
    for (i, (text, query, token, marked)) in cases.into_iter().enumerate() {
        let doc = json!({"id": i.to_string(), "field1": "Something", "text": text});
        assert!(collection.add(doc.dump()).ok());
        let mut params = params(&[
            ("collection", "highlight_boundaries"),
            ("q", query),
            ("query_by", "field1,text"),
            ("filter_by", &format!("id:={i}")),
            ("highlight_full_fields", "text"),
            ("num_typos", "2"),
        ]);
        let embedded = json!({});
        let mut result_json = String::new();
        let search = env.do_search_into(&mut params, &embedded, &mut result_json);
        assert!(search.ok(), "{}", search.error());
        let result = parse(&result_json);
        assert_eq!(1, result["hits"].size(), "{text}");
        let hit = result["hits"][0].clone();
        assert_eq!(1, hit["highlights"].size(), "{text}");
        for highlight in [hit["highlight"]["text"].clone(), hit["highlights"][0].clone()] {
            assert_eq!(json!([token]), highlight["matched_tokens"], "{text}");
            assert_eq!(marked, highlight["snippet"], "{text}");
            assert_eq!(marked, highlight["value"], "{text}");
        }
    }
}

#[test]
fn HighlightTokenSettingsAndFacetPrefixes() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    for mode in ["skip", "indexed", "separator", "collection_indexed", "collection_separator"] {
        let mut text_field = json!({"name": "text", "type": "string", "facet": true});
        if mode == "indexed" {
            text_field["symbols_to_index"] = json!(["-"]);
        }
        if mode == "separator" {
            text_field["token_separators"] = json!(["-"]);
        }
        let mut schema = json!({"name": format!("{}{}", "highlight_", mode), "fields": json!([{"name": "field1", "type": "string", "stem": true}, text_field.clone()])});
        if mode == "collection_indexed" {
            schema["symbols_to_index"] = json!(["-"]);
        }
        if mode == "collection_separator" {
            schema["token_separators"] = json!(["-"]);
        }
        let mut created = env.create_collection_json(schema.clone());
        assert!(created.ok(), "{}", created.error());
        assert!(created.get().add(r#"{"field1":"Something","text":"Kü-che"}"#).ok());
        let mut params = params(&[
            (&*("collection"), &*(format!("{}{}", "highlight_", mode))),
            (&*("q"), &*("Kü")),
            (&*("query_by"), &*("field1,text")),
            (&*("highlight_full_fields"), &*("text")),
        ]);
        let mut embedded = json!({});
        let mut result_json = String::new();
        let mut search = env.do_search_into(&mut params, &embedded, &mut result_json);
        assert!(search.ok(), "{}", search.error());
        let mut result = parse(&result_json);
        assert_eq!(1 as usize, result["hits"].size());
        let mut legacy = result["hits"][0]["highlights"][0].clone();
        assert_eq!(json!(["Kü"]), legacy["matched_tokens"]);
        assert_eq!("<mark>Kü</mark>-che", legacy["snippet"]);
        assert_eq!(legacy["snippet"], legacy["value"]);
        if mode == "skip" || mode == "collection_indexed" || mode == "collection_separator" {
            let mut structured = result["hits"][0]["highlight"]["text"].clone();
            assert_eq!(json!(["Kü"]), structured["matched_tokens"]);
            assert_eq!("<mark>Kü</mark>-che", structured["snippet"]);
            assert_eq!(structured["snippet"], structured["value"]);
        }
        if mode == "skip" {
            params.insert(("q").to_string(), ("*").into());
            params.insert(("facet_by").to_string(), ("text").into());
            params.insert(("facet_query").to_string(), ("text:Küche").into());
            search = env.do_search_into(&mut params, &embedded, &mut result_json);
            assert!(search.ok(), "{}", search.error());
            result = parse(&result_json);
            assert_eq!(1 as usize, result["facet_counts"][0]["counts"].size());
            assert_eq!("<mark>Kü-che</mark>", result["facet_counts"][0]["counts"][0]["highlighted"]);
            assert!(created.get().add(r#"{"field1":"Something","text":"samsung"}"#).ok());
            params.insert(("facet_query").to_string(), ("text:smsu").into());
            search = env.do_search_into(&mut params, &embedded, &mut result_json);
            assert!(search.ok(), "{}", search.error());
            result = parse(&result_json);
            assert_eq!(1 as usize, result["facet_counts"][0]["counts"].size());
            assert_eq!("<mark>sams</mark>ung", result["facet_counts"][0]["counts"][0]["highlighted"]);
        }
    }
}

#[test]
fn StemmingEnglish() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "test",
        "fields": [
            {"name": "name", "type": "string", "stem": true}
        ]
    }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());

    let mut coll_stem = coll_stem_res.get();

    schema = parse(
        r#"{
        "name": "test2",
        "fields": [
            {"name": "name", "type": "string", "stem": false}
        ]
    }"#,
    );

    let mut coll_no_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_no_stem_res.ok(), "{}", coll_no_stem_res.error());
    let mut coll_no_stem = coll_no_stem_res.get();

    let mut doc = json!({});
    doc["name"] = json!("running");

    assert!(coll_stem.add(doc.dump()).ok());
    assert!(coll_no_stem.add(doc.dump()).ok());

    let mut stem_res = search!(coll_stem, "run", ["name"], EMPTY, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 1);
    assert!(stem_res.ok(), "{}", stem_res.error());
    assert_eq!(1 as usize, stem_res.get()["hits"].size());
    assert_eq!("running", stem_res.get()["hits"][0]["highlight"]["name"]["matched_tokens"][0].s());
    assert_eq!("<mark>running</mark>", stem_res.get()["hits"][0]["highlight"]["name"]["snippet"].s());

    let mut no_stem_res =
        search!(coll_no_stem, "run", ["name"], EMPTY, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 1);
    assert!(no_stem_res.ok(), "{}", no_stem_res.error());
    assert_eq!(0 as usize, no_stem_res.get()["hits"].size());
}

#[test]
fn StemmingEnglishWithCaps() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {
                "facet": false,
                "index": true,
                "infix": true,
                "locale": "",
                "name": "name",
                "optional": false,
                "sort": false,
                "stem": false,
                "store": true,
                "type": "string"
            },
            {
                "facet": true,
                "index": true,
                "infix": true,
                "locale": "",
                "name": "subClass",
                "optional": true,
                "sort": false,
                "stem": true,
                "store": true,
                "type": "string"
            }
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["name"] = json!("Onion Coo Usa");
    doc["subClass"] = json!("ONIONS");

    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["name"] = json!("Mccormick Onion Dip Mix");
    doc["subClass"] = json!("GRAVY/SAUCE PACKETS");

    assert!(coll1.add(doc.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![];

    let mut res =
        search!(coll1, "onions", ["subClass", "name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());
}

#[test]
fn StemmingEnglishPrefixHighlight() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {
                "facet": false,
                "index": true,
                "infix": true,
                "locale": "",
                "name": "name",
                "optional": false,
                "sort": false,
                "stem": false,
                "store": true,
                "type": "string"
            },
            {
                "facet": true,
                "index": true,
                "infix": true,
                "locale": "",
                "name": "subClass",
                "optional": true,
                "sort": false,
                "stem": true,
                "store": true,
                "type": "string"
            }
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["name"] = json!("Generic Red Onions");
    doc["subClass"] = json!("ONIONS");

    assert!(coll1.add(doc.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![];
    let mut res =
        search!(coll1, "onions", ["subClass", "name"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("Generic Red <mark>Onions</mark>", res["hits"][0]["highlight"]["name"]["snippet"].s());
    assert_eq!("<mark>ONIONS</mark>", res["hits"][0]["highlight"]["subClass"]["snippet"].s());
}

#[test]
fn StemmingEnglishHighlights() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "test",
        "fields": [
            {"name": "name", "type": "string", "stem": true}
        ]
    }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());

    let mut coll_stem = coll_stem_res.get();

    let mut doc = json!({});
    doc["name"] = json!("Running runs");

    assert!(coll_stem.add(doc.dump()).ok());

    let mut res = search!(coll_stem, "run", ["name"], EMPTY, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 1).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(2 as usize, res["hits"][0]["highlight"]["name"]["matched_tokens"].size());
    assert_eq!("Running", res["hits"][0]["highlight"]["name"]["matched_tokens"][0].s());
    assert_eq!("runs", res["hits"][0]["highlight"]["name"]["matched_tokens"][1].s());
    assert_eq!("<mark>Running</mark> <mark>runs</mark>", res["hits"][0]["highlight"]["name"]["snippet"].s());
}

#[test]
fn StemmingCyrilic() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
         "name": "words",
         "fields": [
           {"name": "word", "type": "string", "stem": true, "locale": "ru"}
         ]
       }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());
    let mut coll_stem = coll_stem_res.get();

    assert!(coll_stem.add(parse(r#"{"word": "доверенное"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "доверенные"}"#).dump()).ok());

    let mut res = search!(coll_stem, "доверенное", ["word"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(2 as usize, res["hits"].size());
}

#[test]
fn NumDroppedTokensTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("alpha beta");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("beta gamma");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("gamma delta");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("delta epsilon");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("epsilon alpha");
    assert!(coll1.add(doc.dump()).ok());

    let mut exhaustive_search = false;
    let mut drop_tokens_threshold = 5;

    let mut res = search!(
        coll1,
        "alpha zeta gamma",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        drop_tokens_threshold
    )
    .get();

    assert_eq!(4 as usize, res["hits"].size());
    assert_eq!("4", res["hits"][0]["document"]["id"].s());
    assert_eq!("epsilon alpha", res["hits"][0]["document"]["title"]);
    assert_eq!(2, res["hits"][0]["text_match_info"]["num_tokens_dropped"]);

    assert_eq!("2", res["hits"][1]["document"]["id"].s());
    assert_eq!("gamma delta", res["hits"][1]["document"]["title"]);
    assert_eq!(2, res["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    assert_eq!("1", res["hits"][2]["document"]["id"].s());
    assert_eq!("beta gamma", res["hits"][2]["document"]["title"]);
    assert_eq!(2, res["hits"][2]["text_match_info"]["num_tokens_dropped"]);

    assert_eq!("0", res["hits"][3]["document"]["id"].s());
    assert_eq!("alpha beta", res["hits"][3]["document"]["title"]);
    assert_eq!(2, res["hits"][3]["text_match_info"]["num_tokens_dropped"]);

    res = search!(
        coll1,
        "zeta theta epsilon",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        drop_tokens_threshold
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!("4", res["hits"][0]["document"]["id"].s());
    assert_eq!("epsilon alpha", res["hits"][0]["document"]["title"]);
    assert_eq!(2, res["hits"][0]["text_match_info"]["num_tokens_dropped"]);

    assert_eq!("3", res["hits"][1]["document"]["id"].s());
    assert_eq!("delta epsilon", res["hits"][1]["document"]["title"]);
    assert_eq!(2, res["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    drop_tokens_threshold = 1;
    res = search!(
        coll1,
        "alpha beta gamma",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        drop_tokens_threshold
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("alpha beta", res["hits"][0]["document"]["title"]);
    assert_eq!(1, res["hits"][0]["text_match_info"]["num_tokens_dropped"]);
}

#[test]
fn TestStemming2() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
         "name": "words",
         "fields": [
           {"name": "word", "type": "string", "stem": true }
         ]
       }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());
    let mut coll_stem = coll_stem_res.get();

    assert!(coll_stem.add(parse(r#"{"word": "Walk"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Walks"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Walked"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Walking"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Walkings"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Walker"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Walkers"}"#).dump()).ok());

    let mut res = search!(coll_stem, "Walking", ["word"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(7 as usize, res["hits"].size());
}

#[test]
fn TestStemmingWithSynonym() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let manager = env.synonym_manager();
    manager.init_store(store);
    manager.add_empty_synonym_index("index");

    let mut schema = parse(
        r#"{
         "name": "words",
         "fields": [
           {"name": "word", "type": "string", "stem": true }
         ],
         "synonym_sets": ["index"]
       }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());

    let mut coll_stem = coll_stem_res.get();

    let mut synonym_json = parse(
        r#"
        {
            "id": "id-1",
            "synonyms": ["making", "foobar"]
        }
    "#,
    );

    let mut synonym_op = manager.upsert_synonym_item("index", synonym_json);

    assert!(synonym_op.ok(), "{}", synonym_op.error());

    assert!(coll_stem.add(parse(r#"{"word": "foobar"}"#).dump()).ok());

    let mut res = search!(coll_stem, "making", ["word"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("foobar", res["hits"][0]["document"]["word"].s());
}

#[test]
fn EnsureNoDoubleStemming() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
         "name": "words",
         "fields": [
           {"name": "word", "type": "string", "stem": true }
         ]
       }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());

    let mut coll_stem = coll_stem_res.get();
    assert!(coll_stem.add(parse(r#"{"word": "oringer foobar"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "ori foobar"}"#).dump()).ok());

    let mut res = search!(coll_stem, "oringer", ["word"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("oringer foobar", res["hits"][0]["document"]["word"].s());
}

#[test]
fn TestFieldStore() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
         "name": "words",
         "fields": [
           {"name": "word_to_store", "type": "string", "store": true },
           {"name": "word_not_to_store", "type": "string", "store": false }
         ]
    }"#,
    );

    let mut coll_store_res = env.create_collection_json(schema.clone());
    assert!(coll_store_res.ok(), "{}", coll_store_res.error());

    let mut coll_store = coll_store_res.get();

    let mut doc = json!({});
    doc["word_to_store"] = json!("store");
    doc["word_not_to_store"] = json!("not store");
    assert!(coll_store.add(doc.dump()).ok());

    let mut res = search!(coll_store, "*", EMPTY, EMPTY, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 1);
    assert!(res.ok(), "{}", res.error());

    assert_eq!(1 as usize, res.get()["hits"].size());
    assert_eq!("store", res.get()["hits"][0]["document"]["word_to_store"].s());
    assert!(res.get()["hits"][0]["document"].count("word_not_to_store") == 0);
}

#[test]
fn StoreFalseNonOptionalFieldSurvivesRestart() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    // a `store: false` field is stripped before the document is written to disk. when the field is
    // also `optional: false`, the reloaded document used to fail validation and the entire
    // collection loaded 0 documents, silently, while /health stayed ok. the documents (and their
    // stored fields) must survive a restart. covers a customer-supplied vector field and a plain
    // string field, mirroring the two broken cases.
    let mut schema = parse(
        r#"{
         "name": "listings",
         "fields": [
           {"name": "title", "type": "string"},
           {"name": "embedding", "type": "float[]", "num_dim": 4, "optional": false, "store": false},
           {"name": "secret", "type": "string", "optional": false, "store": false}
         ]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();

    for i in 0..5 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "title ", (i).to_string()));
        doc["embedding"] = json!(json!([0.1, 0.2, 0.3, 0.4]));
        doc["secret"] = json!(format!("{}{}", "s", (i).to_string()));
        assert!(coll.add(doc.dump()).ok());
    }

    let mut before_op = search!(coll, "*", EMPTY, EMPTY, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 1);
    assert!(before_op.ok(), "{}", before_op.error());
    let mut before = before_op.get();
    assert_eq!(5, before["found"].i());

    // emulate restart: reload the collection from disk (cold-load path, no raft replay)
    drop(coll_op);
    drop(coll);
    drop(before);
    let mut state_dir_path = (test_tmp_path("/collection_specific_more")).to_string();
    env.restart();

    let mut coll = env.get_collection("listings").unwrap();

    let mut after_op = search!(coll, "*", EMPTY, EMPTY, EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 1);
    assert!(after_op.ok(), "{}", after_op.error());
    let mut after = after_op.get();
    assert_eq!(5, after["found"].i());
    assert_eq!(5 as usize, after["hits"].size());

    // stored field is intact, unstored fields are gone (never persisted)
    let mut doc0 = after["hits"][0]["document"].clone();
    assert_eq!(1, doc0.count("title"));
    assert_eq!(0, doc0.count("embedding"));
    assert_eq!(0, doc0.count("secret"));

    env.drop_collection("listings");
}

#[test]
fn EnableTyposForAlphaNumericalTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"}
        ],
        "symbols_to_index":["/"]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("c-136/14");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("13/14");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("(136)214");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("c136/14");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("A-136/14");
    assert!(coll1.add(doc.dump()).ok());

    let mut enable_typos_for_alpha_numerical_tokens = false;

    let mut res = search!(
        coll1,
        "c-136/14",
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
        4,
        "",
        40,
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
        INT16_MAX,
        INT16_MAX,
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
        "",
        "",
        true,
        true,
        false,
        false,
        0,
        true,
        enable_typos_for_alpha_numerical_tokens
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());

    assert_eq!("c136/14", res["hits"][0]["document"]["title"].s());
    assert_eq!("c-136/14", res["hits"][1]["document"]["title"].s());

    enable_typos_for_alpha_numerical_tokens = true.clone();

    res = search!(
        coll1,
        "c-136/14",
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
        4,
        "",
        40,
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
        INT16_MAX,
        INT16_MAX,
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
        "",
        "",
        true,
        true,
        false,
        0,
        true,
        enable_typos_for_alpha_numerical_tokens
    )
    .get();

    assert_eq!(5 as usize, res["hits"].size());

    assert_eq!("c136/14", res["hits"][0]["document"]["title"].s());
    assert_eq!("c-136/14", res["hits"][1]["document"]["title"].s());
    assert_eq!("A-136/14", res["hits"][2]["document"]["title"].s());
    assert_eq!("(136)214", res["hits"][3]["document"]["title"].s());
    assert_eq!("13/14", res["hits"][4]["document"]["title"].s());
}

#[test]
fn PopulateIncludeExcludeFields() {
    let env = Env::new();
    let schema_json = parse(
        r#"{
        "name": "Products",
        "fields": [
            {"name": "product_id", "type": "string"},
            {"name": "product_name", "type": "string", "infix": true},
            {"name": "product_description", "type": "string"},
            {"name": "product_embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}},
            {"name": "rating", "type": "int32"}
        ]
    }"#,
    );
    env.set_model_dir(test_models_dir());
    let collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for doc in [
        r#"{"product_id": "product_a", "product_name": "shampoo", "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.", "rating": "2"}"#,
        r#"{"product_id": "product_b", "product_name": "soap", "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.", "rating": "4"}"#,
    ] {
        let add_op = collection_create_op.get().add(doc);
        assert!(add_op.ok(), "{}", add_op.error());
    }
    let products_coll = collection_create_op.get();
    let schema = products_coll.c.schema();
    let output_include_fields =
        ts_engine::prune::expand(&strs(&["product_*"]), &schema.fields, schema.enable_nested_fields, false);
    for item in ["product_id", "product_name", "product_description", "product_embedding"] {
        assert!(output_include_fields.contains(item), "{item}");
    }
}

#[test]
fn IgnoreMissingQueryByFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
                "name": "test",
                "enable_nested_fields": true,
                "fields": [
                    {
                        "name": "parts",
                        "type": "object"
                    }
                ]
                }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut coll = collection_create_op.get();

    let mut add_op = coll.add(
        parse(
            r#"{
        "parts": {
            "1": {"id": "foo", "price": 10},
            "2": {"id": "bar", "price": 15},
            "3": {"id": "zip", "price": 20}
        }
    }"#,
        )
        .dump(),
    );

    assert!(add_op.ok(), "{}", add_op.error());

    let mut validate_field_names = true;

    let mut res_op = search!(
        coll,
        "foo",
        ["parts.10"],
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
        ["embedding"],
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
        INT16_MAX,
        INT16_MAX,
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
        "",
        "",
        true,
        true,
        false,
        0,
        true,
        true,
        DEFAULT_FILTER_BY_CANDIDATES,
        false,
        validate_field_names
    );

    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `parts.10` in the schema.", res_op.error());

    validate_field_names = false.clone();

    res_op = search!(
        coll,
        "foo",
        ["parts.10"],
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
        ["embedding"],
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
        INT16_MAX,
        INT16_MAX,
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
        "",
        "",
        true,
        true,
        false,
        false,
        0,
        true,
        true,
        DEFAULT_FILTER_BY_CANDIDATES,
        false,
        validate_field_names
    );

    assert!(res_op.ok(), "{}", res_op.error());

    let mut res = res_op.get();
    assert_eq!(0 as usize, res["hits"].size());
    assert_eq!(0, res["found"].i());
}

#[test]
fn IgnoreUnresolvedDollarQueryByFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{"name":"query_fields","fields":[
        {"name":"title","type":"string","infix":true},
        {"name":"description","type":"string","infix":true},
        {"name":"$present","type":"string"},
        {"name":"number","type":"int32"},
        {"name":"hidden","type":"string","index":false}
    ]}"#,
    );
    let mut created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let mut coll = created.get();
    assert!(
        coll.add(r#"{"id":"1","title":"hello","description":"other","$present":"hello","number":1,"hidden":"hello"}"#)
            .ok()
    );
    assert!(
        coll.add(r#"{"id":"2","title":"other","description":"hello","$present":"other","number":2,"hidden":"other"}"#)
            .ok()
    );
    assert!(
        coll.add(
            r#"{"id":"3","title":"helloworld","description":"xhello","$present":"other","number":3,"hidden":"other"}"#
        )
        .ok()
    );

    let search = |mut params: std::collections::BTreeMap<String, String>, result: &mut Value| {
        params.insert(("collection").to_string(), ("query_fields").into());
        let mut embedded = json!({});
        let mut output = String::new();

        let mut op = env.do_search_into(&mut params, &embedded, &mut output);
        if op.ok() {
            *result = parse(&output);
        }
        return op;
    };
    let ids = |result: Value| {
        let mut values: Vec<String> = vec![];
        for hit in result["hits"].as_array().unwrap() {
            values.push(hit["document"]["id"].s());
        }
        return values;
    };
    for q in ["hello", "*"].iter() {
        let mut ordinary = json!({});
        let mut control = search(
            params(&[(&*("q"), &*(q)), (&*("query_by"), &*("missing")), (&*("validate_field_names"), &*("false"))]),
            &mut ordinary,
        );
        assert!(control.ok(), "{}", control.error());
        for fields in ["$foo", "missing,$foo", "$foo,missing"].iter() {
            let mut result = json!({});
            let mut op = search(
                params(&[(&*("q"), &*(q)), (&*("query_by"), &*(fields)), (&*("validate_field_names"), &*("false"))]),
                &mut result,
            );
            assert!(op.ok(), "{}", op.error());
            if op.ok() {
                assert_eq!(ordinary["found"], result["found"]);
                assert_eq!(ids(ordinary.clone()), ids(result.clone()));
            }
        }
    }
    for q in ["hello", "*"].iter() {
        let mut control = json!({});
        assert!(
            search(
                params(&[(&*("q"), &*(q)), (&*("query_by"), &*("title")), (&*("validate_field_names"), &*("false"))]),
                &mut control
            )
            .ok()
        );
        for fields in ["title,$foo", "$foo,title"].iter() {
            let mut result = json!({});
            let mut op = search(
                params(&[(&*("q"), &*(q)), (&*("query_by"), &*(fields)), (&*("validate_field_names"), &*("false"))]),
                &mut result,
            );
            assert!(op.ok(), "{}", op.error());
            if op.ok() {
                assert_eq!(ids(control.clone()), ids(result.clone()));
            }
        }
    }
    // Distinct options ensure each surviving field retains its original position.
    for q in ["hello", "hell", "helo", "ello"].iter() {
        let mut base = params(&[
            (&*("q"), &*(q)),
            (&*("query_by"), &*("title,description")),
            (&*("query_by_weights"), &*("10,1")),
            (&*("num_typos"), &*("0,1")),
            (&*("prefix"), &*("false,true")),
            (&*("infix"), &*("off,always")),
            (&*("validate_field_names"), &*("false")),
        ]);
        let mut control = json!({});
        let mut control_op = search(base.clone(), &mut control);
        assert!(control_op.ok(), "{}", control_op.error());
        for position in 0..3 {
            let mut params = base.clone();
            if position == 0 {
                params.insert(("query_by").to_string(), ("$foo,title,description").into());
                params.insert(("query_by_weights").to_string(), ("3,10,1").into());
                params.insert(("num_typos").to_string(), ("2,0,1").into());
                params.insert(("prefix").to_string(), ("true,false,true").into());
                params.insert(("infix").to_string(), ("always,off,always").into());
            } else if position == 1 {
                params.insert(("query_by").to_string(), ("title,$foo,description").into());
                params.insert(("query_by_weights").to_string(), ("10,3,1").into());
                params.insert(("num_typos").to_string(), ("0,2,1").into());
                params.insert(("prefix").to_string(), ("false,true,true").into());
                params.insert(("infix").to_string(), ("off,always,always").into());
            } else {
                params.insert(("query_by").to_string(), ("title,description,$foo").into());
                params.insert(("query_by_weights").to_string(), ("10,1,3").into());
                params.insert(("num_typos").to_string(), ("0,1,2").into());
                params.insert(("prefix").to_string(), ("false,true,true").into());
                params.insert(("infix").to_string(), ("off,always,always").into());
            }
            let mut result = json!({});
            let mut op = search(params.clone(), &mut result);
            assert!(op.ok(), "{}", op.error());
            if op.ok() {
                assert_eq!(ids(control.clone()), ids(result.clone()));
            }
        }
    }
    // Isolate prefix matching from infix and typo matching.
    let mut prefix_params = params(&[
        (&*("q"), &*("hell")),
        (&*("query_by"), &*("title,description")),
        (&*("num_typos"), &*("0,0")),
        (&*("prefix"), &*("false,true")),
        (&*("infix"), &*("off,off")),
        (&*("validate_field_names"), &*("false")),
    ]);
    let mut prefix_control = json!({});
    let mut no_prefix = json!({});
    let mut prefix_op = search(prefix_params.clone(), &mut prefix_control);
    assert!(prefix_op.ok(), "{}", prefix_op.error());
    prefix_params.insert(("prefix").to_string(), ("false,false").into());
    let mut no_prefix_op = search(prefix_params.clone(), &mut no_prefix);
    assert!(no_prefix_op.ok(), "{}", no_prefix_op.error());
    assert_eq!((strs(&["2"])), ids(prefix_control.clone()));
    assert!(ids(no_prefix.clone()).empty());
    for position in 0..3 {
        let mut params = prefix_params.clone();
        if position == 0 {
            params.insert(("query_by").to_string(), ("$foo,title,description").into());
            params.insert(("prefix").to_string(), ("false,false,true").into());
        } else if position == 1 {
            params.insert(("query_by").to_string(), ("title,$foo,description").into());
            params.insert(("prefix").to_string(), ("false,false,true").into());
        } else {
            params.insert(("query_by").to_string(), ("title,description,$foo").into());
            params.insert(("prefix").to_string(), ("false,true,false").into());
        }
        params.insert(("num_typos").to_string(), ("0,0,0").into());
        params.insert(("infix").to_string(), ("off,off,off").into());
        let mut result = json!({});
        let mut op = search(params.clone(), &mut result);
        assert!(op.ok(), "{}", op.error());
        if op.ok() {
            assert_eq!(ids(prefix_control.clone()), ids(result.clone()));
        }
    }
    let mut result = json!({});
    let mut present = search(
        params(&[(&*("q"), &*("hello")), (&*("query_by"), &*("$present")), (&*("validate_field_names"), &*("false"))]),
        &mut result,
    );
    assert!(present.ok(), "{}", present.error());
    assert_eq!((strs(&["1"])), ids(result.clone()));
    for validation in ["true", "default"].iter() {
        let mut params = params(&[(&*("q"), &*("hello")), (&*("query_by"), &*("$foo"))]);
        if *validation != "default" {
            params.insert("validate_field_names".to_string(), validation.to_string());
        }
        let mut op = search(params.clone(), &mut result);
        assert!(!op.ok());
        assert_eq!(404, op.code());
    }
    for fields in ["id", "number", "hidden", "$Customers(customer_name)"].iter() {
        let mut op = search(
            params(&[(&*("q"), &*("hello")), (&*("query_by"), &*(fields)), (&*("validate_field_names"), &*("false"))]),
            &mut result,
        );
        assert!(!op.ok());
        assert_eq!(400, op.code());
        if (fields).to_string() == "$Customers(customer_name)" {
            assert_eq!("Query by reference is not yet supported.", op.error());
        }
    }
}

#[test]
fn CheckForSchemaAlterStatus() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
                "name": "test",
                "enable_nested_fields": true,
                "fields": [
                    {
                        "name": "parts",
                        "type": "object"
                    }
                ]
                }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut coll = collection_create_op.get();
    let mut sop = coll.get_alter_schema_status();
    assert!(!sop.ok()); // no alter in progress
    assert_eq!("No active alter operation running.", sop.error()); // no alter in progress
}

#[test]
fn StemmingDictionary() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
         "name": "titles",
         "fields": [
           {"name": "title", "type": "string", "stem_dictionary": "set1" }
         ]
       }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());

    let mut coll_stem = coll_stem_res.get();

    let mut json_line = ("{\"word\": \"people\", \"root\":\"person\"}").to_string();
    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back(json_line);

    assert!(env.stemmer_manager().upsert_stemming_dictionary("set1", &json_lines).ok());

    schema = parse(
        r#"{
         "name": "titles_no_stem",
         "fields": [
           {"name": "title", "type": "string" }
         ]
       }"#,
    );

    let mut coll_no_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_no_stem_res.ok(), "{}", coll_no_stem_res.error());

    let mut coll_no_stem = coll_no_stem_res.get();

    let mut doc = json!({});
    doc["title"] = json!("people of america");
    assert!(coll_stem.add(doc.dump()).ok());

    let mut results = search!(coll_stem, "person", ["title"], "", EMPTY, sort_fields, [0]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("people of america", results["hits"][0]["document"]["title"].s());

    results = search!(coll_no_stem, "person", ["title"], "", EMPTY, sort_fields, [0]).get();
    assert_eq!(0 as usize, results["hits"].size());
}

#[test]
fn StemmingDictionaryBasics() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    env.stemmer_manager().delete_all_stemming_dictionaries();

    let mut json_line = ("{\"word\": \"people\", \"root\":\"person\"}").to_string();
    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back(json_line);

    //add dictionary set
    assert!(env.stemmer_manager().upsert_stemming_dictionary("set1", &json_lines).ok());

    //get dictionary set
    let mut dictionary = json!({});
    assert!(env.stemmer_manager().get_stemming_dictionary("set1", &mut dictionary));
    assert_eq!("set1", dictionary["id"]);
    assert_eq!(1 as usize, dictionary["words"].size());
    assert_eq!("people", dictionary["words"][0]["word"]);
    assert_eq!("person", dictionary["words"][0]["root"]);

    //add another dictionary set and get
    json_lines.clear();
    json_line = "{\"word\": \"qualities\", \"root\":\"quality\"}".to_string();
    json_lines.push_back(json_line);
    assert!(env.stemmer_manager().upsert_stemming_dictionary("set2", &json_lines).ok());

    assert!(env.stemmer_manager().get_stemming_dictionary("set2", &mut dictionary));
    assert_eq!("set2", dictionary["id"]);
    assert_eq!(1 as usize, dictionary["words"].size());
    assert_eq!("qualities", dictionary["words"][0]["word"]);
    assert_eq!("quality", dictionary["words"][0]["root"]);

    //add another line to same set and get
    json_lines.clear();
    json_line = "{\"word\": \"mangoes\", \"root\":\"mango\"}".to_string();
    json_lines.push_back(json_line);
    assert!(env.stemmer_manager().upsert_stemming_dictionary("set2", &json_lines).ok());

    assert!(env.stemmer_manager().get_stemming_dictionary("set2", &mut dictionary));
    assert_eq!("set2", dictionary["id"]);
    assert_eq!(2 as usize, dictionary["words"].size());
    assert_eq!("qualities", dictionary["words"][0]["word"]);
    assert_eq!("quality", dictionary["words"][0]["root"]);
    assert_eq!("mangoes", dictionary["words"][1]["word"]);
    assert_eq!("mango", dictionary["words"][1]["root"]);

    //get all dictionary sets
    let mut dictionary_sets = json!({});
    env.stemmer_manager().get_stemming_dictionaries(&mut dictionary_sets);
    assert_eq!(2 as usize, dictionary_sets["dictionaries"].size());
    assert_eq!("set1", dictionary_sets["dictionaries"][0].s());
    assert_eq!("set2", dictionary_sets["dictionaries"][1].s());

    //del dictionary set and get
    dictionary_sets.clear();
    env.stemmer_manager().del_stemming_dictionary("set2");
    env.stemmer_manager().get_stemming_dictionaries(&mut dictionary_sets);
    assert_eq!(1 as usize, dictionary_sets["dictionaries"].size());
    assert_eq!("set1", dictionary_sets["dictionaries"][0].s());
}

#[test]
fn StemmingDictionaryEmpty() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    env.stemmer_manager().delete_all_stemming_dictionaries();
    let mut dictionary_sets = json!({});
    env.stemmer_manager().get_stemming_dictionaries(&mut dictionary_sets);
    assert_eq!(0 as usize, dictionary_sets["dictionaries"].size());
    assert!(dictionary_sets["dictionaries"].is_array());
}

#[test]
fn ReloadStemmingDictionaryOnRestart() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    env.stemmer_manager().delete_all_stemming_dictionaries();

    let mut json_line = ("{\"word\": \"people\", \"root\":\"person\"}").to_string();
    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back(json_line);

    //add dictionary set
    assert!(env.stemmer_manager().upsert_stemming_dictionary("set1", &json_lines).ok());

    //get dictionary set
    let mut dictionary = json!({});
    assert!(env.stemmer_manager().get_stemming_dictionary("set1", &mut dictionary));
    assert_eq!("set1", dictionary["id"]);
    assert_eq!(1 as usize, dictionary["words"].size());
    assert_eq!("people", dictionary["words"][0]["word"]);
    assert_eq!("person", dictionary["words"][0]["root"]);

    //dispose collection manager and reload all stemming dictionaries
    let mut state_dir_path = (test_tmp_path("/collection_specific_more")).to_string();
    env.restart();

    assert!(env.stemmer_manager().get_stemming_dictionary("set1", &mut dictionary));
    assert_eq!("set1", dictionary["id"]);
    assert_eq!(1 as usize, dictionary["words"].size());
    assert_eq!("people", dictionary["words"][0]["word"]);
    assert_eq!("person", dictionary["words"][0]["root"]);

    env.drop_collection("coll1");
}

#[test]
fn ReloadMergedStemmingDictionaryOnRestart() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    env.stemmer_manager().delete_all_stemming_dictionaries();

    let mut json_lines: Vec<String> =
        strs(&["{\"word\": \"people\", \"root\":\"person\"}", "{\"word\": \"children\", \"root\":\"child\"}"]);

    assert!(env.stemmer_manager().upsert_stemming_dictionary("set1", &json_lines).ok());

    json_lines = strs(&["{\"word\": \"geese\", \"root\":\"goose\"}"]);

    assert!(env.stemmer_manager().upsert_stemming_dictionary("set1", &json_lines).ok());

    let mut state_dir_path = (test_tmp_path("/collection_specific_more")).to_string();
    env.restart();

    let mut dictionary = json!({});
    assert!(env.stemmer_manager().get_stemming_dictionary("set1", &mut dictionary));
    assert_eq!("set1", dictionary["id"]);
    assert_eq!(3 as usize, dictionary["words"].size());

    let mut words_to_roots: std::collections::BTreeMap<String, String> = Default::default();
    for word_obj in dictionary["words"].iter() {
        words_to_roots.insert((word_obj["word"].s()).to_string(), (word_obj["root"].s()).into());
    }

    assert_eq!("person", words_to_roots["people"]);
    assert_eq!("child", words_to_roots["children"]);
    assert_eq!("goose", words_to_roots["geese"]);
}

#[test]
fn StemmingNonCyrilic() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
         "name": "swedish_words",
         "fields": [
           {"name": "word", "type": "string", "stem": true, "locale": "sv"}
         ]
       }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());
    let mut coll_stem = coll_stem_res.get();

    assert!(coll_stem.add(parse(r#"{"word": "Tomat"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Tomater"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Tomatsoppa"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Ost"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Osten"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Ostar"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"word": "Ostsås"}"#).dump()).ok());

    let mut res = search!(coll_stem, "Tomater", ["word"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!("Tomater", res["hits"][0]["document"]["word"].s());
    assert_eq!("Tomatsoppa", res["hits"][1]["document"]["word"].s());

    res = search!(coll_stem, "tomat", ["word"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(3 as usize, res["hits"].size());
    assert_eq!("Tomat", res["hits"][0]["document"]["word"].s());
    assert_eq!("Tomatsoppa", res["hits"][1]["document"]["word"].s());
    assert_eq!("Tomater", res["hits"][2]["document"]["word"].s());

    res = search!(coll_stem, "Ostar", ["word"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(4 as usize, res["hits"].size());
}

#[test]
fn StemmingPhraseSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
         "name": "titles",
         "fields": [
           {"name": "title", "type": "string", "stem_dictionary": "set1"}
         ]
       }"#,
    );

    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());

    let mut coll1 = coll_stem_res.get();

    let mut json_line = ("{\"word\": \"achievements\", \"root\":\"achievement\"}").to_string();
    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back(json_line);

    assert!(env.stemmer_manager().upsert_stemming_dictionary("set1", &json_lines).ok());

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Achievements of Stark Industries"]),
        strs(&["Achievement of Avengers"]),
        strs(&["Achievement of Shield"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        assert!(coll1.add(doc.dump()).ok());
    }

    //without phrase search
    let mut results =
        search!(coll1, r#"achievements of"#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    // with phrase search
    results =
        search!(coll1, r#"" achievements of ""#, ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 10).get();
    // Deviation (typesense#2672): a phrase's words are stemmed as the field stems, so it matches all three; v31
    // found none, not even the title that reads "Achievements of".
    assert_eq!(3 as usize, results["hits"].size());
}

#[test]
fn StemmingWithDroppingTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
             "name": "test",
             "fields": [ {"name": "content", "type": "string", "stem": true } ]
          }"#,
    );
    let mut coll_stem_res = env.create_collection_json(schema.clone());
    assert!(coll_stem_res.ok(), "{}", coll_stem_res.error());

    let mut coll_stem = coll_stem_res.get();

    assert!(coll_stem.add(parse(r#"{"content": "gardening tools"}"#).dump()).ok());
    assert!(coll_stem.add(parse(r#"{"content": "gardening supply"}"#).dump()).ok());

    let mut search_res =
        search!(coll_stem, "garden tools", ["content"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, search_res["hits"].size());
    assert_eq!("gardening tools", search_res["hits"][0]["document"]["content"].s());

    search_res =
        search!(coll_stem, "garden tools", ["content"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(2 as usize, search_res["hits"].size());
    assert_eq!("gardening tools", search_res["hits"][0]["document"]["content"].s());
    assert_eq!("gardening supply", search_res["hits"][1]["document"]["content"].s());
}

#[test]
fn StemmingRemoveDocLeavesNoStalePostings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "stem_remove",
        "fields": [
            {"name": "title", "type": "string", "stem": true}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "Blue Jeans"}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "Red Jeans"}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "Denim Jean"}"#).dump()).ok());

    let mut res = search!(coll, "jeans", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(3, res["found"].i());
    assert_eq!(3 as usize, res["hits"].size());

    assert!(coll.remove("1").ok());

    // "jeans" is indexed under its stem "jean", so removal must clean that posting list
    let mut stem_token = ("jean").to_string();
    let leaf = coll.get_token_leaf("title", &stem_token);
    assert!(leaf.is_some());
    assert_eq!(2, leaf.as_ref().unwrap().num_ids());

    res = search!(coll, "jeans", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(2, res["found"].i());
    assert_eq!(2 as usize, res["hits"].size());

    // control: raw token already equals its stem
    assert!(coll.remove("2").ok());

    res = search!(coll, "jeans", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, res["found"].i());
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn StemmingUpdateDocLeavesNoStalePostings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "stem_update",
        "fields": [
            {"name": "title", "type": "string", "stem": true}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "running shoes"}"#).dump()).ok());

    let mut res = search!(coll, "run", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, res["found"].i());

    assert!(
        coll.add_with(
            parse(r#"{"id": "0", "title": "walking shoes"}"#).dump(),
            UPDATE,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );

    res = search!(coll, "run", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(0, res["found"].i());
    assert_eq!(0 as usize, res["hits"].size());

    res = search!(coll, "walk", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, res["found"].i());
    assert_eq!(1 as usize, res["hits"].size());
}

#[test]
fn StemmingRemoveDocArrayFieldLeavesNoStalePostings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "stem_remove_arr",
        "fields": [
            {"name": "tags", "type": "string[]", "stem": true}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    assert!(coll.add(parse(r#"{"id": "0", "tags": ["blue jeans"]}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "tags": ["red jeans"]}"#).dump()).ok());

    let mut res = search!(coll, "jeans", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(2, res["found"].i());

    assert!(coll.remove("1").ok());

    let mut stem_token = ("jean").to_string();
    let leaf = coll.get_token_leaf("tags", &stem_token);
    assert!(leaf.is_some());
    assert_eq!(1, leaf.as_ref().unwrap().num_ids());

    res = search!(coll, "jeans", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, res["found"].i());
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn StemmingDictionaryRemoveDocLeavesNoStalePostings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back("{\"word\": \"trousers\", \"root\": \"pant\"}");
    assert!(env.stemmer_manager().upsert_stemming_dictionary("stale_posting_stems", &json_lines).ok());

    let mut schema = parse(
        r#"{
        "name": "stem_remove_dict",
        "fields": [
            {"name": "title", "type": "string", "stem_dictionary": "stale_posting_stems"}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "blue trousers"}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "red trousers"}"#).dump()).ok());

    let mut res = search!(coll, "pant", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(2, res["found"].i());

    assert!(coll.remove("1").ok());

    let mut root_token = ("pant").to_string();
    let leaf = coll.get_token_leaf("title", &root_token);
    assert!(leaf.is_some());
    assert_eq!(1, leaf.as_ref().unwrap().num_ids());

    res = search!(coll, "pant", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, res["found"].i());
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn FieldLevelSymbolsToIndexRemoveDocLeavesNoStalePostings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "field_symbols_remove",
        "fields": [
            {"name": "title", "type": "string", "symbols_to_index": ["-"]}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "t-shirt blue"}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "t-shirt red"}"#).dump()).ok());

    let mut res = search!(coll, "t-shirt", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(2, res["found"].i());

    assert!(coll.remove("1").ok());

    // removal must tokenize with the field-level symbols, else it computes "tshirt"
    // and misses the "t-shirt" leaf
    let mut token = ("t-shirt").to_string();
    let leaf = coll.get_token_leaf("title", &token);
    assert!(leaf.is_some());
    assert_eq!(1, leaf.as_ref().unwrap().num_ids());

    res = search!(coll, "t-shirt", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, res["found"].i());
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn FieldLevelTokenSeparatorsRemoveDocLeavesNoStalePostings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "field_separators_remove",
        "fields": [
            {"name": "tags", "type": "string[]", "token_separators": ["-"]}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    assert!(coll.add(parse(r#"{"id": "0", "tags": ["space-ship alpha"]}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "tags": ["space-ship beta"]}"#).dump()).ok());

    let mut res = search!(coll, "space", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(2, res["found"].i());

    assert!(coll.remove("1").ok());

    // removal must split on the field-level separator, else it computes "spaceship"
    // and leaves "space"/"ship" postings stale
    let mut token = ("space").to_string();
    let leaf = coll.get_token_leaf("tags", &token);
    assert!(leaf.is_some());
    assert_eq!(1, leaf.as_ref().unwrap().num_ids());

    res = search!(coll, "space", ["tags"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1, res["found"].i());
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn CustomStemmingDictionaryOverridesDeEnLocale() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "custom_stemming_test",
        "fields": [
          {"name": "title_de_en", "type": "string", "locale": "de_en", "stem_dictionary": "absurd_stems"},
          {"name": "title_en", "type": "string", "locale": "en", "stem": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back("{\"word\": \"running\", \"root\": \"foo\"}");
    json_lines.push_back("{\"word\": \"walking\", \"root\": \"bar\"}");
    json_lines.push_back("{\"word\": \"playing\", \"root\": \"baz\"}");
    json_lines.push_back("{\"word\": \"swimming\", \"root\": \"qux\"}");
    json_lines.push_back("{\"word\": \"dancing\", \"root\": \"xyz\"}");

    assert!(env.stemmer_manager().upsert_stemming_dictionary("absurd_stems", &json_lines).ok());

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["title_de_en"] = json!("running");
    doc1["title_en"] = json!("running");
    assert!(coll.add(doc1.dump()).ok());

    let mut doc2 = json!({});
    doc2["id"] = json!("2");
    doc2["title_de_en"] = json!("walking");
    doc2["title_en"] = json!("walking");
    assert!(coll.add(doc2.dump()).ok());

    let mut doc3 = json!({});
    doc3["id"] = json!("3");
    doc3["title_de_en"] = json!("playing");
    doc3["title_en"] = json!("playing");
    assert!(coll.add(doc3.dump()).ok());

    let mut doc4 = json!({});
    doc4["id"] = json!("4");
    doc4["title_de_en"] = json!("swimming");
    doc4["title_en"] = json!("swimming");
    assert!(coll.add(doc4.dump()).ok());

    let mut doc5 = json!({});
    doc5["id"] = json!("5");
    doc5["title_de_en"] = json!("dancing");
    doc5["title_en"] = json!("dancing");
    assert!(coll.add(doc5.dump()).ok());

    let mut res = search!(coll, "foo", ["title_de_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());

    res = search!(coll, "bar", ["title_de_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("2", res["hits"][0]["document"]["id"].s());

    res = search!(coll, "baz", ["title_de_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("3", res["hits"][0]["document"]["id"].s());

    res = search!(coll, "qux", ["title_de_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("4", res["hits"][0]["document"]["id"].s());

    res = search!(coll, "xyz", ["title_de_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("5", res["hits"][0]["document"]["id"].s());

    env.drop_collection("custom_stemming_test");
}

#[test]
fn PhraseQueryHighlightingShouldNotHighlightPartialMatches() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![field!("text", field_types::STRING, false)];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["text"] = json!("Thank you for being here. You are good");
    assert!(coll1.add(doc1.dump()).ok());

    let mut doc2 = json!({});
    doc2["id"] = json!("2");
    doc2["text"] = json!("Thank him first. Thank you later");
    assert!(coll1.add(doc2.dump()).ok());

    let mut doc3 = json!({});
    doc3["id"] = json!("3");
    doc3["text"] = json!("Thank him first");
    assert!(coll1.add(doc3.dump()).ok());

    let mut results = search!(
        coll1,
        "\"Thank you\"",
        ["text"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        "text",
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
        fallback,
        1000
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    let mut snippet1 = (results["hits"][1]["highlights"][0]["snippet"].s()).to_string();

    assert!(snippet1.contains("<mark>Thank</mark> <mark>you</mark> for being here. You are good"));

    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    let mut snippet2 = (results["hits"][0]["highlights"][0]["snippet"].s()).to_string();

    assert!(snippet2.contains("Thank him first. <mark>Thank</mark> <mark>you</mark> later"));

    env.drop_collection("coll1");
}

#[test]
fn SingleTokenPhraseQueryShouldHighlightExactMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![field!("speechText", field_types::STRING, false)];
    let mut coll1 = env.create_collection("single_token_phrase_highlight", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["speechText"] = json!("AddLife");
    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "\"addlife\"",
        ["speechText"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        "speechText",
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
        fallback,
        1000
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("speechText", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("<mark>AddLife</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    env.drop_collection("single_token_phrase_highlight");
}

#[test]
fn PhraseQueryHighlightShouldUseExactPhraseTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![field!("textContent", field_types::STRING, false)];
    let mut coll1 = env.create_collection("phrase_highlight_exact_tokens", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["textContent"] = json!("The value of the share. Earnings per share (EPS) are calculated.");
    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "\"earnings per share\"",
        ["textContent"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        "textContent",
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
        fallback,
        1000
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("textContent", results["hits"][0]["highlights"][0]["field"].s());

    let mut snippet = (results["hits"][0]["highlights"][0]["snippet"].s()).to_string();
    assert_ne!(snippet.find("<mark>Earnings</mark> <mark>per</mark> <mark>share</mark>"), None);
    assert_eq!(snippet.find("<mark>share</mark> . <mark>Earnings</mark>"), None);

    env.drop_collection("phrase_highlight_exact_tokens");
}

#[test]
fn PhraseQueryHighlightingInNestedFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "education", "type": "object[]"},
            {"name": "education.school", "type": "string[]"},
            {"name": "summary", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    // document 1: phrase at start of nested field only
    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["education"] = json!(json!([]));
    let mut edu1 = json!({});
    edu1["school"] = json!("Harvard Business School");
    edu1["degree_name"] = json!("MBA");
    doc1["education"].push_back(edu1);
    doc1["summary"] = json!("I grow businesses and develop creative strategies");
    assert!(coll1.add(doc1.dump()).ok());

    // document 2: phrase in flat field only (works correctly)
    let mut doc2 = json!({});
    doc2["id"] = json!("2");
    doc2["education"] = json!(json!([]));
    let mut edu2 = json!({});
    edu2["school"] = json!("Duke University");
    edu2["degree_name"] = json!("BA");
    doc2["education"].push_back(edu2);
    doc2["summary"] = json!("Eric holds an MBA from Harvard Business School and a B.A. in Economics");
    assert!(coll1.add(doc2.dump()).ok());

    // document 3: phrase in both nested and flat fields, with non-matching nested entry
    let mut doc3 = json!({});
    doc3["id"] = json!("3");
    doc3["education"] = json!(json!([]));
    let mut edu3 = json!({});
    edu3["school"] = json!("Harvard Business School");
    edu3["degree_name"] = json!("MBA");
    doc3["education"].push_back(edu3);
    let mut edu3b = json!({});
    edu3b["school"] = json!("Duke University");
    edu3b["degree_name"] = json!("BA");
    doc3["education"].push_back(edu3b);
    doc3["summary"] = json!("Eric holds an MBA from Harvard Business School and a B.A. in Economics");
    assert!(coll1.add(doc3.dump()).ok());

    // document 4: phrase in middle of nested field text (like "Northwestern University & Harvard Business School")
    let mut doc4 = json!({});
    doc4["id"] = json!("4");
    doc4["education"] = json!(json!([]));
    let mut edu4 = json!({});
    edu4["school"] = json!("Harvard Business School");
    edu4["degree_name"] = json!("MBA");
    doc4["education"].push_back(edu4);
    let mut edu4b = json!({});
    edu4b["school"] = json!("Northwestern University & Harvard Business School");
    edu4b["degree_name"] = json!("BS");
    doc4["education"].push_back(edu4b);
    let mut edu4c = json!({});
    edu4c["school"] = json!("MIT");
    edu4c["degree_name"] = json!("PhD");
    doc4["education"].push_back(edu4c);
    doc4["summary"] = json!("I am a business leader with experience in technology");
    assert!(coll1.add(doc4.dump()).ok());

    // document 5: phrase in flat field, no phrase in nested fields
    let mut doc5 = json!({});
    doc5["id"] = json!("5");
    doc5["education"] = json!(json!([]));
    let mut edu5 = json!({});
    edu5["school"] = json!("Stanford University");
    edu5["degree_name"] = json!("MS");
    doc5["education"].push_back(edu5);
    let mut edu5b = json!({});
    edu5b["school"] = json!("Yale University");
    edu5b["degree_name"] = json!("BA");
    doc5["education"].push_back(edu5b);
    doc5["summary"] = json!("John earned an MBA from Harvard Business School, and a B.S., summa cum laude");
    assert!(coll1.add(doc5.dump()).ok());

    // document 6: multiple nested entries with phrase, phrase in different positions
    let mut doc6 = json!({});
    doc6["id"] = json!("6");
    doc6["education"] = json!(json!([]));
    let mut edu6 = json!({});
    edu6["school"] = json!("Harvard Business School");
    edu6["degree_name"] = json!("MBA");
    doc6["education"].push_back(edu6);
    let mut edu6b = json!({});
    edu6b["school"] = json!("Northwestern University & Harvard Business School");
    edu6b["degree_name"] = json!("BS");
    doc6["education"].push_back(edu6b);
    let mut edu6c = json!({});
    edu6c["school"] = json!("Harvard Business School Online");
    edu6c["degree_name"] = json!("Certificate");
    doc6["education"].push_back(edu6c);
    doc6["summary"] = json!("John earned an MBA from Harvard Business School, and a B.S., summa cum laude");
    assert!(coll1.add(doc6.dump()).ok());

    let mut results = search!(
        coll1,
        "\"harvard business school\"",
        ["education.school", "summary"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        6000 * 1000,
        4,
        7,
        fallback,
        1000
    )
    .get();

    assert_eq!(6 as usize, results["hits"].size());

    // document 1: phrase at start of nested field only
    let mut hit1 = find_doc_by_id(&results, "1");
    assert!(!hit1.empty());
    assert!(hit1.contains(&"highlight"));
    assert!(hit1["highlight"].count("education") > 0);
    assert!((hit1["highlight"]["education"].size()) >= (1));
    assert!(hit1["highlight"]["education"][0].count("school") > 0);
    let mut school1 = hit1["highlight"]["education"][0]["school"].clone();
    assert!(school1.contains(&"matched_tokens"));
    assert!((school1["matched_tokens"].size()) >= (3));

    // document 2: phrase in flat field only
    let mut hit2 = find_doc_by_id(&results, "2");
    assert!(!hit2.empty());
    assert!(hit2.contains(&"highlights"));
    assert!((hit2["highlights"].size()) > (0));
    let mut snippet2 = (hit2["highlights"][0]["snippet"].s()).to_string();
    assert!(snippet2.contains("<mark>Harvard</mark>"));
    assert!(snippet2.contains("<mark>Business</mark>"));
    assert!(snippet2.contains("<mark>School</mark>"));

    // document 3: phrase in both nested and flat fields
    let mut hit3 = find_doc_by_id(&results, "3");
    assert!(!hit3.empty());

    // should have highlight for summary in highlights array (flat field)
    assert!(hit3.contains(&"highlights"));
    assert!((hit3["highlights"].size()) > (0));
    assert_eq!(hit3["highlights"][0]["field"], "summary");
    let mut snippet3 = (hit3["highlights"][0]["snippet"].s()).to_string();
    assert!(snippet3.contains("<mark>Harvard</mark>"));
    assert!(snippet3.contains("<mark>Business</mark>"));
    assert!(snippet3.contains("<mark>School</mark>"));

    // should have highlight for education.school in highlight object (nested field)
    assert!(hit3.contains(&"highlight"));
    assert!(hit3["highlight"].count("education") > 0);
    let mut edu3_hit = hit3["highlight"]["education"].clone();
    assert_eq!(edu3_hit.size(), 2);

    // first entry (Harvard Business School)
    assert!(edu3_hit[0].count("school") > 0);
    assert!(edu3_hit[0]["school"].count("matched_tokens") > 0);
    assert!((edu3_hit[0]["school"]["matched_tokens"].size()) >= (3));

    // second entry (Duke University)
    assert!(edu3_hit[1].count("school") > 0);
    if edu3_hit[1]["school"].count("matched_tokens") > 0 {
        assert_eq!(edu3_hit[1]["school"]["matched_tokens"].size(), 0);
    }

    // document 4: phrase in nested field with phrase in middle of text ("Northwestern University & Harvard Business School")
    // should highlight BOTH matching entries: "Harvard Business School" AND "Northwestern University & Harvard Business School"
    let mut hit4 = find_doc_by_id(&results, "4");
    assert!(!hit4.empty());
    assert!(hit4.contains(&"highlight"));
    assert!(hit4["highlight"].count("education") > 0);
    let mut edu4_hit = hit4["highlight"]["education"].clone();
    assert_eq!(edu4_hit.size(), 3);

    // Check that first two entries have matched_tokens (Harvard Business School entries)
    assert!(edu4_hit[0].count("school") > 0);
    assert!(edu4_hit[0]["school"].count("matched_tokens") > 0);
    assert!((edu4_hit[0]["school"]["matched_tokens"].size()) >= (3));

    assert!(edu4_hit[1].count("school") > 0);
    assert!(edu4_hit[1]["school"].count("matched_tokens") > 0);
    assert!((edu4_hit[1]["school"]["matched_tokens"].size()) >= (3));

    // verify snippets contain the phrase
    if edu4_hit[0]["school"].count("snippet") > 0 {
        let mut snippet1 = (edu4_hit[0]["school"]["snippet"].s()).to_string();
        assert!(snippet1.contains("<mark>Harvard</mark>"));
    }
    if edu4_hit[1]["school"].count("snippet") > 0 {
        let mut snippet2 = (edu4_hit[1]["school"]["snippet"].s()).to_string();
        assert!(snippet2.contains("<mark>Harvard</mark>") || snippet2.contains("Northwestern"));
    }

    // 3rd entry (MIT) should have empty matched_tokens
    if edu4_hit[2].count("school") > 0 && edu4_hit[2]["school"].count("matched_tokens") > 0 {
        assert_eq!(edu4_hit[2]["school"]["matched_tokens"].size(), 0);
    }

    // document 5: phrase in flat field only, no phrase in nested fields
    let mut hit5 = find_doc_by_id(&results, "5");
    assert!(!hit5.empty());
    assert!(hit5.contains(&"highlights"));
    assert!((hit5["highlights"].size()) > (0));

    // verify summary highlight exists (check first highlight, assuming it's summary)
    assert_eq!(hit5["highlights"][0]["field"], "summary");
    let mut snippet5 = (hit5["highlights"][0]["snippet"].s()).to_string();
    assert!(snippet5.contains("<mark>Harvard</mark>"));
    assert!(snippet5.contains("<mark>Business</mark>"));
    assert!(snippet5.contains("<mark>School</mark>"));

    // should NOT have highlight object for education (no matches in nested fields)
    if hit5.contains(&"highlight") && hit5["highlight"].count("education") > 0 {
        assert_eq!(hit5["highlight"]["education"].size(), 0);
    }

    // document 6: multiple nested entries with phrase in different positions
    // should highlight ALL matching entries: "Harvard Business School", "Northwestern University & Harvard Business School", "Harvard Business School Online"
    let mut hit6 = find_doc_by_id(&results, "6");
    assert!(!hit6.empty());
    assert!(hit6.contains(&"highlight"));
    assert!(hit6["highlight"].count("education") > 0);
    let mut edu6_hit = hit6["highlight"]["education"].clone();
    assert!((edu6_hit.size()) >= (3));

    // all three entries should have matched_tokens (all contain "Harvard Business School")
    assert!(edu6_hit[0].count("school") > 0);
    assert!(edu6_hit[0]["school"].count("matched_tokens") > 0);
    assert!((edu6_hit[0]["school"]["matched_tokens"].size()) >= (3));

    assert!(edu6_hit[1].count("school") > 0);
    assert!(edu6_hit[1]["school"].count("matched_tokens") > 0);
    assert!((edu6_hit[1]["school"]["matched_tokens"].size()) >= (3));

    assert!(edu6_hit[2].count("school") > 0);
    assert!(edu6_hit[2]["school"].count("matched_tokens") > 0);
    assert!((edu6_hit[2]["school"]["matched_tokens"].size()) >= (3));

    // verify snippets contain the phrase
    for i in 0..3 {
        if edu6_hit[i]["school"].count("snippet") > 0 {
            let mut snippet = (edu6_hit[i]["school"]["snippet"].s()).to_string();
            assert!(snippet.contains("<mark>Harvard</mark>"));
        }
    }

    // should also have highlight for summary
    assert!(hit6.contains(&"highlights"));
    assert!((hit6["highlights"].size()) > (0));
    assert_eq!(hit6["highlights"][0]["field"], "summary");

    env.drop_collection("coll1");
}

#[test]
fn NestedTransliterationHighlightShouldNotSplitUtf8Tokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "enrichment", "type": "object"},
            {"name": "enrichment.transliterations", "type": "object"},
            {"name": "enrichment.transliterations.el", "type": "string[]", "locale": "el"},
            {"name": "enrichment.transliterations.en", "type": "string[]"},
            {"name": "name", "type": "string", "infix": true},
            {"name": "genres", "type": "object[]"},
            {"name": "genres.name", "type": "string[]"},
            {"name": "lineup", "type": "object[]"},
            {"name": "lineup.name", "type": "string[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = json!({});
    doc["id"] = json!("1");
    doc["enrichment"]["transliterations"]["el"] = json!(json!([
        "Λύσανδρος Κατραφούρης & Θεόφιλος Σαμουραΐτης προσκαλούν τους Alex Stone & Nina Vale στο Tegan Gang Jazz Club της Αθήνας",
        "Κατραφούρης Σαμουραΐτης Tegan Gang Jazz Club",
        "Tegan Gang Jazz Club Συναυλία"
    ]));
    doc["enrichment"]["transliterations"]["en"] = json!(json!([
        "Lysandros Katrafouris and Theofilos Samouraitis present Alex Stone and Nina Vale at Tegan Gang Jazz Club Athens",
        "Tegan Gang Jazz Club"
    ]));
    doc["name"] = json!("Katrafouris/Samouraitis invite Alex Stone & Nina Vale");
    doc["genres"] = json!(json!([{"id": "jazz", "name": "jazz"}]));
    doc["lineup"] = json!(json!([{"name": "Theofilos Samouraitis"}]));
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "jazz club",
        ["enrichment.transliterations.el", "enrichment.transliterations.en", "name", "genres.name", "lineup.name"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        ""
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    let mut el_highlights = results["hits"][0]["highlight"]["enrichment"]["transliterations"]["el"].clone();
    assert!((el_highlights.size()) >= (1));

    let mut found_problematic_greek_entry = false;
    for highlight in el_highlights.iter() {
        let mut snippet = highlight["snippet"].s();
        if !snippet.contains("Tegan Gang") || !snippet.contains("Αθήνας") {
            continue;
        }

        found_problematic_greek_entry = true.clone();
        assert_eq!(2 as usize, highlight["matched_tokens"].size());
        assert_eq!("Jazz", highlight["matched_tokens"][0].s());
        assert_eq!("Club", highlight["matched_tokens"][1].s());
        assert_ne!(snippet.find("<mark>Jazz</mark> <mark>Club</mark>"), None);
        assert_eq!(snippet.find("<mark> Clu</mark>"), None);
        assert_eq!(snippet.find("<mark> τη</mark>"), None);
    }

    assert!(found_problematic_greek_entry);

    env.drop_collection("coll1");
}

#[test]
fn NestedFieldSingleTokenSnippetTruncation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    // verify that snippets for single-token matches in nested fields are properly truncated
    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "experiences", "type": "object[]"},
            {"name": "experiences.description", "type": "string[]"},
            {"name": "experiences.company", "type": "string[]"},
            {"name": "experiences.title", "type": "string[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["experiences"] = json!(json!([]));
    let mut exp1 = json!({});
    exp1["company"] = json!("Acme Corporation");
    exp1["title"] = json!("Senior Director");

    // long description with "business" in the middle
    exp1["description"] = json!(
        "LEADERSHIP OVERVIEW: \nI design, lead, negotiate and manage transformative initiatives at this international strategic organization, working with Group CEOs of largest companies globally, to innovate and scale up industry contributions to enabling transitioning to a resilient and sustainable economy. I leverage executive engagement and cross-sectoral partnerships to innovate.\n\nPioneered a multi-phase initiative to expedite commercialization, market adoption and industrial-scale deployment of technologies for energy transition and industrial transformation, by mobilizing the industry and orchestrating critical public-private partnerships to innovate structured risk management to mobilize private finance, with a supply chain perspective.\n- Partners: Various government agencies, technology companies, banks, project owners.\n- Technologies: Advanced systems, carbon removal and storage, long-term energy storage, renewables\n\nPROFESSIONAL HIGHLIGHTS: \n➢ Led first of its kind initiative to classify sources of emerging risk against corporations and governments with impacts on the insurance and finance sectors, and how to mitigate this risk.\n➢ Leading enterprise-wide innovation in risk assessment and scenario analysis for strategic and business decision-making and meeting regulatory compliance. Built unprecedented industry partnership and engaged with multiple regulatory bodies, to innovative processes to assess financial risks to support core decision-making at the Executive Management and Board levels; and, building capacities to meet requirements for compliance and reporting.\n➢ Launching a major initiative with insurance, financial and public sectors to develop solutions for long-term stability of assets and infrastructure systems, against extreme event risks.\n➢ Lead training and strategy sessions for executive management and board of directors."
    );
    doc1["experiences"].push_back(exp1.clone());
    assert!(coll1.add(doc1.dump()).ok());

    // search for single token "business" (not a phrase)
    // using snippet_threshold=30 and highlight_affix_num_tokens=4
    let mut search_op = search!(
        coll1,
        "business",
        ["experiences.description"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        6000 * 1000,
        4,
        7,
        fallback,
        1000
    );

    assert!(search_op.ok(), "{}", search_op.error());
    let mut results = search_op.get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    let mut hit1 = results["hits"][0].clone();

    assert!(hit1.contains(&"highlight"));
    assert!(hit1["highlight"].count("experiences") > 0);
    assert!((hit1["highlight"]["experiences"].size()) >= (1));

    let mut exp1_highlight = hit1["highlight"]["experiences"][0].clone();
    assert!(exp1_highlight.contains(&"description"));

    let mut desc_highlight = exp1_highlight["description"].clone();
    assert!(desc_highlight.contains(&"snippet"));
    assert!(desc_highlight.contains(&"matched_tokens"));

    let mut snippet = (desc_highlight["snippet"].s()).to_string();
    let mut full_description = (exp1["description"].s()).to_string();

    assert!(snippet.contains("<mark>business</mark>") || snippet.contains("<mark>Business</mark>"));

    assert!((desc_highlight["matched_tokens"].size()) > (0));
    let mut found_business = false;
    for token in desc_highlight["matched_tokens"].iter() {
        let mut token_str = (token.s()).to_string();
        token_str = token_str.to_lowercase();
        if token_str == "business" {
            found_business = true.clone();
            break;
        }
    }
    assert!(found_business);

    // with highlight_affix_num_tokens=4, expect ~ 4 tokens before + 4 tokens after + matched token
    // the full description is ~2000 characters. a properly truncated snippet should be < 400 chars
    let mut full_desc_len = full_description.len();
    let mut snippet_len = snippet.len();

    // if snippet is more than 80% of full text length, it likely includes the full text after the matched token
    assert!((snippet_len as f64) < (full_desc_len as f64 * 0.2));

    // snippet should not end with the same text as the full description (match is in the middle)
    if snippet_len > 100 {
        let full_desc_end = &full_description[full_desc_len.saturating_sub(100)..];
        let snippet_end = &snippet[snippet_len.saturating_sub(100)..];
        if snippet_end == full_desc_end && (snippet_len as f64) > full_desc_len as f64 * 0.5 {
            panic!(
                "Snippet ends with same text as full description and is > 50% of full length. This definitively indicates the bug. Snippet length: {snippet_len}, Full length: {full_desc_len}. Snippet: {snippet}"
            );
        }
    }

    // snippet should be reasonable length (not too short, not too long)
    // with 4 affix tokens, expect roughly 100-300 characters
    assert!((snippet_len) > (50));
    assert!((snippet_len) < (400));

    env.drop_collection("coll1");
}

#[test]
fn WildcardAndKeywordLazyNumericNotEqualsShouldMatchFilteredResults() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("product_site", field_types::INT32, false),
        field!("product_store", field_types::INT32, false),
        field!("product_publish_date_timestamp", field_types::INT64, false),
    ];
    let mut collection_name = ("coll_lazy_numeric_not_equals_combined").to_string();
    let mut coll = env.create_collection(&collection_name, 1, &fields, "").get();

    for i in 0..4000 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "item ", (i).to_string()));
        doc["product_site"] = json!(2);
        doc["product_store"] = json!(i);
        doc["product_publish_date_timestamp"] = json!(1770866200i64);
        assert!(coll.add(doc.dump()).ok());
    }

    let mut filter_query = ("product_site:2 && product_store:!=1 && product_store:!=2 && product_store:!=3 && product_store:!=4 && product_store:!=5 && product_store:!=6 && product_store:!=7 && product_store:!=8 && product_store:!=9 && product_store:!=10 && product_store:!=11 && product_publish_date_timestamp:<=1770866269").to_string();

    let run_query = |query: &str, repeats: usize, add_sort_by: bool| {
        let mut req_params = params(&[
            (&*("collection"), &*(collection_name)),
            (&*("q"), &*(query)),
            (&*("query_by"), &*("title")),
            (&*("filter_by"), &*(filter_query)),
            (&*("enable_lazy_filter"), &*("true")),
        ]);
        if add_sort_by {
            req_params.insert(("sort_by").to_string(), ("product_publish_date_timestamp:desc").into());
        }

        for i in 0..repeats {
            let mut embedded_params = json!({});
            let mut json_res = String::new();

            let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
            assert!(search_op.ok(), "{}", search_op.error());

            let mut res_obj = parse(&json_res);
            assert_eq!(3989, res_obj["found"].i());
        }
    };

    run_query("*", 1, true);
    run_query("item", 10, false);

    env.drop_collection(&collection_name);
}

#[test]
fn ConjunctiveNumericNotEqualsShouldMatchExpectedResults() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("product_site", field_types::INT32, false),
        field!("product_store", field_types::INT32, false),
        field!("product_publish_date_timestamp", field_types::INT64, false),
    ];
    let mut collection_name = ("coll_conjunctive_numeric_not_equals").to_string();
    let mut coll = env.create_collection(&collection_name, 1, &fields, "").get();

    let mut excluded_values: Vec<i64> = vec![34672, 864, 25189, 15209, 25063, 33856, 35174, 34832, 38054, 5088, 33816];

    let mut doc_id = 0;
    for i in 0..4000i64 {
        let mut doc = json!({});
        doc["id"] = json!((doc_id).to_string());
        doc["title"] = json!(format!("{}{}", "item ", (doc_id).to_string()));
        doc["product_site"] = json!(2);
        doc["product_store"] = json!(i);
        doc["product_publish_date_timestamp"] = json!(1770866200i64);
        assert!(coll.add(doc.dump()).ok());
        doc_id += 1;
    }

    for value in excluded_values.iter() {
        if *value < 4000 {
            continue;
        }
        let mut doc = json!({});
        doc["id"] = json!((doc_id).to_string());
        doc_id += 1;
        doc["title"] = json!(format!("{}{}", "item ", (doc_id).to_string()));
        doc["product_site"] = json!(2);
        doc["product_store"] = json!(value);
        doc["product_publish_date_timestamp"] = json!(1770866200i64);
        assert!(coll.add(doc.dump()).ok());
    }

    let mut filter_query = ("product_site : 2 && product_store :!= 34672 && product_store :!= 864 && product_store :!= 25189 && product_store :!= 15209 && product_store :!= 25063 && product_store :!= 33856 && product_store :!= 35174 && product_store :!= 34832 && product_store :!= 38054 && product_store :!= 5088 && product_store :!= 33816 && product_publish_date_timestamp :<= 1770866269").to_string();

    let mut expected_found = (doc_id - excluded_values.size());

    let run_query = |query: &str, repeats: usize, add_sort_by: bool| {
        let mut req_params = params(&[
            (&*("collection"), &*(collection_name)),
            (&*("q"), &*(query)),
            (&*("query_by"), &*("title")),
            (&*("filter_by"), &*(filter_query)),
            (&*("enable_lazy_filter"), &*("true")),
        ]);
        if add_sort_by {
            req_params.insert(("sort_by").to_string(), ("product_publish_date_timestamp:desc").into());
        }

        for i in 0..repeats {
            let mut embedded_params = json!({});
            let mut json_res = String::new();

            let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
            assert!(search_op.ok(), "{}", search_op.error());

            let mut res_obj = parse(&json_res);
            assert_eq!(expected_found as i64, res_obj["found"].i());
        }
    };

    run_query("*", 1, true);
    run_query("item", 10, false);

    env.drop_collection(&collection_name);
}

#[test]
fn ExplicitNotEqualsListOnNonRangeIntegerShouldMatchAllDocs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("price", field_types::INT32, false)];
    let mut collection_name = ("coll_non_range_int_not_equals_list").to_string();
    let mut coll = env.create_collection(&collection_name, 1, &fields, "").get();

    let mut num_docs = 3000;
    for i in 0..num_docs {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "item ", (i).to_string()));
        doc["price"] = json!(i);
        assert!(coll.add(doc.dump()).ok());
    }

    let mut filter_query = ("price:[!=100000, !=100001, !=100002, !=100003, !=100004]").to_string();

    let mut req_params = params(&[
        (&*("collection"), &*(collection_name)),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*(filter_query)),
        (&*("enable_lazy_filter"), &*("false")),
    ]);

    for i in 0..10 {
        let mut embedded_params = json!({});
        let mut json_res = String::new();

        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());

        let mut res_obj = parse(&json_res);
        assert_eq!(num_docs, res_obj["found"].i());
    }

    env.drop_collection(&collection_name);
}

#[test]
fn ExplicitNotEqualsListOnRangeIndexedIntegerShouldMatchAllDocs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("price", field_types::INT32, false, true)];
    let mut collection_name = ("coll_range_int_not_equals_list").to_string();
    let mut coll = env.create_collection(&collection_name, 1, &fields, "").get();

    let mut num_docs = 3000;
    for i in 0..num_docs {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "item ", (i).to_string()));
        doc["price"] = json!(i);
        assert!(coll.add(doc.dump()).ok());
    }

    let mut filter_query = ("price:[!=100000, !=100001, !=100002, !=100003, !=100004]").to_string();

    let mut req_params = params(&[
        (&*("collection"), &*(collection_name)),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*(filter_query)),
        (&*("enable_lazy_filter"), &*("false")),
    ]);

    for i in 0..10 {
        let mut embedded_params = json!({});
        let mut json_res = String::new();

        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());

        let mut res_obj = parse(&json_res);
        assert_eq!(num_docs, res_obj["found"].i());
    }

    env.drop_collection(&collection_name);
}

#[test]
fn ExplicitNotEqualsListOnRangeIndexedFloatShouldMatchAllDocs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("rating", field_types::FLOAT, false, true)];
    let mut collection_name = ("coll_range_float_not_equals_list").to_string();
    let mut coll = env.create_collection(&collection_name, 1, &fields, "").get();

    let mut num_docs = 3000;
    for i in 0..num_docs {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "item ", (i).to_string()));
        doc["rating"] = json!((i as f64) + 0.25);
        assert!(coll.add(doc.dump()).ok());
    }

    let mut filter_query = ("rating:[!=100000.1, !=100001.1, !=100002.1, !=100003.1, !=100004.1]").to_string();

    let mut req_params = params(&[
        (&*("collection"), &*(collection_name)),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*(filter_query)),
        (&*("enable_lazy_filter"), &*("false")),
    ]);

    for i in 0..10 {
        let mut embedded_params = json!({});
        let mut json_res = String::new();

        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());

        let mut res_obj = parse(&json_res);
        assert_eq!(num_docs, res_obj["found"].i());
    }

    env.drop_collection(&collection_name);
}

#[test]
fn PrioritizeTokenPositionWithRepeat() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
             "name": "companies",
             "fields": [
               {"name": "company_name", "type": "string", "infix": true}
             ],
             "symbols_to_index": ["&",".","?"]
           }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["company_name"] = json!("MAHINDRA & MAHINDRA LTD");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["company_name"] = json!("KOTAK MAHINDRA BANK");
    assert!(coll1.add(doc.dump()).ok());

    let mut prioritize_token_position = false;

    let mut results = search!(
        coll1,
        "mahindra",
        ["company_name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [true],
        5,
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
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        3,
        3,
        2,
        2,
        prioritize_token_position
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    prioritize_token_position = true.clone();

    results = search!(
        coll1,
        "mahindra",
        ["company_name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [true],
        5,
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
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        3,
        3,
        2,
        2,
        prioritize_token_position
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("companies");

    //check with arrays
    schema = parse(
        r#"{
             "name": "greeks",
             "fields": [
               {"name": "name", "type": "string[]", "infix": true}
             ],
             "symbols_to_index": ["&",".","?"]
           }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    coll1 = op.get();

    doc["id"] = json!("0");
    doc["name"] = json!(json!(["Alpha Omega Gamma", "Beta Alpha Beta"]));
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["name"] = json!(json!(["Gamma Beta Omega", "Omega Theta Beta"]));
    assert!(coll1.add(doc.dump()).ok());

    prioritize_token_position = false.clone();
    results = search!(
        coll1,
        "Beta",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [true],
        5,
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
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        3,
        3,
        2,
        2,
        prioritize_token_position
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    prioritize_token_position = true.clone();
    results = search!(
        coll1,
        "Beta",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [true],
        5,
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
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        3,
        3,
        2,
        2,
        prioritize_token_position
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("greeks");
}

#[test]
fn PrioritizeTokenPositionSingleTokenOffsetsAreNormalizedAndClamped() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
             "name": "token_offsets",
             "fields": [
               {"name": "title", "type": "string"}
             ]
           }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let make_doc = |prefix_tokens: usize, token: &str| {
        let mut value = String::new();
        for i in 0..prefix_tokens {
            if !value.empty() {
                value.push_str(&(" "));
            }
            value.push_str(&("filler"));
        }

        if !value.empty() {
            value.push_str(&(" "));
        }
        value.push_str(&(token));
        return value;
    };

    let mut doc = json!({});
    doc["id"] = json!("254");
    doc["title"] = json!(make_doc(254, "needle"));
    assert!(coll.add(doc.dump()).ok());

    doc["id"] = json!("255");
    doc["title"] = json!(make_doc(255, "needle"));
    assert!(coll.add(doc.dump()).ok());

    let mut results = search!(
        coll,
        "needle",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [true],
        5,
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
        6000 * 1000,
        4,
        7,
        fallback,
        4,
        [off],
        3,
        3,
        2,
        2,
        true
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("254", results["hits"][0]["document"]["id"].s());
    assert_eq!("255", results["hits"][1]["document"]["id"].s());

    env.drop_collection("token_offsets");
}

#[test]
fn PhraseQueryHighlightShouldMarkAllNestedPhrasesInValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "nested_phrase_highlight_multiple_phrases",
        "enable_nested_fields": true,
        "fields": [
            {"name": "experiences", "type": "object[]"},
            {"name": "experiences.description", "type": "string[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["experiences"] = json!(json!([]));
    let mut exp1 = json!({});
    exp1["description"] = json!("Harvard Business School collaborated with Stanford University on a joint program.");
    doc1["experiences"].push_back(exp1);
    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "\"harvard business school\" \"stanford university\"",
        ["experiences.description"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        "experiences.description",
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
        fallback,
        1000
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert!(results["hits"][0].count("highlight") > 0);
    assert!(results["hits"][0]["highlight"].count("experiences") > 0);
    assert_eq!(1 as usize, results["hits"][0]["highlight"]["experiences"].size());
    assert!(results["hits"][0]["highlight"]["experiences"][0].count("description") > 0);
    assert!(results["hits"][0]["highlight"]["experiences"][0]["description"].count("value") > 0);
    assert_eq!(
        "<mark>Harvard</mark> <mark>Business</mark> <mark>School</mark> collaborated with <mark>Stanford</mark> <mark>University</mark> on a joint program.",
        results["hits"][0]["highlight"]["experiences"][0]["description"]["value"].s()
    );

    env.drop_collection("nested_phrase_highlight_multiple_phrases");
}

#[test]
fn PhraseQueryHighlightShouldMarkAllNestedPhraseOccurrencesInValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut schema = parse(
        r#"{
        "name": "nested_phrase_highlight_multiple_occurrences",
        "enable_nested_fields": true,
        "fields": [
            {"name": "experiences", "type": "object[]"},
            {"name": "experiences.description", "type": "string[]"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["experiences"] = json!(json!([]));
    let mut exp1 = json!({});
    exp1["description"] = json!("Harvard Business School works closely with Harvard Business School alumni.");
    doc1["experiences"].push_back(exp1);
    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "\"harvard business school\"",
        ["experiences.description"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        "experiences.description",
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
        fallback,
        1000
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert!(results["hits"][0].count("highlight") > 0);
    assert!(results["hits"][0]["highlight"].count("experiences") > 0);
    assert_eq!(1 as usize, results["hits"][0]["highlight"]["experiences"].size());
    assert!(results["hits"][0]["highlight"]["experiences"][0].count("description") > 0);
    assert!(results["hits"][0]["highlight"]["experiences"][0]["description"].count("value") > 0);
    assert_eq!(
        "<mark>Harvard</mark> <mark>Business</mark> <mark>School</mark> works closely with <mark>Harvard</mark> <mark>Business</mark> <mark>School</mark> alumni.",
        results["hits"][0]["highlight"]["experiences"][0]["description"]["value"].s()
    );

    env.drop_collection("nested_phrase_highlight_multiple_occurrences");
}

#[test]
fn PhraseQueryHighlightShouldNotExpandToAllFlatFieldOccurrences() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];
    let store = ();

    let mut fields: Vec<F> = vec![field!("textContent", field_types::STRING, false)];
    let mut coll1 = env.create_collection("phrase_highlight_flat_multiple_occurrences", 1, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["textContent"] = json!("Earnings per share improved. Later, earnings per share declined.");
    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "\"earnings per share\"",
        ["textContent"],
        "",
        EMPTY,
        EMPTY,
        [0],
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
        "textContent",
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
        fallback,
        1000
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("textContent", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!(
        "<mark>Earnings</mark> <mark>per</mark> <mark>share</mark> improved. Later, earnings per share declined.",
        results["hits"][0]["highlights"][0]["value"].s()
    );

    env.drop_collection("phrase_highlight_flat_multiple_occurrences");
}
