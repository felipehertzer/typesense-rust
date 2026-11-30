//! v31 `test/collection_test.cpp`, ported (see `src/lib.rs`).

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

/// `CollectionTest::setupCollection`: `collection` (title string, points int32, sorted by points), a dummy
/// record 0 so the seq ids match the fixture's line numbers, then `test/documents.jsonl`.
fn setup(env: &Env) -> (Coll<'_>, Vec<String>, Vec<SortBy>, Vec<String>) {
    let search_fields = vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];
    let collection = env.create_collection("collection", 4, &search_fields, "points").get();
    collection.add(r#"{"points":10,"title":"z"}"#);
    for line in fixture_lines("test/documents.jsonl") {
        collection.add(&line);
    }
    let words = fixture_lines("test/resources/common100_english.txt");
    (
        collection,
        strs(&["title"]),
        vec![sort_by(sort_field_const::text_match, "DESC"), sort_by("points", "DESC")],
        words,
    )
}

/// `CollectionTest::get_text`: `num_words` random words of the fixture list.
fn get_text(words: &[String], num_words: usize) -> String {
    let mut s =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7)
            | 1;
    (0..num_words)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            words[(s % words.len() as u64) as usize].clone()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The import result lines as JSON (`import_res_to_json` of collection_test.cpp).
fn import_res_to_json(lines: &[String]) -> Vec<Value> {
    lines.iter().map(|l| parse(l)).collect()
}

/// `get_prune_doc` of collection_test.cpp.
fn get_prune_doc() -> Value {
    json!({"one": 1, "two": 2, "three": 3, "four": 4})
}
#[test]
fn VerifyCountOfDocuments() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // we have 1 dummy record to match the line numbers on the fixtures file with sequence numbers
    assert_eq!(24 + 1, collection.get_num_documents());

    // check default no specific dirty values option is sent for a collection that has explicit schema
    let mut empty_dirty_values = String::new();
    assert_eq!(DIRTY_VALUES::REJECT, collection.parse_dirty_values_option(empty_dirty_values));
}

#[test]
fn RetrieveADocumentById() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut doc_option = collection.get("1");
    assert!(doc_option.ok(), "{}", doc_option.error());
    let mut doc = doc_option.get();
    let mut id = (doc["id"]).s();

    doc_option = collection.get("foo");
    assert!(doc_option.ok(), "{}", doc_option.error());
    doc = doc_option.get();
    id = doc["id"].s();
    assert_eq!("foo", id);

    doc_option = collection.get("baz");
    assert!(!doc_option.ok());
}

#[test]
fn ExactSearchShouldBeStable() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut facets: Vec<String> = vec![];
    let mut results =
        search!(collection, "the", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(7 as usize, results["hits"].size());
    assert_eq!(7, results["found"].i());

    assert_eq!("collection", results["request_params"]["collection_name"].s());
    assert_eq!("the", results["request_params"]["q"].s());
    assert_eq!(10, results["request_params"]["per_page"].i());

    // For two documents of the same score, the larger doc_id appears first
    let mut ids: Vec<String> = strs(&["1", "6", "foo", "13", "10", "8", "16"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    // check ASC sorting
    let mut sort_fields_asc: Vec<SortBy> = vec![sort_by("points", "ASC")];

    results =
        search!(collection, "the", query_fields, "", facets, sort_fields_asc, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(7 as usize, results["hits"].size());
    assert_eq!(7, results["found"].i());

    ids = strs(&["16", "13", "10", "8", "6", "foo", "1"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    // when a query does not return results, hits and found fields should still exist in response
    results =
        search!(collection, "zxsadqewsad", query_fields, "", facets, sort_fields_asc, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"].i());
}

#[test]
fn MultiTokenSearch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        collection,
        "rocket launch",
        query_fields,
        "",
        facets,
        sort_fields,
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
        5,
        "",
        10
    )
    .get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(5, results["found"].i());

    /*
       Sort by (match, diff, score)
       8:   score: 12, diff: 0
       1:   score: 15, diff: 4
       17:  score: 8,  diff: 4
       16:  score: 10, diff: 5
       13:  score: 12, (single word match)
    */

    let mut ids: Vec<String> = strs(&["8", "1", "17", "16", "13"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    assert_eq!(results["hits"][0]["highlights"].size(), 1);
    assert_eq!(results["hits"][0]["highlights"][0]["field"].s(), "title");
    assert_eq!(
        results["hits"][0]["highlights"][0]["snippet"].s(),
        "What is the power, requirement of a <mark>rocket</mark> <mark>launch</mark> these days?"
    );

    // Check ASC sort order
    let mut sort_fields_asc: Vec<SortBy> =
        vec![sort_by(sort_field_const::text_match, "DESC"), sort_by("points", "ASC")];
    results = search!(
        collection,
        "rocket launch",
        query_fields,
        "",
        facets,
        sort_fields_asc,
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
        5,
        "",
        10
    )
    .get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(5, results["found"].i());

    ids = strs(&["8", "17", "1", "16", "13"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    // Check pagination
    results = search!(
        collection,
        "rocket launch",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        3,
        1,
        FREQUENCY,
        [false],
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
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(5, results["found"].i());

    assert_eq!(3, results["request_params"]["per_page"].i());

    ids = strs(&["8", "1", "17"]);

    for i in 0..3 {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }
}

#[test]
fn SearchWithExcludedTokens() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        collection,
        "how -propellants -are",
        query_fields,
        "",
        facets,
        sort_fields,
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
        5,
        "",
        10
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());

    let mut ids: Vec<String> = strs(&["9", "17"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    results = search!(collection, "-rocket", query_fields, "", facets, sort_fields, [0], 50).get();

    assert_eq!(21, results["found"].i());
    assert_eq!(21 as usize, results["hits"].size());

    results = search!(collection, "-rocket -cryovolcanism", query_fields, "", facets, sort_fields, [0], 50).get();

    assert_eq!(20, results["found"].i());
}

#[test]
fn SkipUnindexedTokensDuringMultiTokenSearch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // Tokens that are not found in the index should be skipped
    let mut facets: Vec<String> = vec![];
    let mut results = search!(collection, "DoesNotExist from", query_fields, "", facets, sort_fields, [0], 10).get();
    assert_eq!(2 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["2", "17"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    // with non-zero cost
    results = search!(collection, "DoesNotExist from", query_fields, "", facets, sort_fields, [1], 10).get();
    assert_eq!(2 as usize, results["hits"].size());

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    // with 2 indexed words
    results =
        search!(collection, "from DoesNotExist insTruments", query_fields, "", facets, sort_fields, [1], 10).get();
    assert_eq!(2 as usize, results["hits"].size());
    ids = strs(&["2", "17"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    // exhaustive search should give same results
    results = search!(
        collection,
        "from DoesNotExist insTruments",
        query_fields,
        "",
        facets,
        sort_fields,
        [1],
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
    assert_eq!(2 as usize, results["hits"].size());
    ids = strs(&["2", "17"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    // should not try to drop tokens to expand query
    results.clear();
    results = search!(
        collection,
        "the a",
        query_fields,
        "",
        facets,
        sort_fields,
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
        5,
        "",
        10
    )
    .get();
    assert_eq!(9 as usize, results["hits"].size());

    results.clear();
    results =
        search!(collection, "the a", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(3 as usize, results["hits"].size());
    ids = strs(&["8", "16", "10"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut id = (ids[i]).to_string();
        let mut result_id = (result["document"]["id"]).s();
        assert_eq!(id, result_id);
    }

    results.clear();
    results = search!(
        collection,
        "the a insurance",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // with no indexed word
    results.clear();
    results = search!(collection, "DoesNotExist1 DoesNotExist2", query_fields, "", facets, sort_fields, [0], 10).get();
    assert_eq!(0 as usize, results["hits"].size());

    results.clear();
    results = search!(collection, "DoesNotExist1 DoesNotExist2", query_fields, "", facets, sort_fields, [2], 10).get();
    assert_eq!(0 as usize, results["hits"].size());
}

#[test]
fn PartialMultiTokenSearch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        collection,
        "rocket research",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        10
    )
    .get();
    assert_eq!(6 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["19", "1", "10", "8", "16", "17"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }
}

#[test]
fn QueryWithTypo() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        collection,
        "kind biologcal",
        query_fields,
        "",
        facets,
        sort_fields,
        [2],
        3,
        1,
        FREQUENCY,
        [false],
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
    assert_eq!(3 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["19", "3", "20"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results.clear();
    results = search!(
        collection,
        "lauxnch rcket",
        query_fields,
        "",
        facets,
        sort_fields,
        [1],
        3,
        1,
        FREQUENCY,
        [false],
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

    ids = strs(&["8", "1", "17"]);

    assert_eq!(3 as usize, results["hits"].size());

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }
}

#[test]
fn TypoTokenRankedByScoreAndFrequency() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut facets: Vec<String> = vec![];
    let mut results =
        search!(collection, "loox", query_fields, "", facets, sort_fields, [1], 2, 1, MAX_SCORE, [false]).get();
    assert_eq!(2 as usize, results["hits"].size());
    let mut ids: Vec<String> = strs(&["22", "3"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(collection, "loox", query_fields, "", facets, sort_fields, [1], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(3 as usize, results["hits"].size());
    ids = strs(&["22", "3", "12"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // Check pagination
    results = search!(collection, "loox", query_fields, "", facets, sort_fields, [1], 1, 1, FREQUENCY, [false]).get();
    assert_eq!(5, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    let mut solo_id = (results["hits"][0]["document"]["id"]).s();
    assert_eq!("22", solo_id);

    results = search!(collection, "loox", query_fields, "", facets, sort_fields, [1], 2, 1, FREQUENCY, [false]).get();
    assert_eq!(5, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    // Check total ordering

    results = search!(collection, "loox", query_fields, "", facets, sort_fields, [1], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(5 as usize, results["hits"].size());
    ids = strs(&["22", "3", "12", "23", "24"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(collection, "loox", query_fields, "", facets, sort_fields, [1], 10, 1, MAX_SCORE, [false]).get();
    assert_eq!(5 as usize, results["hits"].size());
    ids = strs(&["22", "3", "12", "23", "24"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }
}

#[test]
fn TextContainingAnActualTypo() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // A line contains "ISSX" but not "what" - need to ensure that correction to "ISSS what" happens
    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        collection,
        "ISSX what",
        query_fields,
        "",
        facets,
        sort_fields,
        [1],
        4,
        1,
        FREQUENCY,
        [false],
        20,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        20
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!(11, results["found"].i());

    let mut ids: Vec<String> = strs(&["19", "6", "21", "22"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // Record containing exact token match should appear first
    results = search!(
        collection,
        "ISSX",
        query_fields,
        "",
        facets,
        sort_fields,
        [1],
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
        5,
        "",
        10
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(5, results["found"].i());

    ids = strs(&["20", "19", "6", "3", "21"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }
}

#[test]
fn Pagination() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut results =
        search!(collection, "the", query_fields, "", EMPTY, sort_fields, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(7, results["found"].i());

    let mut ids: Vec<String> = strs(&["1", "6", "foo"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(collection, "the", query_fields, "", EMPTY, sort_fields, [0], 3, 2, FREQUENCY, [false]).get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(7, results["found"].i());

    ids = strs(&["13", "10", "8"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(collection, "the", query_fields, "", EMPTY, sort_fields, [0], 3, 3, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(7, results["found"].i());

    ids = strs(&["16"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }
}

#[test]
fn WildcardQuery() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut results =
        search!(collection, "*", query_fields, "points:>0", EMPTY, sort_fields, [0], 3, 1, FREQUENCY, [false]).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    // when no filter is specified, fall back on default sorting field based catch-all filter
    let mut results_op = search!(collection, "*", query_fields, "", EMPTY, sort_fields, [0], 3, 1, FREQUENCY, [false]);

    assert!(results_op.ok(), "{}", results_op.error());
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    // wildcard query with no filters and ASC sort
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "ASC")];
    results = search!(collection, "*", query_fields, "", EMPTY, sort_fields, [0], 3, 1, FREQUENCY, [false]).get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    let mut ids: Vec<String> = strs(&["21", "24", "17"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // wildcard query should not require a search field
    results_op = search!(collection, "*", EMPTY, "", EMPTY, sort_fields, [0], 3, 1, FREQUENCY, [false]);
    assert!(results_op.ok(), "{}", results_op.error());
    results = results_op.get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    // non-wildcard query should require a search field
    results_op = search!(collection, "the", EMPTY, "", EMPTY, sort_fields, [0], 3, 1, FREQUENCY, [false]);
    assert!(!results_op.ok());
    assert_eq!("No search fields specified for the query.", results_op.error());

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false)];

    let empty_coll = env.create_collection("empty_coll", 1, &fields, "").get();
    results = search!(empty_coll, "*", EMPTY, "title:!= foo", EMPTY, EMPTY, [0], 3, 1).get();
    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"]);
}

#[test]
fn WildcardSeqIdDescShouldRemainStableAcrossPages() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut seq_id_desc_sort: Vec<SortBy> = vec![sort_by(sort_field_const::seq_id, sort_field_const::desc)];

    let mut page1 = search!(collection, "*", EMPTY, "", EMPTY, seq_id_desc_sort, [0], 5, 1, FREQUENCY, [false]).get();
    let mut page2 = search!(collection, "*", EMPTY, "", EMPTY, seq_id_desc_sort, [0], 5, 2, FREQUENCY, [false]).get();

    assert_eq!(25, page1["found"].i());
    assert_eq!(25, page2["found"].i());
    assert_eq!(5 as usize, page1["hits"].size());
    assert_eq!(5 as usize, page2["hits"].size());

    let mut page1_ids = std::collections::BTreeSet::<String>::new();
    for hit in page1["hits"].iter() {
        page1_ids.insert(hit["document"]["id"].s());
    }

    for hit in page2["hits"].iter() {
        assert!(!page1_ids.contains(&hit["document"]["id"].s()));
    }
}

#[test]
fn PrefixSearching() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut facets: Vec<String> = vec![];
    let mut results =
        search!(collection, "ex", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(2 as usize, results["hits"].size());
    let mut ids: Vec<String> = strs(&["6", "12"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(collection, "ex", query_fields, "", facets, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(2 as usize, results["hits"].size());
    ids = strs(&["6", "12"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        collection,
        "what ex",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        1,
        MAX_SCORE,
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
    assert_eq!(9 as usize, results["hits"].size());
    ids = strs(&["6", "12", "19", "22", "13", "8", "15", "24", "21"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // restrict to only 2 results and differentiate between MAX_SCORE and FREQUENCY
    results = search!(
        collection,
        "t",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        2,
        1,
        MAX_SCORE,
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
    assert_eq!(2 as usize, results["hits"].size());
    ids = strs(&["19", "22"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        collection,
        "t",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        2,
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
    assert_eq!(2 as usize, results["hits"].size());
    ids = strs(&["1", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // only the last token in the query should be used for prefix search - so, "math" should not match "mathematics"
    results =
        search!(collection, "math fx", query_fields, "", facets, sort_fields, [0], 1, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, results["hits"].size());

    // single and double char prefixes should set a ceiling on the num_typos possible
    results = search!(collection, "x", query_fields, "", facets, sort_fields, [2], 2, 1, FREQUENCY, [true]).get();
    assert_eq!(0 as usize, results["hits"].size());

    // prefix with a typo
    results =
        search!(collection, "late propx", query_fields, "", facets, sort_fields, [2], 1, 1, FREQUENCY, [true]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("16", results["hits"][0]["document"]["id"]);
}

#[test]
fn TypoTokensThreshold() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // Typo correction should happen only based on the `typo_tokens_threshold` value
    let mut results = search!(
        collection,
        "redundant",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "",
        0
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());

    results = search!(
        collection,
        "redundant",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [2],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "",
        10
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());
}

#[test]
fn MultiOccurrenceString() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll_multi_string = env.create_collection("coll_multi_string", 4, &fields, "points").get();

    let mut document = json!({});
    document["title"] = json!("The brown fox was the tallest of the lot and the quickest of the trot.");
    document["points"] = json!(100);

    coll_multi_string.add(document.dump()).get();

    query_fields = strs(&["title"]);
    let mut results =
        search!(coll_multi_string, "the", query_fields, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false], 0)
            .get();
    assert_eq!(1 as usize, results["hits"].size());
    env.drop_collection("coll_multi_string");
}

#[test]
fn ArrayStringFieldHighlight() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let infile = fixture_lines("test/array_text_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll_array_text = env.create_collection("coll_array_text", 4, &fields, "points").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_array_text.add(&json_line);
    }

    query_fields = strs(&["tags"]);
    let mut facets: Vec<String> = vec![];

    let mut results = search!(
        coll_array_text,
        "truth about",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["0"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    assert_eq!(results["hits"][0]["highlights"].size(), 1);
    assert_eq!(results["hits"][0]["highlights"][0]["field"].s(), "tags");

    // an array's snippets must be sorted on match score, if match score is same, priority to be given to lower indices
    assert_eq!(3 as usize, results["hits"][0]["highlights"][0]["snippets"].size());
    assert_eq!("<mark>truth</mark> <mark>about</mark>", results["hits"][0]["highlights"][0]["snippets"][0].s());
    assert_eq!("the <mark>truth</mark>", results["hits"][0]["highlights"][0]["snippets"][1].s());
    assert_eq!("<mark>about</mark> forever", results["hits"][0]["highlights"][0]["snippets"][2].s());

    assert_eq!(3 as usize, results["hits"][0]["highlights"][0]["indices"].size());
    assert_eq!(2, results["hits"][0]["highlights"][0]["indices"][0]);
    assert_eq!(0, results["hits"][0]["highlights"][0]["indices"][1]);
    assert_eq!(1, results["hits"][0]["highlights"][0]["indices"][2]);

    results = search!(
        coll_array_text,
        "forever truth",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());

    ids = strs(&["0"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    assert_eq!(results["hits"][0]["highlights"][0]["field"].s(), "tags");
    assert_eq!(3 as usize, results["hits"][0]["highlights"][0]["snippets"].size());
    assert_eq!("the <mark>truth</mark>", results["hits"][0]["highlights"][0]["snippets"][0].s());
    assert_eq!("about <mark>forever</mark>", results["hits"][0]["highlights"][0]["snippets"][1].s());
    assert_eq!("<mark>truth</mark> about", results["hits"][0]["highlights"][0]["snippets"][2].s());
    assert_eq!(3 as usize, results["hits"][0]["highlights"][0]["indices"].size());
    assert_eq!(0, results["hits"][0]["highlights"][0]["indices"][0]);
    assert_eq!(1, results["hits"][0]["highlights"][0]["indices"][1]);
    assert_eq!(2, results["hits"][0]["highlights"][0]["indices"][2]);

    results =
        search!(coll_array_text, "truth", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false], 0)
            .get();
    assert_eq!(2 as usize, results["hits"].size());

    ids = strs(&["1", "0"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results =
        search!(coll_array_text, "asdadasd", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false], 0)
            .get();
    assert_eq!(0 as usize, results["hits"].size());

    query_fields = strs(&["title", "tags"]);
    results =
        search!(coll_array_text, "truth", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false], 0)
            .get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());

    ids = strs(&["1", "0"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    assert_eq!(4 as usize, results["hits"][0]["highlights"][0].size());
    assert_eq!(results["hits"][0]["highlights"][0]["field"].s(), "tags");
    assert_eq!(2 as usize, results["hits"][0]["highlights"][0]["snippets"].size());
    assert_eq!("<mark>truth</mark>", results["hits"][0]["highlights"][0]["snippets"][0].s());
    assert_eq!("plain <mark>truth</mark>", results["hits"][0]["highlights"][0]["snippets"][1].s());
    assert_eq!(2 as usize, results["hits"][0]["highlights"][0]["matched_tokens"].size());
    assert_eq!("truth", results["hits"][0]["highlights"][0]["matched_tokens"][0][0].s());
    assert_eq!("truth", results["hits"][0]["highlights"][0]["matched_tokens"][1][0].s());
    assert_eq!(2 as usize, results["hits"][0]["highlights"][0]["indices"].size());
    assert_eq!(1, results["hits"][0]["highlights"][0]["indices"][0]);
    assert_eq!(2, results["hits"][0]["highlights"][0]["indices"][1]);

    assert_eq!(3 as usize, results["hits"][0]["highlights"][1].size());
    assert_eq!("title", results["hits"][0]["highlights"][1]["field"].s());
    assert_eq!("Plain <mark>Truth</mark>", results["hits"][0]["highlights"][1]["snippet"].s());
    assert_eq!(1 as usize, results["hits"][0]["highlights"][1]["matched_tokens"].size());
    assert_eq!("Truth", results["hits"][0]["highlights"][1]["matched_tokens"][0].s());

    assert_eq!(3 as usize, results["hits"][1]["highlights"][0].size());
    assert_eq!("title", results["hits"][1]["highlights"][0]["field"].s());
    assert_eq!("The <mark>Truth</mark> About Forever", results["hits"][1]["highlights"][0]["snippet"].s());
    assert_eq!(1 as usize, results["hits"][1]["highlights"][0]["matched_tokens"].size());
    assert_eq!("Truth", results["hits"][1]["highlights"][0]["matched_tokens"][0].s());

    assert_eq!(4 as usize, results["hits"][1]["highlights"][1].size());
    assert_eq!(results["hits"][1]["highlights"][1]["field"].s(), "tags");
    assert_eq!(2 as usize, results["hits"][1]["highlights"][1]["snippets"].size());
    assert_eq!("the <mark>truth</mark>", results["hits"][1]["highlights"][1]["snippets"][0].s());
    assert_eq!("<mark>truth</mark> about", results["hits"][1]["highlights"][1]["snippets"][1].s());

    assert_eq!(2 as usize, results["hits"][1]["highlights"][1]["matched_tokens"].size());
    assert_eq!("truth", results["hits"][1]["highlights"][1]["matched_tokens"][0][0].s());
    assert_eq!("truth", results["hits"][1]["highlights"][1]["matched_tokens"][1][0].s());

    assert_eq!(2 as usize, results["hits"][1]["highlights"][1]["indices"].size());
    assert_eq!(0, results["hits"][1]["highlights"][1]["indices"][0]);
    assert_eq!(2, results["hits"][1]["highlights"][1]["indices"][1]);

    // highlight fields must be ordered based on match score
    results = search!(
        coll_array_text,
        "amazing movie",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        0
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());

    assert_eq!(4 as usize, results["hits"][0]["highlights"][0].size());
    assert_eq!("tags", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("<mark>amazing</mark> <mark>movie</mark>", results["hits"][0]["highlights"][0]["snippets"][0].s());
    assert_eq!(1 as usize, results["hits"][0]["highlights"][0]["indices"].size());
    assert_eq!(0, results["hits"][0]["highlights"][0]["indices"][0]);
    assert_eq!(1 as usize, results["hits"][0]["highlights"][0]["matched_tokens"].size());
    assert_eq!("amazing", results["hits"][0]["highlights"][0]["matched_tokens"][0][0].s());

    assert_eq!(3 as usize, results["hits"][0]["highlights"][1].size());
    assert_eq!(results["hits"][0]["highlights"][1]["field"].s(), "title");
    assert_eq!(
        results["hits"][0]["highlights"][1]["snippet"].s(),
        "<mark>Amazing</mark> Spiderman is <mark>amazing</mark>"
    ); // should highlight duplicating tokens

    assert_eq!(2 as usize, results["hits"][0]["highlights"][1]["matched_tokens"].size());
    assert_eq!("Amazing", results["hits"][0]["highlights"][1]["matched_tokens"][0].s());
    assert_eq!("amazing", results["hits"][0]["highlights"][1]["matched_tokens"][1].s());

    // when query tokens are not found in an array field they should be ignored
    results =
        search!(coll_array_text, "winds", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false], 0)
            .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());

    env.drop_collection("coll_array_text");
}

#[test]
fn MultipleFields() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, false),
        field!("starring_facet", field_types::STRING, true),
        field!("cast", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_mul_fields.add(&json_line);
    }

    query_fields = strs(&["title", "starring"]);
    let mut facets: Vec<String> = vec![];

    let mut results =
        search!(coll_mul_fields, "Will", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["3", "2", "1", "0"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // when "starring" takes higher priority than "title"

    query_fields = strs(&["starring", "title"]);
    results = search!(
        coll_mul_fields,
        "thomas",
        query_fields,
        "",
        facets,
        sort_fields,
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
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["15", "12", "13", "14"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    query_fields = strs(&["starring", "title", "cast"]);
    results =
        search!(coll_mul_fields, "ben affleck", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(1 as usize, results["hits"].size());

    query_fields = strs(&["cast"]);
    results =
        search!(coll_mul_fields, "chris", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["6", "8", "1", "7"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    query_fields = strs(&["cast"]);
    results =
        search!(coll_mul_fields, "chris pine", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(1 as usize, results["hits"].size());

    ids = strs(&["7"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // filtering on unfaceted multi-valued string field
    query_fields = strs(&["title"]);
    results = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "cast: chris",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    ids = strs(&["6"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // when a token exists in multiple fields of the same document, document and facet should be returned only once
    query_fields = strs(&["starring", "title", "cast"]);
    facets = strs(&["starring_facet"]);

    results =
        search!(coll_mul_fields, "myers", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    ids = strs(&["17"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("starring_facet", results["facet_counts"][0]["field_name"].s());
    let mut facet_count = results["facet_counts"][0]["counts"][0]["count"].i();
    assert_eq!(1, facet_count);

    env.drop_collection("coll_mul_fields");
}

#[test]
fn KeywordQueryReturnsResultsBasedOnPerPageParam() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, false),
        field!("starring_facet", field_types::STRING, true),
        field!("cast", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_mul_fields.add(&json_line);
    }

    query_fields = strs(&["title", "starring"]);
    let mut facets: Vec<String> = vec![];

    let empty = EMPTY;
    let mut results = search!(
        coll_mul_fields,
        "w",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        3,
        1,
        FREQUENCY,
        [true],
        1000,
        empty,
        empty,
        10
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(6, results["found"].i());

    // cannot fetch more than in-built limit of 250
    let mut res_op = search!(
        coll_mul_fields,
        "w",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        251,
        1,
        FREQUENCY,
        [true],
        1000,
        empty,
        empty,
        10
    );
    assert!(!res_op.ok());
    assert_eq!(422, res_op.code());
    assert_eq!("Only upto 250 hits can be fetched per page.", res_op.error());

    // when page number is zero, use the first page
    results = search!(
        coll_mul_fields,
        "w",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        3,
        0,
        FREQUENCY,
        [true],
        1000,
        empty,
        empty,
        10
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(6, results["found"].i());

    // do pagination

    results = search!(
        coll_mul_fields,
        "w",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        3,
        1,
        FREQUENCY,
        [true],
        1000,
        empty,
        empty,
        10
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(6, results["found"].i());

    results = search!(
        coll_mul_fields,
        "w",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        3,
        2,
        FREQUENCY,
        [true],
        1000,
        empty,
        empty,
        10
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(6, results["found"].i());

    env.drop_collection("coll_mul_fields");
}

#[test]
fn ImportDocumentsUpsert() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let strstream = infile.join("\n");

    let mut import_records: Vec<String> = vec![];
    import_records.extend(split(&strstream, "\n"));

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, true),
        field!("cast", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 1, &fields, "points").get();

    // try importing records
    let mut document = json!({});
    let mut import_response = coll_mul_fields.add_many(&mut import_records, &mut document, vec![]);
    assert!(import_response["success"].b());
    assert_eq!(18, import_response["num_imported"].i());

    // try searching with filter
    let mut results = search!(
        coll_mul_fields,
        "*",
        query_fields,
        "starring:= [Will Ferrell]",
        ["starring"],
        sort_fields,
        [0],
        30,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    // update existing record verbatim
    let mut existing_records: Vec<String> = strs(&[r#"{"id": "0", "title": "Wake Up, Ron Burgundy: The Lost Movie"}"#]);
    import_response = coll_mul_fields.add_many(&mut existing_records, &mut document, vec![Arg::from((UPDATE).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    // update + upsert records
    let mut more_records: Vec<String> = strs(&[
        r#"{"id": "0", "title": "The Fifth Harry", "starring": "Will Ferrell", "points":62, "cast":["Adam McKay","Steve Carell","Paul Rudd"]}"#,
        r#"{"id": "2", "cast": ["Chris Fisher", "Rand Alan"], "points":81, "starring":"Daniel Day-Lewis","title":"There Will Be Blood"}"#,
        r#"{"id": "18", "title": "Back Again Forest", "points": 45, "starring": "Ronald Wells", "cast": ["Dant Saren"]}"#,
        r#"{"id": "6", "points": 77, "cast":["Chris Evans","Scarlett Johansson"], "starring":"Samuel L. Jackson","title":"Captain America: The Winter Soldier"}"#,
    ]);

    import_response = coll_mul_fields.add_many(&mut more_records, &mut document, vec![Arg::from((UPSERT).clone())]);

    assert!(import_response["success"].b());
    assert_eq!(4, import_response["num_imported"].i());

    let mut import_results = import_res_to_json(&more_records);
    assert_eq!(4 as usize, import_results.size());

    for i in 0..4 {
        assert!(import_results[i]["success"].b());
        assert_eq!(1 as usize, import_results[i].size());
    }

    // try with filters again
    results = search!(
        coll_mul_fields,
        "*",
        query_fields,
        "starring:= [Will Ferrell]",
        ["starring"],
        sort_fields,
        [0],
        30,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    results =
        search!(coll_mul_fields, "*", query_fields, "", ["starring"], sort_fields, [0], 30, 1, FREQUENCY, [false])
            .get();
    assert_eq!(19 as usize, results["hits"].size());
    assert_eq!(19, coll_mul_fields.get_num_documents());

    results = search!(
        coll_mul_fields,
        "back again forest",
        query_fields,
        "",
        ["starring"],
        sort_fields,
        [0],
        30,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("Back Again Forest", coll_mul_fields.get("18").get()["title"].s());

    results =
        search!(coll_mul_fields, "fifth", query_fields, "", ["starring"], sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("The <mark>Fifth</mark> Harry", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("The Woman in the <mark>Fifth</mark> from Kristin", results["hits"][1]["highlights"][0]["snippet"].s());

    results =
        search!(coll_mul_fields, "burgundy", query_fields, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(0 as usize, results["hits"].size());

    results =
        search!(coll_mul_fields, "harry", query_fields, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    results = search!(
        coll_mul_fields,
        "captain america",
        query_fields,
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(77, results["hits"][0]["document"]["points"].i());

    // upserting with some bad docs
    more_records = strs(&[
        r#"{"id": "1", "title": "Wake up, Harry", "cast":["Josh Lawson","Chris Parnell"],"points":63,"starring":"Will Ferrell"}"#,
        r#"{"id": "90", "cast": ["Kim Werrel", "Random Wake"]}"#, // missing fields
        r#"{"id": "5", "points": 60, "cast":["Logan Lerman","Alexandra Daddario"],"starring":"Ron Perlman","starring_facet":"Ron Perlman","title":"Percy Jackson: Sea of Monsters"}"#,
        r#"{"id": "24", "starring": "John", "cast": ["John Kim"], "points": 11}"#,
    ]); // missing fields

    let mut return_id = true;
    import_response = coll_mul_fields.add_many(
        &mut more_records,
        &mut document,
        vec![
            Arg::from((UPSERT).clone()),
            Arg::from(("").clone()),
            Arg::from((DIRTY_VALUES::COERCE_OR_REJECT).clone()),
            Arg::from((false).clone()),
            Arg::from((return_id).clone()),
        ],
    );

    assert!(!import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    import_results = import_res_to_json(&more_records);
    assert!(!import_results[1]["success"].b());
    assert!(!import_results[3]["success"].b());
    assert_eq!(
        "Field `points` has been declared as a default sorting field, but is not found in the document.",
        import_results[1]["error"].s()
    );
    assert_eq!(
        "Field `title` has been declared in the schema, but is not found in the document.",
        import_results[3]["error"].s()
    );

    assert_eq!("1", import_results[0]["id"].s());
    assert_eq!("90", import_results[1]["id"].s());
    assert_eq!("5", import_results[2]["id"].s());
    assert_eq!("24", import_results[3]["id"].s());

    // try to duplicate records without upsert option

    more_records = strs(&[r#"{"id": "1", "title": "Wake up, Harry"}"#, r#"{"id": "5", "points": 60}"#]);

    import_response = coll_mul_fields.add_many(
        &mut more_records,
        &mut document,
        vec![
            Arg::from((CREATE).clone()),
            Arg::from(("").clone()),
            Arg::from((DIRTY_VALUES::COERCE_OR_REJECT).clone()),
            Arg::from((false).clone()),
        ],
    );
    assert!(!import_response["success"].b());
    assert_eq!(0, import_response["num_imported"].i());

    import_results = import_res_to_json(&more_records);
    assert!(!import_results[0]["success"].b());
    assert!(!import_results[1]["success"].b());
    assert_eq!("A document with id 1 already exists.", import_results[0]["error"].s());
    assert_eq!("A document with id 5 already exists.", import_results[1]["error"].s());

    // doc should not be returned, since return_doc = false
    assert!(!import_results[0].contains("document"));

    // update document with verbatim fields, except for points
    more_records = strs(&[r#"{"id": "3", "cast":["Matt Damon","Ben Affleck","Minnie Driver"],
                        "points":70,"starring":"Robin Williams","starring_facet":"Robin Williams",
                        "title":"Good Will Hunting"}"#]);

    import_response = coll_mul_fields.add_many(&mut more_records, &mut document, vec![Arg::from((UPDATE).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    results = search!(
        coll_mul_fields,
        "Good Will Hunting",
        query_fields,
        "",
        ["starring"],
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(70, results["hits"][0]["document"]["points"].i());

    // updating a document that does not exist should fail, others should succeed
    more_records = strs(&[r#"{"id": "20", "points": 51}"#, r#"{"id": "1", "points": 64}"#]);

    import_response = coll_mul_fields.add_many(&mut more_records, &mut document, vec![Arg::from((UPDATE).clone())]);
    assert!(!import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    import_results = import_res_to_json(&more_records);
    assert!(!import_results[0]["success"].b());
    assert!(import_results[1]["success"].b());
    assert_eq!("Could not find a document with id: 20", import_results[0]["error"].s());
    assert_eq!(404, import_results[0]["code"].i());

    results = search!(
        coll_mul_fields,
        "wake up harry",
        query_fields,
        "",
        ["starring"],
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(64, results["hits"][0]["document"]["points"].i());

    // trying to create documents with existing IDs should fail
    more_records = strs(&[r#"{"id": "2", "points": 51}"#, r#"{"id": "1", "points": 64}"#]);

    import_response = coll_mul_fields.add_many(&mut more_records, &mut document, vec![Arg::from((CREATE).clone())]);
    assert!(!import_response["success"].b());
    assert_eq!(0, import_response["num_imported"].i());

    import_results = import_res_to_json(&more_records);
    assert!(!import_results[0]["success"].b());
    assert!(!import_results[1]["success"].b());
    assert_eq!("A document with id 2 already exists.", import_results[0]["error"].s());
    assert_eq!("A document with id 1 already exists.", import_results[1]["error"].s());

    assert_eq!(409, import_results[0]["code"].i());
    assert_eq!(409, import_results[1]["code"].i());
}

#[test]
fn ImportDocumentsEmplace() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false, false), field!("points", field_types::INT32, false, false)];

    let coll1 = env.create_collection("coll1", 4, &fields, "").get();

    let mut document = json!({});
    let mut records: Vec<String> = strs(&[
        r#"{"id": "0", "title": "The Matrix", "points":0}"#,
        r#"{"id": "1", "title": "Inception", "points":1}"#,
    ]);
    let mut docs = import_res_to_json(&records);

    // use `emplace` mode for creating documents
    let mut import_response = coll1.add_many(
        &mut records,
        &mut document,
        vec![
            Arg::from((EMPLACE).clone()),
            Arg::from(("").clone()),
            Arg::from((DIRTY_VALUES::COERCE_OR_REJECT).clone()),
            Arg::from((true).clone()),
            Arg::from((true).clone()),
        ],
    );

    assert!(import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    let mut import_results = import_res_to_json(&records);
    assert_eq!(2 as usize, import_results.size());

    for i in 0..2 {
        assert!(import_results[i]["success"].b());
        assert_eq!(3 as usize, import_results[i].size());
        assert_eq!(docs[i], import_results[i]["document"]);
        assert_eq!(docs[i]["id"], import_results[i]["id"]);
    }

    let mut res = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true], 10).get();
    assert_eq!(2, res["found"].i());

    // emplace both update + create
    records = strs(&[r#"{"id": "1", "title": "The Inception"}"#, r#"{"id": "2", "title": "Spiderman", "points":2}"#]);

    import_response = coll1.add_many(&mut records, &mut document, vec![Arg::from((EMPLACE).clone())]);

    assert!(import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    import_results = import_res_to_json(&records);
    assert_eq!(2 as usize, import_results.size());

    for i in 0..2 {
        assert!(import_results[i]["success"].b());
        assert_eq!(1 as usize, import_results[i].size());
    }

    res = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true], 10).get();
    assert_eq!(3, res["found"].i());

    assert_eq!("2", res["hits"][0]["document"]["id"].s());
    assert_eq!(2, res["hits"][0]["document"]["points"].i());

    assert_eq!("1", res["hits"][1]["document"]["id"].s());
    assert_eq!(1, res["hits"][1]["document"]["points"].i());
    assert_eq!("The Inception", res["hits"][1]["document"]["title"].s());

    assert_eq!("0", res["hits"][2]["document"]["id"].s());
    assert_eq!(0, res["hits"][2]["document"]["points"].i());

    // emplace with an error due to bad data
    records = strs(&[r#"{"id": "2", "points": "abcd"}"#, r#"{"id": "3", "title": "Superman", "points":3}"#]);

    import_response = coll1.add_many(&mut records, &mut document, vec![Arg::from((EMPLACE).clone())]);

    assert!(!import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    import_results = import_res_to_json(&records);

    assert_eq!(2 as usize, import_results.size());

    assert!(!import_results[0]["success"].b());

    assert!(import_results[1]["success"].b());
    assert_eq!(1 as usize, import_results[1].size());
    assert_eq!(1 as usize, import_results[1].size());

    // can update individual document via "emplace" with only partial field (missing points)
    let mut doc_3_update = (r#"{"id": "3", "title": "The Superman"}"#).to_string();
    let mut add_op = coll1.add_with(&doc_3_update, EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    res = search!(coll1, "superman", ["title"], "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true], 10)
        .get();
    assert_eq!(1, res["found"].i());

    assert_eq!("3", res["hits"][0]["document"]["id"].s());
    assert_eq!(3, res["hits"][0]["document"]["points"].i());
    assert_eq!("The Superman", res["hits"][0]["document"]["title"].s());

    // can create individual document via "emplace"
    let mut doc_4_create = (r#"{"id": "4", "title": "The Avengers", "points": 4}"#).to_string();
    add_op = coll1.add_with(&doc_4_create, EMPLACE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    res = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true], 10).get();
    assert_eq!(5, res["found"].i());
}

#[test]
#[ignore = "disabled in v31"]
fn DISABLED_CrashTroubleshooting() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING_ARRAY, false, true), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let create_file = file_lines("/tmp/create.jsonl");
    let mut json_line = String::new();
    let mut create_records: Vec<String> = vec![];

    for json_line in create_file.iter() {
        create_records.push_back(json_line);
    }

    let mut document = json!({});
    let mut import_response = coll1.add_many(&mut create_records, &mut document, vec![Arg::from((CREATE).clone())]);

    assert!(import_response["success"].b());
    assert_eq!(1000, import_response["num_imported"].i());

    // now try to upsert

    let upsert_file = file_lines("/tmp/upsert.jsonl");
    let mut upsert_records: Vec<String> = vec![];

    for json_line in upsert_file.iter() {
        upsert_records.push_back(json_line);
    }

    import_response = coll1.add_many(&mut upsert_records, &mut document, vec![Arg::from((UPSERT).clone())]);

    assert!(import_response["success"].b());
    assert_eq!(1000, import_response["num_imported"].i());
}

#[test]
fn ImportDocumentsUpsertOptional() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING_ARRAY, false, true), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut records: Vec<String> = vec![];

    let mut NUM_RECORDS = 1000;

    for i in 0..NUM_RECORDS {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["points"] = json!(i);
        records.push_back(doc.dump());
    }

    // import records without title

    let mut document = json!({});
    let mut import_response = coll1.add_many(&mut records, &mut document, vec![Arg::from((CREATE).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(1000, import_response["num_imported"].i());

    // upsert documents with title

    records.clear();

    for i in 0..NUM_RECORDS {
        let mut updoc = json!({});
        updoc["id"] = json!((i).to_string());
        updoc["points"] = json!(i);
        updoc["title"] =
            json!(json!([get_text(&words, 10), get_text(&words, 10), get_text(&words, 10), get_text(&words, 10)]));
        records.push_back(updoc.dump());
    }

    import_response = coll1.add_many(&mut records, &mut document, vec![Arg::from((UPSERT).clone())]);

    //LOG(INFO) << "Time taken for first upsert: " << time_micros;

    assert!(import_response["success"].b());
    assert_eq!(1000, import_response["num_imported"].i());

    // run upsert again with title curation

    records.clear();

    for i in 0..NUM_RECORDS {
        let mut updoc = json!({});
        updoc["id"] = json!((i).to_string());
        updoc["points"] = json!(i);
        updoc["title"] =
            json!(json!([get_text(&words, 10), get_text(&words, 10), get_text(&words, 10), get_text(&words, 10)]));
        records.push_back(updoc.dump());
    }

    import_response = coll1.add_many(&mut records, &mut document, vec![Arg::from((UPSERT).clone())]);

    //LOG(INFO) << "Time taken for second upsert: " << time_micros;

    assert!(import_response["success"].b());
    assert_eq!(1000, import_response["num_imported"].i());

    // update records (can contain partial fields)

    records.clear();

    for i in 0..NUM_RECORDS {
        let mut updoc = json!({});
        updoc["id"] = json!((i).to_string());
        // no points field
        updoc["title"] =
            json!(json!([get_text(&words, 10), get_text(&words, 10), get_text(&words, 10), get_text(&words, 10)]));
        records.push_back(updoc.dump());
    }

    import_response = coll1.add_many(&mut records, &mut document, vec![Arg::from((UPDATE).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(1000, import_response["num_imported"].i());
}

#[test]
fn ImportDocuments() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let strstream = infile.join("\n");

    let mut import_records: Vec<String> = vec![];
    import_records.extend(split(&strstream, "\n"));

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, false),
        field!("cast", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();

    // try importing records
    let mut document = json!({});
    let mut import_response = coll_mul_fields.add_many(&mut import_records, &mut document, vec![]);
    assert!(import_response["success"].b());
    assert_eq!(18, import_response["num_imported"].i());

    // now try searching for records

    query_fields = strs(&["title", "starring"]);
    let mut facets: Vec<String> = vec![];

    let mut x = search!(coll_mul_fields, "Will", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]);

    let mut results =
        search!(coll_mul_fields, "Will", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["3", "2", "1", "0"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // verify that empty import is handled gracefully
    let mut empty_records: Vec<String> = vec![];
    import_response = coll_mul_fields.add_many(&mut empty_records, &mut document, vec![]);
    assert!(import_response["success"].b());
    assert_eq!(0, import_response["num_imported"].i());

    // verify that only bad records are rejected, rest must be imported (records 2 and 4 are bad)
    let mut more_records: Vec<String> = strs(&[
        "{\"id\": \"id1\", \"title\": \"Test1\", \"starring\": \"Rand Fish\", \"points\": 12, \"cast\": [\"Tom Skerritt\"] }",
        "{\"title\": 123, \"starring\": \"Jazz Gosh\", \"points\": 23, \"cast\": [\"Tom Skerritt\"] }",
        "{\"title\": \"Test3\", \"starring\": \"Brad Fin\", \"points\": 11, \"cast\": [\"Tom Skerritt\"] }",
        "{\"title\": \"Test4\", \"points\": 55, \"cast\": [\"Tom Skerritt\"] }",
    ]);

    import_response = coll_mul_fields.add_many(
        &mut more_records,
        &mut document,
        vec![
            Arg::from((CREATE).clone()),
            Arg::from(("").clone()),
            Arg::from((DIRTY_VALUES::REJECT).clone()),
            Arg::from((true).clone()),
        ],
    );
    assert!(!import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    let mut import_results = import_res_to_json(&more_records);

    assert_eq!(4 as usize, import_results.size());
    assert!(import_results[0]["success"].b());
    assert!(!import_results[1]["success"].b());
    assert!(import_results[2]["success"].b());
    assert!(!import_results[3]["success"].b());

    assert_eq!("Field `title` must be a string.", import_results[1]["error"].s());
    assert_eq!(
        "Field `starring` has been declared in the schema, but is not found in the document.",
        import_results[3]["error"].s()
    );
    assert_eq!(
        "{\"title\": 123, \"starring\": \"Jazz Gosh\", \"points\": 23, \"cast\": [\"Tom Skerritt\"] }",
        import_results[1]["document"].s()
    );

    // record with duplicate IDs

    more_records = strs(&[
        "{\"id\": \"id2\", \"title\": \"Test1\", \"starring\": \"Rand Fish\", \"points\": 12, \"cast\": [\"Tom Skerritt\"] }",
        "{\"id\": \"id1\", \"title\": \"Test1\", \"starring\": \"Rand Fish\", \"points\": 12, \"cast\": [\"Tom Skerritt\"] }",
    ]);

    import_response = coll_mul_fields.add_many(
        &mut more_records,
        &mut document,
        vec![
            Arg::from((CREATE).clone()),
            Arg::from(("").clone()),
            Arg::from((DIRTY_VALUES::COERCE_OR_REJECT).clone()),
            Arg::from((true).clone()),
        ],
    );

    assert!(!import_response["success"].b());
    assert_eq!(1, import_response["num_imported"].i());

    import_results = import_res_to_json(&more_records);
    assert_eq!(2 as usize, import_results.size());
    assert!(import_results[0]["success"].b());
    assert!(!import_results[1]["success"].b());

    assert_eq!("A document with id id1 already exists.", import_results[1]["error"].s());
    assert_eq!(
        "{\"id\": \"id1\", \"title\": \"Test1\", \"starring\": \"Rand Fish\", \"points\": 12, \"cast\": [\"Tom Skerritt\"] }",
        import_results[1]["document"].s()
    );

    // handle bad import json

    // valid JSON but not a document
    more_records = strs(&["[]"]);
    import_response = coll_mul_fields.add_many(
        &mut more_records,
        &mut document,
        vec![
            Arg::from((CREATE).clone()),
            Arg::from(("").clone()),
            Arg::from((DIRTY_VALUES::COERCE_OR_REJECT).clone()),
            Arg::from((true).clone()),
        ],
    );

    assert!(!import_response["success"].b());
    assert_eq!(0, import_response["num_imported"].i());

    import_results = import_res_to_json(&more_records);
    assert_eq!(1 as usize, import_results.size());

    assert_eq!(false, import_results[0]["success"].b());
    assert_eq!("Bad JSON: not a properly formed document.", import_results[0]["error"].s());
    assert_eq!("[]", import_results[0]["document"].s());

    // invalid JSON
    more_records = strs(&["{"]);
    import_response = coll_mul_fields.add_many(
        &mut more_records,
        &mut document,
        vec![
            Arg::from((CREATE).clone()),
            Arg::from(("").clone()),
            Arg::from((DIRTY_VALUES::COERCE_OR_REJECT).clone()),
            Arg::from((true).clone()),
        ],
    );

    assert!(!import_response["success"].b());
    assert_eq!(0, import_response["num_imported"].i());

    import_results = import_res_to_json(&more_records);
    assert_eq!(1 as usize, import_results.size());

    assert_eq!(false, import_results[0]["success"].b());
    assert_eq!(
        "Bad JSON: [json.exception.parse_error.101] parse error at line 1, column 2: syntax error while parsing object key - unexpected end of input; expected string literal",
        import_results[0]["error"].s()
    );
    assert_eq!("{", import_results[0]["document"].s());

    env.drop_collection("coll_mul_fields");
}

#[test]
fn SearchingWithMissingFields() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // return error without crashing when searching for fields that do not conform to the schema

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("age", field_types::INT32, false),
        field!("years", field_types::INT32_ARRAY, false),
        field!("timestamps", field_types::INT64_ARRAY, false),
        field!("tags", field_types::STRING_ARRAY, true),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC")];

    let coll_array_fields = env.create_collection("coll_array_fields", 4, &fields, "age").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_array_fields.add(&json_line);
    }

    // when a query field mentioned in schema does not exist
    let mut facets: Vec<String> = vec![];
    let mut query_fields_not_found: Vec<String> = strs(&["titlez"]);

    let mut res_op = search!(coll_array_fields, "the", query_fields_not_found, "", facets, sort_fields, [0], 10);
    assert!(!res_op.ok());
    assert_eq!(404, res_op.code());
    assert_eq!("Could not find a field named `titlez` in the schema.", res_op.error());

    // when a query field is an integer field
    res_op = search!(coll_array_fields, "the", ["age"], "", facets, sort_fields, [0], 10);
    assert_eq!(400, res_op.code());
    assert_eq!("Field `age` should be a string or a string array.", res_op.error());

    // when a facet field is not defined in the schema
    res_op = search!(coll_array_fields, "the", ["name"], "", ["timestamps"], sort_fields, [0], 10);
    assert_eq!(404, res_op.code());
    assert_eq!("Could not find a facet field named `timestamps` in the schema.", res_op.error());

    // when a rank field is not defined in the schema
    res_op = search!(coll_array_fields, "the", ["name"], "", EMPTY, [sort_by("timestamps", "ASC")], [0], 10);
    assert_eq!(404, res_op.code());
    assert_eq!("Could not find a field named `timestamps` in the schema for sorting.", res_op.error());

    res_op = search!(coll_array_fields, "the", ["name"], "", EMPTY, [sort_by("_rank", "ASC")], [0], 10);
    assert_eq!(404, res_op.code());
    assert_eq!("Could not find a field named `_rank` in the schema for sorting.", res_op.error());

    env.drop_collection("coll_array_fields");
}

#[test]
fn IndexingWithBadData() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // should not crash when document to-be-indexed doesn't match schema

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("age", field_types::INT32, false),
        field!("average", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC"), sort_by("average", "DESC")];

    let sample_collection = env.create_collection("sample_collection", 4, &fields, "age").get();

    let search_fields_missing_op1 = sample_collection.add("{\"name\": \"foo\", \"age\": 29, \"average\": 78}");
    assert!(!search_fields_missing_op1.ok());
    assert_eq!(
        "Field `tags` has been declared in the schema, but is not found in the document.",
        search_fields_missing_op1.error()
    );

    let search_fields_missing_op2 =
        sample_collection.add("{\"namez\": \"foo\", \"tags\": [], \"age\": 34, \"average\": 78}");
    assert!(!search_fields_missing_op2.ok());
    assert_eq!(
        "Field `name` has been declared in the schema, but is not found in the document.",
        search_fields_missing_op2.error()
    );

    let facet_fields_missing_op1 = sample_collection.add("{\"name\": \"foo\", \"age\": 34, \"average\": 78}");
    assert!(!facet_fields_missing_op1.ok());
    assert_eq!(
        "Field `tags` has been declared in the schema, but is not found in the document.",
        facet_fields_missing_op1.error()
    );

    let mut doc_str = ("{\"name\": \"foo\", \"age\": 34, \"avg\": 78, \"tags\": [\"red\", \"blue\"]}").to_string();
    let sort_fields_missing_op1 = sample_collection.add(&doc_str);
    assert!(!sort_fields_missing_op1.ok());
    assert_eq!(
        "Field `average` has been declared in the schema, but is not found in the document.",
        sort_fields_missing_op1.error()
    );

    // Handle type errors

    doc_str = "{\"name\": \"foo\", \"age\": 34, \"tags\": 22, \"average\": 78}".to_string();
    let bad_facet_field_op = sample_collection.add(&doc_str);
    assert!(!bad_facet_field_op.ok());
    assert_eq!("Field `tags` must be an array.", bad_facet_field_op.error());

    doc_str = "{\"name\": \"foo\", \"age\": 34, \"tags\": [\"red\", 22], \"average\": 78}".to_string();
    let bad_array_field_op = sample_collection.add_with(&doc_str, CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!bad_array_field_op.ok());
    assert_eq!("Field `tags` must be an array of string.", bad_array_field_op.error());

    // with coercion should work
    doc_str = "{\"name\": \"foo\", \"age\": 34, \"tags\": [\"red\", 22], \"average\": 78}".to_string();
    let bad_array_field_coercion_op = sample_collection.add_with(&doc_str, CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(bad_array_field_coercion_op.ok(), "{}", bad_array_field_coercion_op.error());

    doc_str = "{\"name\": \"foo\", \"age\": 34, \"tags\": [], \"average\": 34}".to_string();
    let empty_facet_field_op = sample_collection.add(&doc_str);
    assert!(empty_facet_field_op.ok(), "{}", empty_facet_field_op.error());

    doc_str = "{\"name\": \"foo\", \"age\": [\"34\"], \"tags\": [], \"average\": 34 }".to_string();
    let bad_default_sorting_field_op1 = sample_collection.add(&doc_str);
    assert!(!bad_default_sorting_field_op1.ok());
    assert_eq!("Field `age` must be an int32.", bad_default_sorting_field_op1.error());

    doc_str = "{\"name\": \"foo\", \"tags\": [], \"average\": 34 }".to_string();
    let bad_default_sorting_field_op3 = sample_collection.add(&doc_str);
    assert!(!bad_default_sorting_field_op3.ok());
    assert_eq!(
        "Field `age` has been declared as a default sorting field, but is not found in the document.",
        bad_default_sorting_field_op3.error()
    );

    doc_str = "{\"name\": \"foo\", \"age\": 34, \"tags\": [], \"average\": \"34\"}".to_string();
    let bad_rank_field_op = sample_collection.add_with(&doc_str, CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!bad_rank_field_op.ok());
    assert_eq!("Field `average` must be an int32.", bad_rank_field_op.error());

    doc_str = "{\"name\": \"foo\", \"age\": asdadasd, \"tags\": [], \"average\": 34 }".to_string();
    let bad_default_sorting_field_op4 = sample_collection.add(&doc_str);
    assert!(!bad_default_sorting_field_op4.ok());
    assert_eq!(
        "Bad JSON: [json.exception.parse_error.101] parse error at line 1, column 24: syntax error while parsing value - invalid literal; last read: '\"age\": a'",
        bad_default_sorting_field_op4.error()
    );

    // should return an error when a document with pre-existing id is being added
    let mut doc = ("{\"id\": \"100\", \"name\": \"foo\", \"age\": 29, \"tags\": [], \"average\": 78}").to_string();
    let mut add_op = sample_collection.add(&doc);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = sample_collection.add(&doc);
    assert!(!add_op.ok());
    assert_eq!(409, add_op.code());
    assert_eq!("A document with id 100 already exists.", add_op.error());

    env.drop_collection("sample_collection");
}

#[test]
fn EmptyIndexShouldNotCrash() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
        field!("age", field_types::INT32, false),
        field!("average", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC"), sort_by("average", "DESC")];

    let empty_coll = env.create_collection("empty_coll", 4, &fields, "age").get();

    let mut results = search!(empty_coll, "a", ["name"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());
    env.drop_collection("empty_coll");
}

#[test]
fn IdFieldShouldBeAString() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
        field!("age", field_types::INT32, false),
        field!("average", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC"), sort_by("average", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "age").get();

    let mut doc = json!({});
    doc["id"] = json!(101010);
    doc["name"] = json!("Jane");
    doc["age"] = json!(25);
    doc["average"] = json!(98);
    doc["tags"] = json!(json!([]));
    doc["tags"].push_back("tag1");

    let mut inserted_id_op = coll1.add(doc.dump());
    assert!(!inserted_id_op.ok());
    assert_eq!("Document's `id` field should be a string.", inserted_id_op.error());

    env.drop_collection("coll1");
}

#[test]
fn AnIntegerCanBePassedToAFloatField() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("average", field_types::FLOAT, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("average", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "average").get();

    let mut doc = json!({});
    doc["id"] = json!("101010");
    doc["name"] = json!("Jane");
    doc["average"] = json!(98);

    let mut inserted_id_op = coll1.add(doc.dump());
    assert!(inserted_id_op.ok(), "{}", inserted_id_op.error());
    env.drop_collection("coll1");
}

#[test]
fn DeletionOfADocument() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    env.drop_collection("collection");

    let infile = fixture_lines("test/documents.jsonl");

    let mut search_fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut query_fields: Vec<String> = strs(&["title"]);
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let collection_for_del = env.create_collection("collection_for_del", 4, &search_fields, "points").get();

    let mut json_line = String::new();
    let mut num_keys = 0;

    // dummy record for record id 0: to make the test record IDs to match with line numbers
    json_line = "{\"points\":10,\"title\":\"z\"}".to_string();
    collection_for_del.add(&json_line);

    for json_line in infile.iter() {
        collection_for_del.add(&json_line);
    }

    assert_eq!(25, collection_for_del.get_num_documents());

    let mut results = json!({});

    // asserts before removing any record
    results =
        search!(collection_for_del, "cryogenic", query_fields, "", EMPTY, sort_fields, [0], 5, 1, FREQUENCY, [false])
            .get();
    assert_eq!(1 as usize, results["hits"].size());

    num_keys = env.store_num_keys();
    assert_eq!(25 + 25 + 4, num_keys); // 25 records, 25 id mapping, 4 meta keys

    // actually remove a record now
    collection_for_del.remove("1");

    results =
        search!(collection_for_del, "cryogenic", query_fields, "", EMPTY, sort_fields, [0], 5, 1, FREQUENCY, [false])
            .get();
    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"]);

    results =
        search!(collection_for_del, "archives", query_fields, "", EMPTY, sort_fields, [0], 5, 1, FREQUENCY, [false])
            .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1, results["found"]);

    collection_for_del.remove("foo"); // custom id record
    results =
        search!(collection_for_del, "martian", query_fields, "", EMPTY, sort_fields, [0], 5, 1, FREQUENCY, [false])
            .get();
    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"]);

    // delete all records
    for id in 0..=25 {
        collection_for_del.remove((id).to_string());
    }

    assert_eq!(0, collection_for_del.get_num_documents());

    num_keys = env.store_num_keys();
    assert_eq!(4, num_keys);

    env.drop_collection("collection_for_del");
}

#[test]
fn DeletionOfDocumentSingularFields() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("str", field_types::STRING, false),
        field!("int32", field_types::INT32, false),
        field!("int64", field_types::INT64, false),
        field!("float", field_types::FLOAT, false),
        field!("bool", field_types::BOOL, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("int32", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "int32").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["str"] = json!("[NEW] Cell Phone Cases, Holders & Clips!");
    doc["int32"] = json!(100032);
    doc["int64"] = json!(1582369739000i64);
    doc["float"] = json!(-293.24);
    doc["bool"] = json!(true);

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut res = search!(
        coll1,
        "phone",
        ["str"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10
    )
    .get();

    assert_eq!(1, res["found"]);

    let mut rem_op = coll1.remove("100");

    assert!(rem_op.ok(), "{}", rem_op.error());

    res = search!(
        coll1,
        "phone",
        ["str"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10
    )
    .get();

    assert_eq!(0, res["found"].i());

    // also assert against the actual index
    let index = coll1._get_index(); // seq id will always be zero for first document
    let mut search_index = index._get_search_index();
    let mut numerical_index = index._get_numerical_index();

    let mut str_tree = search_index["str"].clone();
    let mut int32_tree = numerical_index["int32"].clone();
    let mut int64_tree = numerical_index["int64"].clone();
    let mut float_tree = numerical_index["float"].clone();
    let mut bool_tree = numerical_index["bool"].clone();

    assert_eq!(0, art_size(str_tree));

    assert_eq!(0 as usize, int32_tree.size());
    assert_eq!(0 as usize, int64_tree.size());
    assert_eq!(0 as usize, float_tree.size());
    assert_eq!(0 as usize, bool_tree.size());

    env.drop_collection("coll1");
}

#[test]
fn DeletionOfDocumentArrayFields() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("strarray", field_types::STRING_ARRAY, false),
        field!("int32array", field_types::INT32_ARRAY, false),
        field!("int64array", field_types::INT64_ARRAY, false),
        field!("floatarray", field_types::FLOAT_ARRAY, false),
        field!("boolarray", field_types::BOOL_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["strarray"] = json!(json!(["Cell Phones", "Cell Phone Accessories", "Cell Phone Cases & Clips"]));
    doc["int32array"] = json!(json!([100, 200, 300]));
    doc["int64array"] = json!(json!([1582369739000i64, 1582369739000i64, 1582369739000i64]));
    doc["floatarray"] = json!(json!([19.99, 400.999]));
    doc["boolarray"] = json!(json!([true, false, true]));
    doc["points"] = json!(25);

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut res = search!(
        coll1,
        "phone",
        ["strarray"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10
    )
    .get();

    assert_eq!(1, res["found"].i());

    let mut rem_op = coll1.remove("100");

    assert!(rem_op.ok(), "{}", rem_op.error());

    res = search!(
        coll1,
        "phone",
        ["strarray"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10
    )
    .get();

    assert_eq!(0, res["found"].i());

    // also assert against the actual index
    let index = coll1._get_index(); // seq id will always be zero for first document
    let mut search_index = index._get_search_index();
    let mut numerical_index = index._get_numerical_index();

    let mut strarray_tree = search_index["strarray"].clone();
    let mut int32array_tree = numerical_index["int32array"].clone();
    let mut int64array_tree = numerical_index["int64array"].clone();
    let mut floatarray_tree = numerical_index["floatarray"].clone();
    let mut boolarray_tree = numerical_index["boolarray"].clone();

    assert_eq!(0, art_size(strarray_tree));

    assert_eq!(0 as usize, int32array_tree.size());
    assert_eq!(0 as usize, int64array_tree.size());
    assert_eq!(0 as usize, floatarray_tree.size());
    assert_eq!(0 as usize, boolarray_tree.size());

    env.drop_collection("coll1");
}

#[test]
fn SearchLargeTextField() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![field!("text", field_types::STRING, false), field!("age", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by(sort_field_const::text_match, "DESC"), sort_by("age", "DESC")];

    let coll_large_text = env.create_collection("coll_large_text", 4, &fields, "age").get();

    let mut json_line = String::new();
    let infile = fixture_lines("test/large_text_field.jsonl");

    for json_line in infile.iter() {
        coll_large_text.add(&json_line);
    }

    let mut res_op = search!(coll_large_text, "eguilazer", ["text"], "", EMPTY, sort_fields, [0], 10);
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(1 as usize, results["hits"].size());

    res_op = search!(coll_large_text, "tristique", ["text"], "", EMPTY, sort_fields, [0], 10);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();
    assert_eq!(2 as usize, results["hits"].size());

    // query whose length exceeds maximum highlight window (match score's WINDOW_SIZE)
    res_op = search!(
        coll_large_text,
        "Phasellus non tristique elit Praesent non arcu id lectus accumsan venenatis at",
        ["text"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10
    );

    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();

    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // only single matched token in match window

    res_op = search!(coll_large_text, "molestie maecenas accumsan", ["text"], "", EMPTY, sort_fields, [0], 10);
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();

    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!(
        "non arcu id lectus <mark>accumsan</mark> venenatis at at justo.",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    env.drop_collection("coll_large_text");
}

#[test]
fn PruneFieldsFromDocument() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut document = get_prune_doc();
    prune_doc!(document, ["one", "two"], EMPTY);
    assert_eq!(2 as usize, document.size());
    assert_eq!(1, document["one"]);
    assert_eq!(2, document["two"]);

    // exclude takes precedence
    document = get_prune_doc();
    prune_doc!(document, ["one"], ["one"]);
    assert_eq!(0 as usize, document.size());

    // when no inclusion is specified, should return all fields not mentioned by exclusion list
    document = get_prune_doc();
    prune_doc!(document, EMPTY, ["three"], "");
    assert_eq!(3 as usize, document.size());
    assert_eq!(1, document["one"]);
    assert_eq!(2, document["two"]);
    assert_eq!(4, document["four"]);

    document = get_prune_doc();
    prune_doc!(document, EMPTY, EMPTY, "");
    assert_eq!(4 as usize, document.size());

    // when included field does not exist
    document = get_prune_doc();
    prune_doc!(document, ["notfound"], EMPTY, "");
    assert_eq!(0 as usize, document.size());

    // when excluded field does not exist
    document = get_prune_doc();
    prune_doc!(document, EMPTY, ["notfound"], "");
    assert_eq!(4 as usize, document.size());

    // Wildcard expansion happens against the schema before pruning. A raw
    // wildcard must not remove stored-only fields from an arbitrary document.
    document = get_prune_doc();
    prune_doc!(document, EMPTY, ["*"], "");
    assert_eq!(4 as usize, document.size());

    // included set is prefix of allowed fields
    document = get_prune_doc();
    prune_doc!(document, ["ones"], EMPTY, "");
    assert_eq!(0 as usize, document.size());
}

#[test]
fn StringArrayFieldShouldNotAllowPlainString() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("categories", field_types::STRING_ARRAY, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["categories"] = json!("Should not be allowed!");
    doc["points"] = json!(25);

    let mut add_op = coll1.add(doc.dump());
    assert!(!add_op.ok());
    assert_eq!("Field `categories` must be an array.", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn SearchHighlightShouldFollowThreshold() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("The quick brown fox jumped over the lazy dog and ran straight to the forest to sleep.");
    doc["points"] = json!(25);

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    // first with a large threshold

    let mut res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        ""
    )
    .get();

    assert_eq!(
        "The quick brown fox jumped over the <mark>lazy</mark> dog and ran straight to the forest to sleep.",
        res["hits"][0]["highlights"][0]["snippet"].s()
    );

    // now with with a small threshold (will show only 4 words either side of the matched token)

    res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5
    )
    .get();

    assert_eq!(
        "fox jumped over the <mark>lazy</mark> dog and ran straight",
        res["hits"][0]["highlights"][0]["snippet"].s()
    );

    // specify the number of surrounding tokens to return
    let mut highlight_affix_num_tokens = 2;

    res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        highlight_affix_num_tokens
    )
    .get();
    assert_eq!("over the <mark>lazy</mark> dog and", res["hits"][0]["highlights"][0]["snippet"].s());

    highlight_affix_num_tokens = 0;
    res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        highlight_affix_num_tokens
    )
    .get();
    assert_eq!("<mark>lazy</mark>", res["hits"][0]["highlights"][0]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn SearchHighlightShouldUseHighlightTags() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("The quick brown  fox jumped over the  lazy fox. "); // adding some extra spaces
    doc["points"] = json!(25);

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    // use non-default highlighting tags

    let mut res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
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
        "<em class=\"h\">",
        "</em>"
    )
    .get();

    assert_eq!(
        "The quick brown  fox jumped over the  <em class=\"h\">lazy</em> fox. ",
        res["hits"][0]["highlights"][0]["snippet"].s()
    );

    env.drop_collection("coll1");
}

#[test]
fn SearchHighlightWithNewLine() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("Blah, blah\nStark Industries");
    doc["points"] = json!(25);

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut res = search!(
        coll1,
        "stark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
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
        0
    )
    .get();

    assert_eq!("Blah, blah\n<mark>Stark</mark> Industries", res["hits"][0]["highlights"][0]["snippet"].s());

    assert_eq!("Stark", res["hits"][0]["highlights"][0]["matched_tokens"][0].s());

    env.drop_collection("coll1");
}

#[test]
fn UpdateDocument() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, true),
        field!("tags", field_types::STRING_ARRAY, true, true),
        field!("points", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("The quick brown fox jumped over the lazy dog and ran straight to the forest to sleep.");
    doc["tags"] = json!(json!(["NEWS", "LAZY"]));
    doc["points"] = json!(25);

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(
        "The quick brown fox jumped over the lazy dog and ran straight to the forest to sleep.",
        res["hits"][0]["document"]["title"].s()
    );

    // reindex the document entirely again verbatim and try querying
    add_op = coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    assert_eq!(1, coll1.get_num_documents());

    res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(1 as usize, res["facet_counts"].size());
    assert_eq!("tags", res["facet_counts"][0]["field_name"].s());
    assert_eq!(2 as usize, res["facet_counts"][0]["counts"].size());

    assert_eq!("NEWS", res["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, res["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("LAZY", res["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!(1, res["facet_counts"][0]["counts"][1]["count"]);

    // upsert only part of the document -- document should be REPLACED
    let mut partial_doc = doc.clone();
    partial_doc.erase("tags");
    add_op = coll1.add_with(partial_doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert!(!res["hits"][0].contains("tags"));

    // upserting without a mandatory field should be an error
    partial_doc = doc.clone();
    partial_doc.erase("title");
    add_op = coll1.add_with(partial_doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `title` has been declared in the schema, but is not found in the document.", add_op.error());

    // try changing the title and searching for an older token
    doc["title"] = json!("The quick brown fox.");
    add_op = coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert_eq!(1, coll1.get_num_documents());

    res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(0 as usize, res["hits"].size());

    res = search!(
        coll1,
        "quick",
        ["title"],
        "",
        ["title"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("The quick brown fox.", res["hits"][0]["document"]["title"].s());

    // try to update document tags without `id`
    let mut doc2 = json!({});
    doc2["tags"] = json!(json!(["SENTENCE"]));
    add_op = coll1.add_with(doc2.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("For update, the `id` key must be provided.", add_op.error());

    // now change tags with id
    doc2["id"] = json!("100");
    add_op = coll1.add_with(doc2.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // check for old tag
    res = search!(
        coll1,
        "NEWS",
        ["tags"],
        "",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(0 as usize, res["hits"].size());

    // now check for new tag and also try faceting on that field
    res = search!(
        coll1,
        "SENTENCE",
        ["tags"],
        "",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("SENTENCE", res["facet_counts"][0]["counts"][0]["value"].s());

    // try changing points
    let mut doc3 = json!({});
    doc3["points"] = json!(99);
    doc3["id"] = json!("100");

    add_op = coll1.add_with(doc3.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    res = search!(
        coll1,
        "*",
        ["tags"],
        "points: > 90",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(99, res["hits"][0]["document"]["points"].i());

    // id can be passed by param
    let mut doc4 = json!({});
    doc4["points"] = json!(105);

    add_op = coll1.add_with(doc4.dump(), UPDATE, "100", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    res = search!(
        coll1,
        "*",
        ["tags"],
        "points: > 101",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(105, res["hits"][0]["document"]["points"].i());

    // try to change a field with bad value and verify that old document is put back
    doc4["points"] = json!("abc");
    add_op = coll1.add_with(doc4.dump(), UPDATE, "100", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `points` must be an int32.", add_op.error());

    res = search!(
        coll1,
        "*",
        ["tags"],
        "points: > 101",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(105, res["hits"][0]["document"]["points"].i());

    // when explicit path id does not match doc id, error should be returned
    let mut doc5 = json!({});
    doc5["id"] = json!("800");
    doc5["title"] = json!("The Secret Seven");
    doc5["points"] = json!(250);
    doc5["tags"] = json!(json!(["BOOK", "ENID BLYTON"]));

    add_op = coll1.add_with(doc5.dump(), UPSERT, "799", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(400, add_op.code());
    assert_eq!("The `id` of the resource does not match the `id` in the JSON body.", add_op.error());

    // passing an empty id should not succeed
    let mut doc6 = json!({});
    doc6["id"] = json!("");
    doc6["title"] = json!("The Secret Seven");
    doc6["points"] = json!(250);
    doc6["tags"] = json!(json!(["BOOK", "ENID BLYTON"]));

    add_op = coll1.add_with(doc6.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!(400, add_op.code());
    assert_eq!("The `id` should not be empty.", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn UpdateDocuments() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
        "name": "update_docs_collection",
        "enable_nested_fields": true,
        "fields": [
          {"name": "user_name", "type": "string", "facet": true},
          {"name": "likes", "type": "int32"},
          {"name": "content", "type": "object"}
        ],
        "default_sorting_field": "likes"
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let update_docs_collection = op.get();

    let mut json_lines: Vec<String> = strs(&[
        r#"{"user_name": "fat_cat","likes": 5215,"content": {"title": "cat data 1", "body": "cd1"}}"#,
        r#"{"user_name": "fast_dog","likes": 273,"content": {"title": "dog data 1", "body": "dd1"}}"#,
        r#"{"user_name": "fat_cat","likes": 2133,"content": {"title": "cat data 2", "body": "cd2"}}"#,
        r#"{"user_name": "fast_dog","likes": 9754,"content": {"title": "dog data 2", "body": "dd2"}}"#,
        r#"{"user_name": "fast_dog","likes": 576,"content": {"title": "dog data 3", "body": "dd3"}}"#,
    ]);

    for json in json_lines.iter() {
        let mut add_op = update_docs_collection.add(&json);
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("likes", "DESC")];

    let mut res = search!(update_docs_collection, "cat data", ["content"], "", EMPTY, sort_fields, [0], 10).get();
    assert_eq!(2 as usize, res["hits"].size());
    for i in 0..res["hits"].size() {
        assert_eq!("fat_cat", res["hits"][i]["document"]["user_name"].s());
    }

    let mut document = json!({});
    document["user_name"] = json!("slim_cat");
    let mut dirty_values = String::new();
    let mut validate_field_names = false;

    let mut update_op = update_docs_collection.update_matching_filter(
        "foo:=fat_cat",
        document.dump(),
        &dirty_values,
        validate_field_names,
        1000,
    );
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(0, update_op.get()["num_updated"]);

    update_op =
        update_docs_collection.update_matching_filter("user_name:=fat_cat", document.dump(), &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(2, update_op.get()["num_updated"]);

    res = search!(update_docs_collection, "cat data", ["content"], "", EMPTY, sort_fields, [0], 10).get();
    assert_eq!(2 as usize, res["hits"].size());
    for i in 0..res["hits"].size() {
        assert_eq!("slim_cat", res["hits"][i]["document"]["user_name"].s());
    }

    validate_field_names = true.clone();

    // Test batching
    res = search!(update_docs_collection, "dog data", ["content"], "", EMPTY, sort_fields, [0], 10).get();
    assert_eq!(3 as usize, res["hits"].size());
    for i in 0..res["hits"].size() {
        assert_eq!("fast_dog", res["hits"][i]["document"]["user_name"].s());
    }

    document["user_name"] = json!("lazy_dog");
    update_op = update_docs_collection.update_matching_filter(
        "user_name:=fast_dog",
        document.dump(),
        &dirty_values,
        validate_field_names,
        2,
    );
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(3, update_op.get()["num_updated"]);

    res = search!(update_docs_collection, "dog data", ["content"], "", EMPTY, sort_fields, [0], 10).get();
    assert_eq!(3 as usize, res["hits"].size());
    for i in 0..res["hits"].size() {
        assert_eq!("lazy_dog", res["hits"][i]["document"]["user_name"].s());
    }

    // Test nested fields updation
    res = search!(update_docs_collection, "*", EMPTY, "user_name:=slim_cat", EMPTY, sort_fields, [0], 10).get();
    assert_eq!(2 as usize, res["hits"].size());
    for i in 0..res["hits"].size() {
        assert_eq!(
            format!("{}{}", "cat data ", (i + 1).to_string()),
            res["hits"][i]["document"]["content"]["title"].s()
        );
    }

    document.clear();
    document["content"]["title"] = json!("fancy cat title");

    update_op = update_docs_collection.update_matching_filter(
        "user_name:=slim_cat",
        document.dump(),
        &dirty_values,
        validate_field_names,
        2,
    );
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(2, update_op.get()["num_updated"]);

    res = search!(update_docs_collection, "*", EMPTY, "user_name:=slim_cat", EMPTY, sort_fields, [0], 10).get();
    assert_eq!(2 as usize, res["hits"].size());
    for i in 0..res["hits"].size() {
        assert_eq!("fancy cat title", res["hits"][i]["document"]["content"]["title"].s());
    }

    // Test all document updation
    res = search!(update_docs_collection, "*", EMPTY, "", EMPTY, sort_fields, [0], 10).get();
    assert_eq!(5 as usize, res["hits"].size());
    for i in 0..res["hits"].size() {
        assert_ne!(0, res["hits"][i]["document"]["likes"].i());
    }

    document.clear();
    document["likes"] = json!(0);

    update_op =
        update_docs_collection.update_matching_filter("*", document.dump(), &dirty_values, validate_field_names, 2);
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(5, update_op.get()["num_updated"]);

    res = search!(update_docs_collection, "*", EMPTY, "", EMPTY, sort_fields, [0], 10).get();
    assert_eq!(5 as usize, res["hits"].size());
    for i in 0..res["hits"].size() {
        assert_eq!(0, res["hits"][i]["document"]["likes"].i());
    }

    env.drop_collection("update_docs_collection");
}

#[test]
fn UpdateDocumentSorting() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, true),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("100");
    doc1["title"] = json!("The quick brown fox jumped over the lazy dog and ran straight to the forest to sleep.");
    doc1["tags"] = json!(json!(["NEWS", "LAZY"]));
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("101");
    doc2["title"] = json!("The random sentence.");
    doc2["tags"] = json!(json!(["RANDOM"]));
    doc2["points"] = json!(101);

    let mut add_op = coll1.add(doc1.dump());
    coll1.add(doc2.dump());

    let mut res = search!(
        coll1,
        "*",
        ["tags"],
        "",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(101, res["hits"][0]["document"]["points"].i());
    assert_eq!("101", res["hits"][0]["document"]["id"].s());

    assert_eq!(100, res["hits"][1]["document"]["points"].i());
    assert_eq!("100", res["hits"][1]["document"]["id"].s());

    // now update doc1 points from 100 . 1000 and it should bubble up
    doc1["points"] = json!(1000);
    coll1.add_with(doc1.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);

    res = search!(
        coll1,
        "*",
        ["tags"],
        "",
        ["tags"],
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(1000, res["hits"][0]["document"]["points"].i());
    assert_eq!("100", res["hits"][0]["document"]["id"].s());

    assert_eq!(101, res["hits"][1]["document"]["points"].i());
    assert_eq!("101", res["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn UpdateDocumentUnIndexedField() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("The quick brown fox jumped over the lazy dog and ran straight to the forest to sleep.");
    doc["foo"] = json!("foo1");
    doc["points"] = json!(25);

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(
        "The quick brown fox jumped over the lazy dog and ran straight to the forest to sleep.",
        res["hits"][0]["document"]["title"].s()
    );

    // reindex the document again by changing only the unindexed field
    doc["foo"] = json!("foo2");
    add_op = coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("foo2", res["hits"][0]["document"]["foo"].s());

    env.drop_collection("coll1");
}

#[test]
fn SearchHighlightFieldFully() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, true),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("The quick brown fox jumped over the lazy dog and ran straight to the forest to sleep.");
    doc["tags"] = json!(json!(["NEWS", "LAZY"]));
    doc["points"] = json!(25);

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    // look for fully highlighted value in response

    let mut res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title"
    )
    .get();

    assert_eq!(1 as usize, res["hits"][0]["highlights"].size());
    assert_eq!(
        "The quick brown fox jumped over the <mark>lazy</mark> dog and ran straight to the forest to sleep.",
        res["hits"][0]["highlights"][0]["value"].s()
    );

    // should not return value key when highlight_full_fields is not specified
    res = search!(
        coll1,
        "lazy",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        ""
    )
    .get();

    assert_eq!(3 as usize, res["hits"][0]["highlights"][0].size());

    // query multiple fields
    res = search!(
        coll1,
        "lazy",
        ["title", "tags"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "title, tags"
    )
    .get();

    assert_eq!(2 as usize, res["hits"][0]["highlights"].size());

    assert_eq!("tags", res["hits"][0]["highlights"][0]["field"]);
    assert_eq!(1 as usize, res["hits"][0]["highlights"][0]["values"].size());
    assert_eq!("<mark>LAZY</mark>", res["hits"][0]["highlights"][0]["values"][0].s());
    assert_eq!(1 as usize, res["hits"][0]["highlights"][0]["snippets"].size());
    assert_eq!("<mark>LAZY</mark>", res["hits"][0]["highlights"][0]["snippets"][0].s());

    assert_eq!(
        "The quick brown fox jumped over the <mark>lazy</mark> dog and ran straight to the forest to sleep.",
        res["hits"][0]["highlights"][1]["value"].s()
    );
    assert_eq!("title", res["hits"][0]["highlights"][1]["field"]);
    assert_eq!(1 as usize, res["hits"][0]["highlights"][1]["matched_tokens"].size());
    assert_eq!("lazy", res["hits"][0]["highlights"][1]["matched_tokens"][0].s());

    // excluded fields should not be returned in highlights section
    let mut excluded_fields = set(&["tags"]);
    res = search!(
        coll1,
        "lazy",
        ["title", "tags"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        excluded_fields,
        10,
        "",
        5,
        5,
        "title, tags"
    )
    .get();

    assert_eq!(1 as usize, res["hits"][0]["highlights"].size());
    assert_eq!(
        "The quick brown fox jumped over the <mark>lazy</mark> dog and ran straight to the forest to sleep.",
        res["hits"][0]["highlights"][0]["value"].s()
    );

    // when all fields are excluded
    excluded_fields = set(&["tags", "title"]);
    res = search!(
        coll1,
        "lazy",
        ["title", "tags"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        excluded_fields,
        10,
        "",
        5,
        5,
        "title, tags"
    )
    .get();
    assert_eq!(0 as usize, res["hits"][0]["highlights"].size());

    env.drop_collection("coll1");
}

#[test]
fn OptionalFields() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, true, true),
        field!("max", field_types::INT32, false),
        field!("scores", field_types::INT64_ARRAY, false, true),
        field!("average", field_types::FLOAT, false, true),
        field!("is_valid", field_types::BOOL, false, true),
    ];

    let coll1 = env.create_collection("coll1", 4, &fields, "max").get();

    let infile = fixture_lines("test/optional_fields.jsonl");

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut add_op = coll1.add(&json_line);
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    // first must be able to fetch all records (i.e. all must have been indexed)

    let mut res = search!(coll1, "*", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(6, res["found"].i());

    // search on optional `description` field
    res = search!(coll1, "book", ["description"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(5, res["found"].i());

    // filter on optional `average` field
    res = search!(coll1, "the", ["title"], "average: >0", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(5, res["found"].i());

    // facet on optional `description` field
    res = search!(coll1, "the", ["title"], "", ["description"], EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(6, res["found"].i());
    assert_eq!(5, res["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("description", res["facet_counts"][0]["field_name"].s());

    // sort_by optional `average` field should be allowed (default used for missing values)
    let mut sort_fields: Vec<SortBy> = vec![sort_by("average", "DESC")];
    let mut res_op = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(res_op.ok(), "{}", res_op.error());
    res = res_op.get();

    assert_eq!(6, res["found"].i());
    assert_eq!(0, res["hits"][5]["document"].count("average")); // record with missing average is last

    // try deleting a record having optional field
    let mut remove_op = coll1.remove("1");
    assert!(remove_op.ok(), "{}", remove_op.error());

    // try fetching the schema (should contain optional field)
    let mut coll_summary = coll1.get_summary_json();
    assert_eq!("title", coll_summary["fields"][0]["name"].s());
    assert_eq!("string", coll_summary["fields"][0]["type"].s());
    assert!(!coll_summary["fields"][0]["facet"].b());
    assert!(!coll_summary["fields"][0]["optional"].b());

    assert_eq!("description", coll_summary["fields"][1]["name"].s());
    assert_eq!("string", coll_summary["fields"][1]["type"].s());
    assert!(coll_summary["fields"][1]["facet"].b());
    assert!(coll_summary["fields"][1]["optional"].b());

    // default sorting field should not be declared optional
    fields = vec![field!("title", field_types::STRING, false), field!("score", field_types::INT32, false, true)];

    let mut create_op = env.create_collection("coll2", 4, &fields, "score");

    assert!(!create_op.ok());
    assert_eq!("Default sorting field `score` cannot be an optional field.", create_op.error());

    env.drop_collection("coll1");
}

#[test]
fn OptionalFieldCanBeNull() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false, true),
        field!("genres", field_types::STRING_ARRAY, false, true),
        field!("launch_year", field_types::INT32, false, true),
        field!("updated_at", field_types::INT64, false, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});

    doc["id"] = json!("0");
    doc["title"] = json!("Beat it");
    doc["artist"] = json!(Value::Null);
    doc["genres"] = json!(Value::Null);
    doc["launch_year"] = json!(Value::Null);
    doc["updated_at"] = json!(Value::Null);
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    assert_eq!(2, coll1._get_index()._get_search_index()["title"].size);
    assert_eq!(0, coll1._get_index()._get_search_index()["artist"].size);
    assert_eq!(0, coll1._get_index()._get_search_index()["genres"].size);

    let mut results = search!(coll1, "beat", ["title", "artist"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn EmptyStringNotIndexed() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false, true),
        field!("genres", field_types::STRING_ARRAY, false, true),
        field!("launch_year", field_types::STRING, false, true),
        field!("labels", field_types::STRING_ARRAY, false, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});

    doc["id"] = json!("0");
    doc["title"] = json!("Beat it");
    doc["artist"] = json!("");
    doc["launch_year"] = json!(" ");
    doc["genres"] = json!(json!([""]));
    doc["labels"] = json!(json!(["song", " ", ""]));
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "beat", ["title", "artist"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!(2, coll1._get_index()._get_search_index()["title"].size);
    assert_eq!(0, coll1._get_index()._get_search_index()["artist"].size);
    assert_eq!(0, coll1._get_index()._get_search_index()["launch_year"].size);
    assert_eq!(0, coll1._get_index()._get_search_index()["genres"].size);
    assert_eq!(1, coll1._get_index()._get_search_index()["labels"].size);

    env.drop_collection("coll1");
}

#[test]
fn WildcardQueryReturnsResultsBasedOnPerPageParam() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut facets: Vec<String> = vec![];
    let empty = EMPTY;
    let mut results = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        12,
        1,
        FREQUENCY,
        [false],
        1000,
        empty,
        empty,
        10
    )
    .get();

    assert_eq!(12 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    // should match collection size
    results = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        100,
        1,
        FREQUENCY,
        [false],
        1000,
        empty,
        empty,
        10
    )
    .get();

    assert_eq!(25 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    // cannot fetch more than in-built limit of 250
    let mut res_op = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        251,
        1,
        FREQUENCY,
        [false],
        1000,
        empty,
        empty,
        10
    );
    assert!(!res_op.ok());
    assert_eq!(422, res_op.code());
    assert_eq!("Only upto 250 hits can be fetched per page.", res_op.error());

    // when page number is 0, just fetch first page
    results = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        0,
        FREQUENCY,
        [false],
        1000,
        empty,
        empty,
        10
    )
    .get();
    assert_eq!(10 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    // do pagination

    results = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        1000,
        empty,
        empty,
        10
    )
    .get();

    assert_eq!(10 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    results = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        2,
        FREQUENCY,
        [false],
        1000,
        empty,
        empty,
        10
    )
    .get();

    assert_eq!(10 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    results = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        3,
        FREQUENCY,
        [false],
        1000,
        empty,
        empty,
        10
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    // enforce limit_hits
    let mut limit_hits = 20;
    results = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        10,
        3,
        FREQUENCY,
        [false],
        1000,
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
        [1],
        limit_hits
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());

    results = search!(
        collection,
        "*",
        query_fields,
        "",
        facets,
        sort_fields,
        [0],
        15,
        2,
        FREQUENCY,
        [false],
        1000,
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
        [1],
        limit_hits
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(25, results["found"].i());
}

#[test]
fn RemoveIfFound() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    for i in 0..10 {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        coll1.add(doc.dump());
    }

    let mut res = search!(
        coll1,
        "*",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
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
        0
    )
    .get();

    assert_eq!(10, res["found"].i());

    // removing found doc
    let mut found_op = coll1.remove_if_found(0);
    assert!(found_op.ok(), "{}", found_op.error());
    assert!(found_op.get());

    let mut get_op = coll1.get("0");
    assert!(!get_op.ok());
    assert_eq!(404, get_op.code());

    // removing doc not found
    found_op = coll1.remove_if_found(100);
    assert!(found_op.ok(), "{}", found_op.error());
    assert!(!found_op.get());

    env.drop_collection("coll1");
}

#[test]
fn CreateCollectionInvalidFieldType() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![field!("title", "blah", true), field!("points", "int", false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    env.drop_collection("coll1");

    let mut create_op = env.create_collection("coll1", 4, &fields, "points");

    assert!(!create_op.ok());
    assert_eq!("Field `title` has an invalid data type `blah`, see docs for supported data types.", create_op.error());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldRelevance() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Down There by the Train", "Dustin Kensrue"]),
        strs(&["Down There by the Train", "Gord Downie"]),
        strs(&["State Trooper", "Dustin Kensrue"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "Dustin Kensrue Down There by the Train",
        ["title", "artist"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    let mut expected_ids: Vec<i64> = vec![0, 1, 2];

    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], (results["hits"][i]["document"]["id"].s()).parse::<i64>().unwrap());
    }

    assert_eq!(
        "<mark>Down</mark> <mark>There</mark> <mark>by</mark> <mark>the</mark> <mark>Train</mark>",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    assert_eq!(
        "<mark>Down</mark> <mark>There</mark> <mark>by</mark> <mark>the</mark> <mark>Train</mark>",
        results["hits"][1]["highlights"][0]["snippet"].s()
    );

    assert_eq!("<mark>Dustin</mark> <mark>Kensrue</mark>", results["hits"][2]["highlights"][0]["snippet"].s());

    // remove documents, reindex in another order and search again
    for i in 0..expected_ids.size() {
        coll1.remove_if_found(i);
    }

    records = vec![
        strs(&["State Trooper", "Dustin Kensrue"]),
        strs(&["Down There by the Train", "Gord Downie"]),
        strs(&["Down There by the Train", "Dustin Kensrue"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    results = search!(
        coll1,
        "Dustin Kensrue Down There by the Train",
        ["title", "artist"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    expected_ids = vec![2, 1, 0];

    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], (results["hits"][i]["document"]["id"].s()).parse::<i64>().unwrap());
    }

    // with exclude token syntax
    results = search!(
        coll1,
        "-downie dustin kensrue down there by the train",
        ["title", "artist"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    expected_ids = vec![2, 0];

    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], (results["hits"][i]["document"]["id"].s()).parse::<i64>().unwrap());
    }

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldRelevance2() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["A Daikon Freestyle", "Ghosts on a Trampoline"]), strs(&["Leaving on a Jetplane", "Coby Grant"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "on a jetplane", ["title", "artist"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!(1, results["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    // changing weights to favor artist still favors title because it contains all tokens of the query

    results = search!(
        coll1,
        "on a jetplane",
        ["title", "artist"],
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

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!(1, results["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    // use same weights

    results = search!(
        coll1,
        "on a jetplane",
        ["title", "artist"],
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

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!(1, results["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    // add weights to favor artist without all tokens in a query being found in a field

    results = search!(
        coll1,
        "on a helicopter",
        ["title", "artist"],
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

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(1, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!(1, results["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    env.drop_collection("coll1");
}

#[test]
fn FieldWeightsNotProper() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // when weights are not given properly

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut results_op = search!(
        coll1,
        "on a jetplane",
        ["title", "artist"],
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1]
    );

    assert!(!results_op.ok());
    assert_eq!(
        "Number of weights in `query_by_weights` does not match number of `query_by` fields.",
        results_op.error()
    );

    results_op = search!(
        coll1,
        "on a jetplane",
        ["title"],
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [2, 1]
    );

    assert!(!results_op.ok());
    assert_eq!(
        "Number of weights in `query_by_weights` does not match number of `query_by` fields.",
        results_op.error()
    );

    // empty weights are fine (will be defaulted to)

    results_op = search!(
        coll1,
        "on a jetplane",
        ["title"],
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        EMPTY
    );

    assert!(results_op.ok(), "{}", results_op.error());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldRelevance3() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Taylor Swift Karaoke: reputation", "Taylor Swift"]), strs(&["Style", "Taylor Swift"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "style taylor swift",
        ["title", "artist"],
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

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!(1, results["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    results = search!(
        coll1,
        "swift",
        ["title", "artist"],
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

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!(0, results["hits"][0]["text_match_info"]["num_tokens_dropped"]);
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!(0, results["hits"][1]["text_match_info"]["num_tokens_dropped"]);

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldRelevance4() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Maddras Dreams", "Chennai King"]), strs(&["Maddurai Express", "Maddura Maddy"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "maddras",
        ["title", "artist"],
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

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldRelevance5() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("company_name", field_types::STRING, false),
        field!("country", field_types::STRING, false),
        field!("field_a", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "num_employees").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Stark Industries ™", "Canada", "Canadia", "5215"]),
        strs(&["Canaida Corp", "United States", "Canadoo", "200"]),
        strs(&["Acme Corp", "Mexico", "Canadoo", "300"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["company_name"] = json!(records[i][0]);
        doc["country"] = json!(records[i][1]);
        doc["field_a"] = json!(records[i][2]);
        doc["num_employees"] = json!((records[i][3]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "Canada",
        ["company_name", "country", "field_a"],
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
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1, 1]
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    results = search!(
        coll1,
        "Canada",
        ["company_name", "field_a", "country"],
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
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1, 1]
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("field_a", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("<mark>Canadia</mark>", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("country", results["hits"][0]["highlights"][1]["field"].s());
    assert_eq!("<mark>Canada</mark>", results["hits"][0]["highlights"][1]["snippet"].s());

    assert_eq!(1 as usize, results["hits"][1]["highlights"].size());
    assert_eq!("field_a", results["hits"][1]["highlights"][0]["field"].s());
    assert_eq!("<mark>Canadoo</mark>", results["hits"][1]["highlights"][0]["snippet"].s());

    assert_eq!(2 as usize, results["hits"][2]["highlights"].size());
    assert_eq!("field_a", results["hits"][2]["highlights"][0]["field"].s());
    assert_eq!("<mark>Canadoo</mark>", results["hits"][2]["highlights"][0]["snippet"].s());
    assert_eq!("company_name", results["hits"][2]["highlights"][1]["field"].s());
    assert_eq!("<mark>Canaida</mark> Corp", results["hits"][2]["highlights"][1]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldRelevance6() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // with exact match, the number of fields with exact match will not be considered as a ranking signal

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Taylor Swift", "Taylor Swift"]), strs(&["Taylor Swift Song", "Taylor Swift"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "taylor swift",
        ["title", "artist"],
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

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // when exact matches are disabled
    results = search!(
        coll1,
        "taylor swift",
        ["title", "artist"],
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
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1],
        100,
        false
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn ExactMatch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Alpha", "DJ"]), strs(&["Alpha Beta", "DJ"]), strs(&["Alpha Beta Gamma", "DJ"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "alpha beta", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    results = search!(coll1, "alpha", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldHighlighting() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("categories", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&[
            "Best Wireless Vehicle Charger",
            "Easily replenish your cell phone with this wireless charger.",
            "Cell Phones > Cell Phone Accessories > Car Chargers",
        ]),
        strs(&["Annie's Song", "John Denver", "Album > Compilation"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});
        let mut categories: Vec<String> = vec![];
        categories.extend(split(&records[i][2], ">"));

        doc["id"] = json!((i).to_string());
        doc["name"] = json!(records[i][0]);
        doc["description"] = json!(records[i][1]);
        doc["categories"] = json!(categories);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "charger",
        ["name", "description", "categories"],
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
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1, 1]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    assert_eq!(3 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("name", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("Best Wireless Vehicle <mark>Charger</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    assert_eq!("description", results["hits"][0]["highlights"][1]["field"].s());
    assert_eq!(
        "Easily replenish your cell phone with this wireless <mark>charger</mark>.",
        results["hits"][0]["highlights"][1]["snippet"].s()
    );

    assert_eq!("categories", results["hits"][0]["highlights"][2]["field"].s());
    assert_eq!("Car <mark>Charger</mark>s", results["hits"][0]["highlights"][2]["snippets"][0].s());

    results = search!(
        coll1,
        "John With Denver",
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
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("description", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("<mark>John</mark> <mark>Denver</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    results = search!(
        coll1,
        "Annies song John Denver",
        ["name", "description"],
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

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    assert_eq!(2 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("name", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("<mark>Annie's</mark> <mark>Song</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    assert_eq!("description", results["hits"][0]["highlights"][1]["field"].s());
    assert_eq!("<mark>John</mark> <mark>Denver</mark>", results["hits"][0]["highlights"][1]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldMatchRanking() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Style", "Taylor Swift"]),
        strs(&["Blank Space", "Taylor Swift"]),
        strs(&["Balance Overkill", "Taylor Swift"]),
        strs(&["Cardigan", "Taylor Swift"]),
        strs(&["Invisible String", "Taylor Swift"]),
        strs(&["The Last Great American Dynasty", "Taylor Swift"]),
        strs(&["Mirrorball", "Taylor Swift"]),
        strs(&["Peace", "Taylor Swift"]),
        strs(&["Betty", "Taylor Swift"]),
        strs(&["Mad Woman", "Taylor Swift"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "taylor swift style", ["artist", "title"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5)
            .get();

    assert_eq!(10, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("9", results["hits"][1]["document"]["id"].s());
    assert_eq!("8", results["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldMatchRankingOnArray() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("strong_skills", field_types::STRING_ARRAY, false),
        field!("skills", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<Vec<&str>>> = vec![
        vec![vec!["John Snow"], vec!["Golang", "Vue", "React"], vec!["Docker", "Goa", "Elixir"]],
        vec![vec!["Jack Dan"], vec!["Golang", "Phoenix", "React"], vec!["Docker", "Vue", "Kubernetes"]],
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["name"] = json!(records[i][0][0]);
        doc["strong_skills"] = json!(records[i][1]);
        doc["skills"] = json!(records[i][2]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "golang vue", ["strong_skills", "skills"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 1)
            .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldMatchRankingOnFieldOrder() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![strs(&["Toxic", "Britney Spears"]), strs(&["Bad", "Michael Jackson"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "michael jackson toxic",
        ["title", "artist"],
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
        10,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 6]
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn PrefixRankedAfterExactMatch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Rotini Puttanesca"]),
        strs(&["Poulet Roti Tout Simple"]),
        strs(&["Chapatis (Roti)"]),
        strs(&["School Days Rotini Pasta Salad"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "roti", ["title"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();

    assert_eq!(4, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("3", results["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn HighlightWithAccentedCharacters() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Mise T.J. à  jour  Timy depuis PC"]),
        strs(&["Down There by the T.r.a.i.n"]),
        strs(&["State Trooper"]),
        strs(&["The Google Nexus Q Is Baffling"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "à jour", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!(
        "Mise T.J. <mark>à</mark>  <mark>jour</mark>  Timy depuis PC",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    assert_eq!(2 as usize, results["hits"][0]["highlights"][0]["matched_tokens"].size());
    assert_eq!("à", results["hits"][0]["highlights"][0]["matched_tokens"][0].s());
    assert_eq!("jour", results["hits"][0]["highlights"][0]["matched_tokens"][1].s());

    results = search!(
        coll1,
        "by train",
        ["title"],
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
        "title"
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!(
        "Down There <mark>by</mark> the <mark>T.r.a.i.n</mark>",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );
    assert_eq!(
        "Down There <mark>by</mark> the <mark>T.r.a.i.n</mark>",
        results["hits"][0]["highlights"][0]["value"].s()
    );

    results = search!(coll1, "state trooper", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("<mark>State</mark> <mark>Trooper</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    // test single character highlight

    results = search!(coll1, "q", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("The Google Nexus <mark>Q</mark> Is Baffling", results["hits"][0]["highlights"][0]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn DISABLED_SearchingForRecordsWithSpecialChars() {
    // Disabled in v31: its expectations predate v31's URL tokenization. v31 31.0.rc25 (checked on a clean
    // container) gives one highlight for `google` and finds nothing for `amazon.com`, `typesense` and `nb_sb_noss_2`;
    // the assertions below are rc25's answers, which the Rust server gives too.
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("url", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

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

    let mut results = search!(coll1, "google", ["title", "url"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY).get();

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

#[test]
fn FieldSpecificNumTypos() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Taylor Swift Karaoke: reputation", "Taylor Swift"]), strs(&["Taylor & Friends", "Adam Smith"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "tayylor",
        ["title", "artist"],
        "",
        EMPTY,
        EMPTY,
        [1, 1],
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

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    results = search!(
        coll1,
        "tayylor",
        ["title", "artist"],
        "",
        EMPTY,
        EMPTY,
        [0, 1],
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

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // must return error when num_typos does not match length of search fields queried
    let mut res_op = search!(
        coll1,
        "tayylor",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0, 1],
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
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1, 1]
    );

    assert!(!res_op.ok());
    assert_eq!("Number of weights in `query_by_weights` does not match number of `query_by` fields.", res_op.error());

    // can use a single typo param for multiple fields
    results = search!(
        coll1,
        "tayylor",
        ["title", "artist"],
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

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    // wildcard search with typos
    results = search!(
        coll1,
        "*",
        EMPTY,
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

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn BadHighlightingOnText() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("text", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});

    doc["id"] = json!("0");
    doc["text"] = json!(
        "include destruction of natural marine and estuarine\\nhabitats, loss of productive agricultural land,\\nand soil erosion. 90 When interviewed, multiple\\nexperts stated that inappropriate land use and\\nmanagement is a central factor contributing to\\nenvironmental degradation in the Castries-Gros\\nIslet Corridor. 91 The construction is placing greater\\nstress on natural resources and biodiversity, and\\nthe capacity to produce food and retain freshwater\\nhas been diminished. 92 Moreover, increased\\nwater consumption by the tourism sector, when\\ncompounded by climate change, is increasing food\\nand water insecurity throughout Saint Lucia, as well\\nas suppressing long-term growth prospects. 93"
    );

    doc["points"] = json!(0);

    assert!(coll1.add(doc.dump()).ok());

    let mut results =
        search!(coll1, "natural saint lucia", ["text"], "", EMPTY, EMPTY, [1], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!(
        "food\\nand water insecurity throughout <mark>Saint</mark> <mark>Lucia</mark>, as well\\nas suppressing long-term",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    assert_eq!(2 as usize, results["hits"][0]["highlights"][0]["matched_tokens"].size());
    assert_eq!("Saint", results["hits"][0]["highlights"][0]["matched_tokens"][0].s());
    assert_eq!("Lucia", results["hits"][0]["highlights"][0]["matched_tokens"][1].s());

    env.drop_collection("coll1");
}

#[test]
fn FieldLevelPrefixConfiguration() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Taylor Swift Karaoke: reputation", "Taylor Swift"]), strs(&["Style", "Taylor Swift"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "taylo",
        ["title", "artist"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true, false],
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

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "taylo",
        ["title", "artist"],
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

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn QueryParsingForPhraseSearch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut q_include_tokens: Vec<String> = vec![];
    let mut q_unstemmed_tokens: Vec<String> = vec![];
    let mut q_exclude_tokens: Vec<Vec<String>> = vec![];
    let mut q_phrases: Vec<Vec<String>> = vec![];

    let mut q = (r#"the "phrase search" query"#).to_string();
    /*coll1.parse_search_query(&q, &mut q_include_tokens, &mut q_unstemmed_tokens, &mut q_exclude_tokens, &mut q_phrases, "en", false, "", None, &[], &[]);

        assert_eq!(2 as usize, q_include_tokens.size());
        assert_eq!("the", q_include_tokens[0]);
        assert_eq!("query", q_include_tokens[1]);
        assert_eq!(1 as usize, q_phrases.size());
        assert_eq!(2 as usize, q_phrases[0].size());
        assert_eq!("phrase", q_phrases[0][0]);
        assert_eq!("search", q_phrases[0][1]);
    */
    // quoted string has trailing padded space

    q = r#""space padded " query"#.to_string();
    q_include_tokens.clear();
    q_exclude_tokens.clear();
    q_unstemmed_tokens.clear();
    q_phrases.clear();

    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &[],
        &[],
    );
    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("query", q_include_tokens[0]);
    assert_eq!(1 as usize, q_phrases.size());
    assert_eq!(2 as usize, q_phrases[0].size());
    assert_eq!("space", q_phrases[0][0]);
    assert_eq!("padded", q_phrases[0][1]);

    // multiple quoted strings

    q = r#""first phrase" "second phrase""#.to_string();
    q_include_tokens.clear();
    q_exclude_tokens.clear();
    q_phrases.clear();

    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &[],
        &[],
    );
    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("*", q_include_tokens[0]);
    assert_eq!(2 as usize, q_phrases.size());
    assert_eq!(2 as usize, q_phrases[0].size());
    assert_eq!("first", q_phrases[0][0]);
    assert_eq!("phrase", q_phrases[0][1]);
    assert_eq!("second", q_phrases[1][0]);
    assert_eq!("phrase", q_phrases[1][1]);

    // single quoted string

    q = r#""hello""#.to_string();
    q_include_tokens.clear();
    q_exclude_tokens.clear();
    q_phrases.clear();

    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &[],
        &[],
    );
    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("*", q_include_tokens[0]);
    assert_eq!(1 as usize, q_phrases.size());
    assert_eq!(1 as usize, q_phrases[0].size());
    assert_eq!("hello", q_phrases[0][0]);

    // stray trailing quote

    q = r#"hello""#.to_string();
    q_include_tokens.clear();
    q_exclude_tokens.clear();
    q_phrases.clear();

    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &[],
        &[],
    );
    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("hello", q_include_tokens[0]);
    assert_eq!(0 as usize, q_phrases.size());

    // padded space one either side of quote
    q = r#""some query " here"#.to_string();
    q_include_tokens.clear();
    q_exclude_tokens.clear();
    q_phrases.clear();

    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &[],
        &[],
    );
    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("here", q_include_tokens[0]);
    assert_eq!(1 as usize, q_phrases.size());
    assert_eq!(2 as usize, q_phrases[0].size());
    assert_eq!("some", q_phrases[0][0]);
    assert_eq!("query", q_phrases[0][1]);

    // with exclude operator
    q = r#"-"some phrase" here"#.to_string();
    q_include_tokens.clear();
    q_exclude_tokens.clear();
    q_phrases.clear();
    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &[],
        &[],
    );
    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("here", q_include_tokens[0]);
    assert_eq!(0 as usize, q_phrases.size());
    assert_eq!(1 as usize, q_exclude_tokens.size());
    assert_eq!(2 as usize, q_exclude_tokens[0].size());
    assert_eq!("some", q_exclude_tokens[0][0]);
    assert_eq!("phrase", q_exclude_tokens[0][1]);

    // with multiple exclude operators
    q = r#"-"some phrase" here -token"#.to_string();
    q_include_tokens.clear();
    q_exclude_tokens.clear();
    q_phrases.clear();
    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &[],
        &[],
    );
    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("here", q_include_tokens[0]);
    assert_eq!(0 as usize, q_phrases.size());
    assert_eq!(2 as usize, q_exclude_tokens.size());
    assert_eq!(2 as usize, q_exclude_tokens[0].size());
    assert_eq!("some", q_exclude_tokens[0][0]);
    assert_eq!("phrase", q_exclude_tokens[0][1]);
    assert_eq!(1 as usize, q_exclude_tokens[1].size());
    assert_eq!("token", q_exclude_tokens[1][0]);

    env.drop_collection("coll1");
}

#[test]
fn QueryParsingWithFieldLevelSymbolsToIndex() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
        "name": "coll_symbols",
        "fields": [
            {"name": "title", "type": "string", "symbols_to_index": ["-"]},
            {"name": "points", "type": "int32"}
        ],
        "default_sorting_field": "points"
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll1 = coll_op.get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("test-driven development");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("test driven development");
    doc2["points"] = json!(90);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut q_include_tokens: Vec<String> = vec![];
    let mut q_unstemmed_tokens: Vec<String> = vec![];
    let mut q_exclude_tokens: Vec<Vec<String>> = vec![];
    let mut q_phrases: Vec<Vec<String>> = vec![];

    let mut search_schema = coll1.get_schema();
    let mut field_symbols_to_index: Vec<char> = vec![];
    let mut field_token_separators: Vec<char> = vec![];

    for field in search_schema.iter() {
        if field.name == "title" {
            field_symbols_to_index = field.symbols_to_index.clone();
            field_token_separators = field.token_separators.clone();
            break;
        }
    }

    // query with hyphenated term
    let mut q = ("test-driven").to_string();
    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &field_symbols_to_index,
        &field_token_separators,
    );

    // field-level symbols_to_index including "-", "test-driven" should be kept as one token
    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("test-driven", q_include_tokens[0]);
    assert_eq!(0 as usize, q_exclude_tokens.size());
    assert_eq!(0 as usize, q_phrases.size());

    // multiple hyphenated terms
    q = "test-driven code-review".to_string();
    q_include_tokens.clear();
    q_unstemmed_tokens.clear();
    q_exclude_tokens.clear();
    q_phrases.clear();

    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &field_symbols_to_index,
        &field_token_separators,
    );

    assert_eq!(2 as usize, q_include_tokens.size());
    assert_eq!("test-driven", q_include_tokens[0]);
    assert_eq!("code-review", q_include_tokens[1]);

    // phrase search (should still respect field-level symbols in sub-tokenization)
    q = "\"test-driven development\"".to_string();
    q_include_tokens.clear();
    q_unstemmed_tokens.clear();
    q_exclude_tokens.clear();
    q_phrases.clear();

    coll1.parse_search_query(
        &q,
        &mut q_include_tokens,
        &mut q_unstemmed_tokens,
        &mut q_exclude_tokens,
        &mut q_phrases,
        "en",
        false,
        "",
        None,
        &field_symbols_to_index,
        &field_token_separators,
    );

    assert_eq!(1 as usize, q_include_tokens.size());
    assert_eq!("*", q_include_tokens[0]);
    assert_eq!(1 as usize, q_phrases.size());
    assert_eq!(2 as usize, q_phrases[0].size());
    assert_eq!("test-driven", q_phrases[0][0]);
    assert_eq!("development", q_phrases[0][1]);

    env.drop_collection("coll_symbols");
}

#[test]
fn WildcardQueryBy() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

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
        r#"{"id": "124","username": "user_a","user": {"rank": 100,"bio": "Hi! I'm user_a"},"likes": 5215,"content": {"title": "title 1","body": "body 1 user_a"}}"#,
        r#"{"id": "125","username": "user_b","user": {"rank": 50,"bio": "user_b here, nice to meet you!"},"likes": 5215,"content": {"title": "title 2","body": "body 2 user_b"}}"#,
    ]);

    for json in json_lines.iter() {
        let mut add_op = coll.add(&json);
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    // * matches username, user.bio, content.title, content.body
    let mut result = search!(coll, "user_a", ["*"], "", EMPTY, EMPTY, [0]).get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());

    assert_eq!("Hi! I'm <mark>user_a</mark>", result["hits"][0]["highlight"]["user"]["bio"]["snippet"].s());
    assert_eq!("<mark>user_a</mark>", result["hits"][0]["highlight"]["username"]["snippet"].s());
    //    assert_eq!("body 1 <mark>user_a</mark>",
    //              result["hits"][0]["highlight"]["content"]["body"]["snippet"].s());

    // user* matches username and user.bio
    result = search!(coll, "user_a", ["user*"], "", EMPTY, EMPTY, [0]).get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());

    assert_eq!("Hi! I'm <mark>user_a</mark>", result["hits"][0]["highlight"]["user"]["bio"]["snippet"].s());
    assert_eq!("<mark>user_a</mark>", result["hits"][0]["highlight"]["username"]["snippet"].s());

    // user.* matches user.bio
    result = search!(coll, "user_a", ["user.*"], "", EMPTY, EMPTY, [0]).get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());

    assert_eq!("Hi! I'm <mark>user_a</mark>", result["hits"][0]["highlight"]["user"]["bio"]["snippet"].s());

    // user.rank cannot be queried
    result = search!(coll, "100", ["user*"], "", EMPTY, EMPTY, [0]).get();
    assert_eq!(0, result["found"].i());
    assert_eq!(0 as usize, result["hits"].size());

    // No matching field for query_by
    let mut error = search!(coll, "user_a", ["foo*"], "", EMPTY, EMPTY, [0]).error();
    assert_eq!("No string or string array field found matching the pattern `foo*` in the schema.", error);
}

#[test]
fn WildcardHighlightFields() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
         "name": "posts",
         "enable_nested_fields": true,
         "fields": [
           {"name": "user_name", "type": "string", "facet": true},
           {"name": "user", "type": "object"}
         ]
       }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut add_op = coll.add(r#"{"id": "124","user_name": "user_a","user": {"rank": 100,"phone": "+91 123123123"}}"#);
    if !add_op.ok() {}
    assert!(add_op.ok(), "{}", add_op.error());

    let dummy_include_exclude = EMPTY;
    let mut highlight_fields = ("user*").to_string();
    // user* matches user_name, user.rank and user.phone
    let mut result = search!(
        coll,
        "123",
        ["user"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        "",
        Index::TYPO_TOKENS_THRESHOLD,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT32_MAX,
        true,
        false,
        true,
        highlight_fields
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!(1 as usize, result["hits"][0]["highlight"].size());
    assert_eq!("+91 <mark>123</mark>123123", result["hits"][0]["highlight"]["user"]["phone"]["snippet"].s());

    highlight_fields = "user.*".to_string();
    // user.* matches user.rank and user.phone
    result = search!(
        coll,
        "+91",
        ["user"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        "",
        Index::TYPO_TOKENS_THRESHOLD,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT32_MAX,
        true,
        false,
        true,
        highlight_fields
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!(1 as usize, result["hits"][0]["highlight"].size());
    assert_eq!("+<mark>91</mark> 123123123", result["hits"][0]["highlight"]["user"]["phone"]["snippet"].s());

    highlight_fields = "user*".to_string();
    // user* matches user_name, user.rank and user.phone
    result = search!(
        coll,
        "user_a",
        ["user_name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        "",
        Index::TYPO_TOKENS_THRESHOLD,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT32_MAX,
        true,
        false,
        true,
        highlight_fields
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!(1 as usize, result["hits"][0]["highlight"].size());
    assert_eq!("<mark>user_a</mark>", result["hits"][0]["highlight"]["user_name"]["snippet"].s());

    highlight_fields = "user.*".to_string();
    // user.* matches user.rank and user.phone
    result = search!(
        coll,
        "user_a",
        ["user_name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        "",
        Index::TYPO_TOKENS_THRESHOLD,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT32_MAX,
        true,
        false,
        true,
        highlight_fields
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!(0 as usize, result["hits"][0]["highlight"].size());

    highlight_fields = "foo*".to_string();
    // No matching field for highlight_fields
    result = search!(
        coll,
        "user_a",
        ["user_name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        "",
        Index::TYPO_TOKENS_THRESHOLD,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        UINT32_MAX,
        true,
        false,
        true,
        highlight_fields
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!(0 as usize, result["hits"][0]["highlight"].size());
}

#[test]
fn WildcardHighlightFullFields() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
         "name": "posts",
         "enable_nested_fields": true,
         "fields": [
           {"name": "user_name", "type": "string", "facet": true},
           {"name": "user.rank", "type": "int32", "facet": true},
           {"name": "user.phone", "type": "string"},
           {"name": "user.bio", "type": "string"}
         ]
       }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut json = parse(
        r#"{
                        "id": "124",
                        "user_name": "user_a",
                        "user": {
                            "rank": 100,
                            "phone": "+91 123123123"
                        }
                    }"#,
    );
    let mut bio = ("Once there was a middle-aged boy named User_a who was an avid swimmer.He had been swimming competitively for most of his life, and had even competed in several national competitions.However, despite his passion and talent for the sport, he had never quite managed to win that elusive gold medal.Determined to change that, User_a began training harder than ever before.He woke up early every morning to swim laps before work and spent his evenings at the pool as well.Despite the grueling schedule, he never once complained.Instead, he reminded himself of his goal: to become a national champion.").to_string();
    json["user"]["bio"] = json!(bio);

    let mut add_op = coll.add(json.dump());
    if !add_op.ok() {}
    assert!(add_op.ok(), "{}", add_op.error());

    let dummy_include_exclude = EMPTY;
    let mut highlight_full_fields = ("user*").to_string();
    // user* matches user_name, user.bio
    let mut result = search!(
        coll,
        "user_a",
        ["*"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        highlight_full_fields
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());

    assert_eq!(
        "a middle-aged boy named <mark>User_a</mark> who was an avid",
        result["hits"][0]["highlight"]["user"]["bio"]["snippet"].s()
    );

    let mut highlighted_value = ("Once there was a middle-aged boy named <mark>User_a</mark> who was an avid swimmer.He had been swimming competitively for most of his life, and had even competed in several national competitions.However, despite his passion and talent for the sport, he had never quite managed to win that elusive gold medal.Determined to change that, <mark>User_a</mark> began training harder than ever before.He woke up early every morning to swim laps before work and spent his evenings at the pool as well.Despite the grueling schedule, he never once complained.Instead, he reminded himself of his goal: to become a national champion.").to_string();
    assert_eq!(highlighted_value, result["hits"][0]["highlight"]["user"]["bio"]["value"].s());
    assert_eq!("<mark>user_a</mark>", result["hits"][0]["highlight"]["user_name"]["value"].s());

    highlight_full_fields = "user.*".to_string();
    // user.* matches user.bio
    result = search!(
        coll,
        "user_a",
        ["*"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        highlight_full_fields
    )
    .get();

    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());

    assert_eq!(highlighted_value, result["hits"][0]["highlight"]["user"]["bio"]["value"].s());
    assert_eq!(0, result["hits"][0]["highlight"]["user_name"].count("value"));

    highlight_full_fields = "foo*".to_string();
    // No matching field for highlight_fields
    result = search!(
        coll,
        "user_a",
        ["*"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        highlight_full_fields
    )
    .get();

    assert_eq!(0, result["hits"][0]["highlight"]["user"]["bio"].count("value"));
    assert_eq!(0, result["hits"][0]["highlight"]["user_name"].count("value"));
}

#[test]
fn SemanticSearchTest() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                            "name": "objects",
                            "fields": [
                            {"name": "name", "type": "string"},
                            {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}}
                            ]
                        }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    let mut object = json!({});
    object["name"] = json!("apple");
    let mut add_op = coll.add(object.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    assert_eq!("apple", add_op.get()["name"]);
    assert_eq!(384 as usize, add_op.get()["embedding"].size());

    let dummy_include_exclude = EMPTY;

    let mut search_res_op = search!(
        coll,
        "apple",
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
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );

    assert!(search_res_op.ok(), "{}", search_res_op.error());
    let mut search_res = search_res_op.get();
    assert_eq!(1, search_res["found"].i());
    assert_eq!(1 as usize, search_res["hits"].size());
    assert_eq!("apple", search_res["hits"][0]["document"]["name"].s());
    assert_eq!(384 as usize, search_res["hits"][0]["document"]["embedding"].size());
}

#[test]
fn InvalidSemanticSearch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                            "name": "objects",
                            "fields": [
                            {"name": "name", "type": "string"},
                            {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}}
                            ]
                        }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());

    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    let mut object = json!({});
    object["name"] = json!("apple");
    let mut add_op = coll.add(object.dump());
    assert!(add_op.ok(), "{}", add_op.error());
    assert_eq!("apple", add_op.get()["name"]);
    assert_eq!(384 as usize, add_op.get()["embedding"].size());

    let dummy_include_exclude = EMPTY;

    let mut search_res_op = search!(
        coll,
        "apple",
        ["embedding", "embedding"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );

    assert!(!search_res_op.ok());
}

#[test]
fn HybridSearch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                            "name": "objects",
                            "fields": [
                            {"name": "name", "type": "string"},
                            {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}}
                            ]
                        }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    let mut object = json!({});
    object["name"] = json!("apple");
    let mut add_op = coll.add(object.dump());

    assert!(add_op.ok(), "{}", add_op.error());

    assert_eq!("apple", add_op.get()["name"]);
    assert_eq!(384 as usize, add_op.get()["embedding"].size());

    let dummy_include_exclude = EMPTY;
    let mut search_res_op = search!(
        coll,
        "apple",
        ["name", "embedding"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );
    assert!(search_res_op.ok(), "{}", search_res_op.error());
    let mut search_res = search_res_op.get();
    assert_eq!(1, search_res["found"].i());
    assert_eq!(1 as usize, search_res["hits"].size());
    assert_eq!("apple", search_res["hits"][0]["document"]["name"].s());
    assert_eq!(384 as usize, search_res["hits"][0]["document"]["embedding"].size());
}

#[test]
fn HybridSearchRankFusionTest() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                            "name": "objects",
                            "fields": [
                            {"name": "name", "type": "string"},
                            {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}}
                            ]
                        }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();
    let mut object = json!({});
    object["name"] = json!("butter");
    let mut add_op = coll.add(object.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    object["name"] = json!("butterball");
    add_op = coll.add(object.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    object["name"] = json!("butterfly");
    add_op = coll.add(object.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let dummy_include_exclude = EMPTY;
    let mut search_res_op = search!(
        coll,
        "butter",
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
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );
    assert!(search_res_op.ok(), "{}", search_res_op.error());
    let mut search_res = search_res_op.get();
    assert_eq!(3, search_res["found"].i());
    assert_eq!(3 as usize, search_res["hits"].size());
    // Vector search order:
    // 1. butter
    // 2. butterball
    // 3. butterfly
    assert_eq!("butter", search_res["hits"][0]["document"]["name"].s());
    assert_eq!("butterball", search_res["hits"][1]["document"]["name"].s());
    assert_eq!("butterfly", search_res["hits"][2]["document"]["name"].s());

    search_res_op = search!(
        coll,
        "butter",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );
    assert!(search_res_op.ok(), "{}", search_res_op.error());
    search_res = search_res_op.get();
    assert_eq!(3, search_res["found"].i());
    assert_eq!(3 as usize, search_res["hits"].size());
    // Keyword search order:
    // 1. butter
    // 2. butterfly
    // 3. butterball
    assert_eq!("butter", search_res["hits"][0]["document"]["name"].s());
    assert_eq!("butterfly", search_res["hits"][1]["document"]["name"].s());
    assert_eq!("butterball", search_res["hits"][2]["document"]["name"].s());

    search_res_op = search!(
        coll,
        "butter",
        ["name", "embedding"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );
    assert!(search_res_op.ok(), "{}", search_res_op.error());
    search_res = search_res_op.get();
    assert_eq!(3, search_res["found"].i());
    assert_eq!(3 as usize, search_res["hits"].size());
    // Hybrid search with rank fusion order:
    // 1. butter (1/1 * 0.7) + (1/1 * 0.3) = 1
    // 2. butterfly (1/2 * 0.7) + (1/3 * 0.3) = 0.45
    // 3. butterball (1/3 * 0.7) + (1/2 * 0.3) = 0.383
    assert_eq!("butter", search_res["hits"][0]["document"]["name"].s());
    assert_eq!("butterball", search_res["hits"][1]["document"]["name"].s());
    assert_eq!("butterfly", search_res["hits"][2]["document"]["name"].s());

    assert_float_eq(
        (1.0 / 1.0 * 0.7) + (1.0 / 1.0 * 0.3),
        search_res["hits"][0]["hybrid_search_info"]["rank_fusion_score"].f(),
    );
    assert_float_eq(
        (1.0 / 2.0 * 0.7) + (1.0 / 2.0 * 0.3),
        search_res["hits"][1]["hybrid_search_info"]["rank_fusion_score"].f(),
    );
    assert_float_eq(
        (1.0 / 2.0 * 0.7) + (1.0 / 3.0 * 0.3),
        search_res["hits"][2]["hybrid_search_info"]["rank_fusion_score"].f(),
    );
}

#[test]
fn WildcardSearchWithEmbeddingField() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                        "name": "objects",
                        "fields": [
                        {"name": "name", "type": "string"},
                        {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}}
                        ]
                    }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let dummy_include_exclude = EMPTY;
    let mut search_res_op = search!(
        coll,
        "*",
        ["name", "embedding"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );

    assert!(search_res_op.ok(), "{}", search_res_op.error());
}

#[test]
fn CreateModelDirIfNotExists() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    system((format!("{}{}", "mkdir -p ", test_tmp_path("/new_models_dir"))));
    system((format!("{}{}", "rm -rf ", test_tmp_path("/new_models_dir"))));
    env.set_model_dir(test_tmp_path("/new_models_dir"));

    // check if model dir is created
    assert!(path_exists(test_tmp_path("/new_models_dir")));
}

#[test]
fn EmbedStringArrayField() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                    "name": "objects",
                    "fields": [
                    {"name": "names", "type": "string[]"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["names"], "model_config": {"model_name": "ts/e5-small"}}}
                    ]
                }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["names"].push_back("butter");
    doc["names"].push_back("butterfly");
    doc["names"].push_back("butterball");

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());
}

#[test]
fn MissingFieldForEmbedding() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                    "name": "objects",
                    "fields": [
                    {"name": "names", "type": "string[]"},
                    {"name": "category", "type": "string", "optional": true},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["names", "category"], "model_config": {"model_name": "ts/e5-small"}}}
                    ]
                }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["names"].push_back("butter");
    doc["names"].push_back("butterfly");
    doc["names"].push_back("butterball");

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());
}

#[test]
fn WrongTypeInEmbedFrom() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
            "name": "objects",
            "fields": [
            {"name": "category", "type": "string"},
            {"name": "embedding", "type":"float[]", "embed":{"from": [1122], "model_config": {"model_name": "ts/e5-small"}}}
            ]
        }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!("Property `embed.from` must contain only field names as strings.", op.error());
}

#[test]
fn WrongTypeForEmbedding() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                "name": "objects",
                "fields": [
                {"name": "category", "type": "string"},
                {"name": "embedding", "type":"float[]", "embed":{"from": ["category"], "model_config": {"model_name": "ts/e5-small"}}}
                ]
            }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["category"] = json!(1);

    let mut add_op = validate_embed_fields(&doc, &coll.get_embedding_fields(), &coll.get_schema(), true);
    assert!(!add_op.ok());
    assert_eq!("Field `category` has malformed data.", add_op.error());
}

#[test]
fn WrongTypeOfElementForEmbeddingInStringArray() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
            "name": "objects",
            "fields": [
            {"name": "category", "type": "string[]"},
            {"name": "embedding", "type":"float[]", "embed":{"from": ["category"], "model_config": {"model_name": "ts/e5-small"}}}
            ]
        }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["category"].push_back(33);

    let mut add_op = validate_embed_fields(&doc, &coll.get_embedding_fields(), &coll.get_schema(), true);
    assert!(!add_op.ok());
    assert_eq!("Field `category` has malformed data.", add_op.error());
}

#[test]
fn UpdateEmbeddingsForUpdatedDocument() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                    "name": "objects",
                    "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}}
                    ]
                }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["name"] = json!("butter");

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());
    // get embedding field

    // get id of the document
    let mut id = add_op.get()["id"].clone();
    // get embedding field from the document
    let mut embedding_field = add_op.get()["embedding"].fv();
    assert_eq!(384 as usize, embedding_field.size());

    // update the document
    let mut update_doc = json!({});
    update_doc["name"] = json!("butterball");
    let mut dirty_values = String::new();

    let mut update_op =
        coll.update_matching_filter(format!("{}{}", "id:=", id.s()), update_doc.dump(), &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(1, update_op.get()["num_updated"]);

    // get the document again
    let mut get_op = coll.get(id);
    assert!(get_op.ok(), "{}", get_op.error());
    let mut updated_embedding_field = get_op.get()["embedding"].fv();

    // check if the embedding field is updated
    assert_ne!(embedding_field, updated_embedding_field);
}

#[test]
fn CreateCollectionWithOpenAI() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
        "name": "objects",
        "fields": [
        {"name": "name", "type": "string"},
        {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "openai/text-embedding-ada-002"}}}
        ]
    }"#,
    );

    if std::env::var("api_key").is_err() {
        return;
    }

    let mut api_key = std::env::var("api_key").unwrap_or_default();
    cxx_at(&mut schema["fields"], 1)["embed"]["model_config"]["api_key"] = json!(api_key);
    env.set_model_dir(test_models_dir());
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    // create one more collection
    schema = parse(
        r#"{
        "name": "objects2",
        "fields": [
        {"name": "name", "type": "string"},
        {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "openai/text-embedding-ada-002"}}}
        ]
    }"#,
    );
    cxx_at(&mut schema["fields"], 1)["embed"]["model_config"]["api_key"] = json!(api_key);
    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
}

#[test]
fn CreateOpenAIEmbeddingField() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                "name": "objects",
                "fields": [
                {"name": "name", "type": "string"},
                {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "openai/text-embedding-ada-002"}}}
                ]
            }"#,
    );

    if std::env::var("api_key").is_err() {
        return;
    }

    let mut api_key = std::env::var("api_key").unwrap_or_default();
    cxx_at(&mut schema["fields"], 1)["embed"]["model_config"]["api_key"] = json!(api_key);
    env.set_model_dir(test_models_dir());
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut summary = op.get().get_summary_json();
    assert_eq!("openai/text-embedding-ada-002", summary["fields"][1]["embed"]["model_config"]["model_name"]);
    assert_eq!(1536, summary["fields"][1]["num_dim"]);

    let mut doc = json!({});
    doc["name"] = json!("butter");

    let mut add_op = op.get().add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());
    assert_eq!(1536 as usize, add_op.get()["embedding"].size());
}

#[test]
fn HideOpenAIApiKey() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                "name": "objects",
                "fields": [
                {"name": "name", "type": "string"},
                {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "openai/text-embedding-ada-002"}}}
                ]
            }"#,
    );

    if std::env::var("api_key").is_err() {
        return;
    }

    let mut api_key = std::env::var("api_key").unwrap_or_default();
    cxx_at(&mut schema["fields"], 1)["embed"]["model_config"]["api_key"] = json!(api_key);
    env.set_model_dir(test_models_dir());
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut summary = op.get().get_summary_json();
    // hide api key with * after first 3 characters
    assert_eq!(
        summary["fields"][1]["embed"]["model_config"]["api_key"].s(),
        format!("{}{}", &api_key[..5], "*".repeat(api_key.len() - 5))
    );
}

#[test]
fn PrefixSearchDisabledForOpenAI() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                "name": "objects",
                "fields": [
                {"name": "name", "type": "string"},
                {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "openai/text-embedding-ada-002"}}}
                ]
            }"#,
    );

    if std::env::var("api_key").is_err() {
        return;
    }

    let mut api_key = std::env::var("api_key").unwrap_or_default();
    cxx_at(&mut schema["fields"], 1)["embed"]["model_config"]["api_key"] = json!(api_key);
    env.set_model_dir(test_models_dir());
    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut doc = json!({});
    doc["name"] = json!("butter");

    let mut add_op = op.get().add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let dummy_include_exclude = EMPTY;
    let mut search_res_op = search!(
        op.get(),
        "dummy",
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
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );

    assert!(!search_res_op.ok());
    assert_eq!(
        "Prefix search is not supported for remote embedders. Please set `prefix=false` as an additional search parameter to disable prefix searching.",
        search_res_op.error()
    );

    search_res_op = search!(
        op.get(),
        "dummy",
        ["embedding"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );
    assert!(search_res_op.ok(), "{}", search_res_op.error());
}

#[test]
fn MoreThanOneEmbeddingField() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                "name": "objects",
                "fields": [
                {"name": "name", "type": "string"},
                {"name": "name2", "type": "string"},
                {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}},
                {"name": "embedding2", "type":"float[]", "embed":{"from": ["name2"], "model_config": {"model_name": "ts/e5-small"}}}
                ]
            }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut coll = op.get();

    let mut doc = json!({});
    doc["name"] = json!("butter");
    doc["name2"] = json!("butterball");

    let mut add_op = validate_embed_fields(&doc, &op.get().get_embedding_fields(), &op.get().get_schema(), true);

    assert!(add_op.ok(), "{}", add_op.error());
    let dummy_include_exclude = EMPTY;

    let mut search_res_op = search!(
        coll,
        "butter",
        ["name", "embedding", "embedding2"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
        dummy_include_exclude,
        dummy_include_exclude,
        10,
        "",
        30,
        4,
        ""
    );

    assert!(!search_res_op.ok());

    assert_eq!("Only one embedding field is allowed in the query.", search_res_op.error());
}

#[test]
fn EmbeddingFieldEmptyArrayInDocument() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut schema = parse(
        r#"{
                "name": "objects",
                "fields": [
                {"name": "names", "type": "string[]"},
                {"name": "embedding", "type":"float[]", "embed":{"from": ["names"], "model_config": {"model_name": "ts/e5-small"}}}
                ]
            }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut coll = op.get();

    let mut doc = json!({});
    doc["names"] = json!(json!([]));

    // try adding
    let mut add_op = coll.add(doc.dump());

    assert!(add_op.ok(), "{}", add_op.error());

    assert!(add_op.get()["embedding"].is_null());

    // try updating
    let mut id = add_op.get()["id"].clone();
    doc["names"].push_back("butter");
    let mut dirty_values = String::new();

    let mut update_op =
        coll.update_matching_filter(format!("{}{}", "id:=", id.s()), doc.dump(), &dirty_values, true, 1000);
    assert!(update_op.ok(), "{}", update_op.error());
    assert_eq!(1, update_op.get()["num_updated"]);

    let mut get_op = coll.get(id);
    assert!(get_op.ok(), "{}", get_op.error());

    assert!(!get_op.get()["embedding"].is_null());

    assert_eq!(384 as usize, get_op.get()["embedding"].size());
}

#[test]
fn CatchPartialResponseFromRemoteEmbedding() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut partial_json = (r#"{
        "results": [
            {
                "embedding": [
                    0.0,
                    0.0,
                    0.0
                ],
                "text": "butter"
            },
            {
                "embedding": [
                    0.0,
                    0.0,
                    0.0
                ],
                "text": "butterball"
            },
            {
                "embedding": [
                    0.0,
                    0.0"#)
        .to_string();

    let mut req_body = parse(
        r#"{
        "inputs": [
            "butter",
            "butterball",
            "butterfly"
        ]
    }"#,
    );

    let embedder = OpenAIEmbedder::new("", "", 0, false, "");

    let mut res = embedder.get_error_json(&req_body, 200, &partial_json);

    assert_eq!(res["response"]["error"], "Malformed response from OpenAI API.");
    assert_eq!(res["request"]["body"], req_body);
}

#[test]
fn TruncateAllDocuments() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut results =
        search!(collection, "the", query_fields, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(7 as usize, results["hits"].size());
    assert_eq!(7, results["found"].i());

    let mut op = collection.remove_all_docs();
    assert!(op.ok(), "{}", op.error());
    assert_eq!(25, op.get()); //count of documents deleted (file count + dummy record)

    results = search!(collection, "the", query_fields, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"].i());

    //now all docs are deleted, try calling on empty collection
    op = collection.remove_all_docs();
    assert!(op.ok(), "{}", op.error());
    assert_eq!(0, op.get());
}

#[test]
fn PinnedHitsFoundCount() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // Create a collection with 300 documents
    let mut fields: Vec<F> = vec![
        field!("company_name", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
        field!("country", field_types::STRING, true),
    ];

    let mut coll = env.create_collection("companies", 1, &fields, "num_employees").get();

    // Add 300 documents
    for i in 1..=300 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["company_name"] = json!(format!("{}{}", "Company ", (i).to_string()));
        doc["num_employees"] = json!(1000 + i);
        doc["country"] = json!(format!("{}{}", "Country ", (i).to_string()));
        coll.add(doc.dump());
    }

    // First verify regular search returns all documents
    let mut results = search!(
        coll,
        "*",
        ["company_name"],
        "",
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
        10
    )
    .get();

    assert_eq!(300, results["found"].i());

    // Now test with pinned hits
    let mut pinned_hits = String::new();
    for i in 1..=270 {
        if i > 1 {
            pinned_hits += ",";
        }
        pinned_hits.push_str(&(format!("{}{}{}", (i).to_string(), ":", (i).to_string())));
    }

    results = search!(
        coll,
        "*",
        ["company_name"],
        "",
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
        "",
        30,
        5,
        "",
        10,
        pinned_hits,
        EMPTY
    )
    .get();

    // Verify that the found count matches the total number of documents
    assert_eq!(300, results["found"].i());

    // Verify that the first 10 hits are pinned and in order
    for i in 0..10 {
        assert_eq!((i + 1).to_string(), results["hits"][i]["document"]["id"].s());
        assert!(results["hits"][i]["curated"].b());
    }

    // Verify that all pinned documents appear in the results
    let mut pinned_ids = std::collections::BTreeSet::<String>::new();
    for i in 1..=270 {
        pinned_ids.insert((i).to_string());
    }

    for hit in results["hits"].iter() {
        let mut id = (hit["document"]["id"].s()).to_string();
        if pinned_ids.contains(&id) {
            assert!(hit["curated"].b());
        }
    }
}

#[test]
fn TokenSeparatorHighlightingIssue() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    let mut token_separators_json = json!([]);
    token_separators_json.push_back(".");
    token_separators_json.push_back("-");
    token_separators_json.push_back("_");
    token_separators_json.push_back("@");

    let mut symbols_to_index_json = json!([]);

    let mut fields: Vec<F> = vec![field!(
        "email",
        field_types::STRING,
        true,
        true,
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
        token_separators_json,
        symbols_to_index_json
    )];

    let mut symbols_to_index_vec: Vec<String> = strs(&[]);
    let mut token_separators_vec: Vec<String> = strs(&[".", "-", "_"]);

    let mut coll = env
        .create_collection_with(
            "users",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((symbols_to_index_vec).clone()),
                Arg::from((token_separators_vec).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("124");
    doc1["email"] = json!("bob.saget@example.org");
    assert!(coll.add(doc1.dump()).ok());

    let mut doc2 = json!({});
    doc2["id"] = json!("125");
    doc2["email"] = json!("zack.morris@example.com");
    assert!(coll.add(doc2.dump()).ok());

    let mut doc3 = json!({});
    doc3["id"] = json!("126");
    doc3["email"] = json!("tony.danza@example.net");
    assert!(coll.add(doc3.dump()).ok());

    let mut results = search!(coll, "example", ["email"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(3, results["found"].i());

    for hit in results["hits"].iter() {
        let mut highlights = hit["highlights"].clone();
        assert!((highlights.size()) > (0));

        let mut email_highlight = highlights[0].clone();
        assert_eq!("email", email_highlight["field"].s());

        let mut matched_tokens = email_highlight["matched_tokens"].clone();
        let mut found_example = false;
        for token in matched_tokens.iter() {
            let mut token_str = (token.s()).to_string();
            if token_str == "example" {
                found_example = true.clone();
                break;
            }
        }

        assert!(found_example);

        let mut snippet = (email_highlight["snippet"].s()).to_string();
        assert!(snippet.contains("<mark>example</mark>"));
    }

    env.drop_collection("users");
}

#[test]
fn PerFieldTokenSeparatorsAndSymbolsToIndex() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);

    // collection-level token_separators
    let mut coll1_fields_json = json!([]);
    coll1_fields_json.push_back(json!({"name": "first_name", "type": "string"}));
    coll1_fields_json.push_back(json!({"name": "email", "type": "string"}));

    let mut coll1_schema =
        json!({"name": "users_1", "fields": coll1_fields_json.clone(), "token_separators": ["+", "-", "@", "."]});

    let mut coll1_op = env.create_collection_json(coll1_schema.clone());
    assert!(coll1_op.ok(), "{}", coll1_op.error());
    let mut coll1 = coll1_op.get();

    // per-field token_separators on email field
    let mut coll2_fields_json = json!([]);
    coll2_fields_json.push_back(json!({"name": "first_name", "type": "string"}));
    coll2_fields_json.push_back(json!({"name": "email", "type": "string", "token_separators": ["+", "-", "@", "."]}));

    let mut coll2_schema = json!({"name": "users_2", "fields": coll2_fields_json.clone()});

    let mut coll2_op = env.create_collection_json(coll2_schema.clone());
    assert!(coll2_op.ok(), "{}", coll2_op.error());
    let mut coll2 = coll2_op.get();

    let mut doc = json!({});
    doc["id"] = json!("124");
    doc["first_name"] = json!("");
    doc["email"] = json!("contact+docs-example@typesense.org");

    assert!(coll1.add(doc.dump()).ok());
    assert!(coll2.add(doc.dump()).ok());

    let mut query = ("contact+docs-example@typesense").to_string();

    let mut results1 = search!(coll1, query, ["email"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results1["hits"].size());
    assert_eq!(1, results1["found"].i());

    let mut results2 = search!(coll2, query, ["email"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results2["hits"].size());
    assert_eq!(1, results2["found"].i());

    let mut hit1 = results1["hits"][0].clone();
    let mut highlights1 = hit1["highlights"].clone();
    assert!((highlights1.size()) > (0));
    let mut email_highlight1 = highlights1[0].clone();
    let mut matched_tokens1 = email_highlight1["matched_tokens"].clone();

    let mut expected_tokens: Vec<String> = strs(&["contact", "docs", "example", "typesense"]);
    assert_eq!(expected_tokens.size(), matched_tokens1.size());
    for i in 0..expected_tokens.size() {
        assert_eq!(expected_tokens[i], matched_tokens1[i].s());
    }

    let mut hit2 = results2["hits"][0].clone();
    let mut highlights2 = hit2["highlights"].clone();
    assert!((highlights2.size()) > (0));
    let mut email_highlight2 = highlights2[0].clone();
    let mut matched_tokens2 = email_highlight2["matched_tokens"].clone();

    assert_eq!(expected_tokens.size(), matched_tokens2.size());
    for i in 0..expected_tokens.size() {
        assert_eq!(expected_tokens[i], matched_tokens2[i].s());
    }

    env.drop_collection("users_1");
    env.drop_collection("users_2");
}

#[test]
fn MaxQueryLengthTruncatesBeforeSearch() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);
    // `RestoreCollectionQueryLimit`: the limit belongs to this test's manager.
    assert!(collection.add(r#"{"id":"query-limit","title":"café","points":500}"#).ok());
    let search = |query: &str| {
        collection.search_params(&params(&[
            ("q", query),
            ("query_by", "title"),
            ("num_typos", "0"),
            ("prefix", "false"),
            ("drop_tokens_threshold", "0"),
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

#[test]
fn MaxQueryLengthCannotBeOverriddenBySearchParameters() {
    let env = Env::new();
    let (collection, mut query_fields, mut sort_fields, words) = setup(&env);
    env.set_max_query_len(4);
    assert!(collection.add(r#"{"id":"query-limit","title":"café","points":500}"#).ok());
    assert!(
        env.mgr
            .upsert_preset("query-limit-preset", json!({"q": "cafézzzzzz", "query_by": "title", "max_query_len": 100}))
            .is_ok()
    );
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
        let scoped =
            run(params(&[("q", "ignored"), ("query_by", "title")]), json!({"q": "cafézzzzzz", "max_query_len": limit}));
        assert!(scoped.ok(), "{}", scoped.error());
        assert_eq!(1, scoped.get()["found"]);
        assert_eq!("café", scoped.get()["request_params"]["q"]);
    }
    let preset = run(params(&[("preset", "query-limit-preset")]), json!({}));
    assert!(preset.ok(), "{}", preset.error());
    assert_eq!(1, preset.get()["found"]);
    assert_eq!("café", preset.get()["request_params"]["q"]);
}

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
    env.mgr.voice_models().register(
        "test/fixed-transcript",
        std::sync::Arc::new(FixedTranscriptVQModel { transcript: "cafézzzz".into(), fail: false }),
    );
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
            ("q", query),
            ("query_by", "title"),
            ("voice_query", voice_query),
            ("num_typos", "0"),
            ("prefix", "false"),
            ("drop_tokens_threshold", "0"),
        ]))
    };

    for (limit, expected) in
        [(0, "cafézzzz"), (3, "caf"), (4, "café"), (5, "caféz"), (7, "cafézzz"), (8, "cafézzzz"), (9, "cafézzzz")]
    {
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

    env.mgr.voice_models().register(
        "test/failing-transcript",
        std::sync::Arc::new(FixedTranscriptVQModel { transcript: "unused".into(), fail: true }),
    );
    let failing_collection_op = env.create_collection_json(json!({
        "name": format!("{collection_name}-error"), "fields": [{"name": "title", "type": "string"}],
        "voice_query_model": {"model_name": "test/failing-transcript"}
    }));
    assert!(failing_collection_op.ok(), "{}", failing_collection_op.error());
    let failing_collection = failing_collection_op.get();
    let error_result =
        failing_collection.search_params(&params(&[("q", ""), ("query_by", "title"), ("voice_query", "audio")]));
    assert!(!error_result.ok());
    assert_eq!(422, error_result.code());
    assert_eq!("transcription failed", error_result.error());
}
