//! v31 `test/collection_filtering_test.cpp`, ported (see `src/lib.rs`).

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
#[test]
fn FilterOnTextFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("age", field_types::INT32, false),
        field!("years", field_types::INT32_ARRAY, false),
        field!("tags", field_types::STRING_ARRAY, true),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC")];

    let coll_array_fields = env.create_collection("coll_array_fields", 4, &fields, "age").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_array_fields.add(&json_line);
    }

    query_fields = strs(&["name"]);
    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags: gold",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["4", "0", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags : fine PLATINUM",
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

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags : foobarbaz",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // using just ":", filtering should return documents that contain ALL tokens in the filter expression
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags : PLATINUM",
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

    // no documents contain "white"
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags : WHITE",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // no documents contain both "white" and "platinum", so
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags : WHITE PLATINUM",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // with exact match operator (:=) partial matches are not allowed
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= PLATINUM",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags : bronze",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    ids = strs(&["4", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // search with a list of tags, also testing extra padding of space
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags: [bronze,   silver]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["3", "4", "0", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // need to be exact matches
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags: bronze",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    // when comparators are used, they should be ignored
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:<bronze",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:<=BRONZE",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:>BRONZE",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    // bad filter value (empty)
    let mut res_op = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:=",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `tags`: Filter value cannot be empty.", res_op.error());

    env.drop_collection("coll_array_fields");

    let mut schema_json = parse(
        r#"{
                "name": "title",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "titles", "type": "string[]"}
                ]
            }"#,
    );

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "title": "foo bar baz",
                "titles": []
            }"#,
        ),
        parse(
            r#"{
                "title": "foo bar baz",
                "titles": ["foo bar baz"]
            }"#,
        ),
        parse(
            r#"{
                "title": "foo bar baz",
                "titles": ["bar foo baz", "foo bar baz"]
            }"#,
        ),
        parse(
            r#"{
                "title": "bar foo baz",
                "titles": ["bar foo baz"]
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("title")),
        (&*("q"), &*("foo")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*("title:= foo bar baz")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
    assert_eq!("0", res_obj["hits"][2]["document"]["id"]);

    req_params = params(&[
        (&*("collection"), &*("title")),
        (&*("q"), &*("foo")),
        (&*("query_by"), &*("titles")),
        (&*("filter_by"), &*("titles:= foo bar baz")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"]);
    assert_eq!("1", res_obj["hits"][1]["document"]["id"]);
}

#[test]
fn FilterByExactPhraseMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("text", field_types::STRING, false)];
    let mut coll = env.create_collection("coll_phrase", 1, &fields, "").get();

    coll.add(r#"{"id": "1", "text": "Lewis Hamilton has won multiple Formula One World Championships."}"#);
    coll.add(r#"{"id": "2", "text": "The scientist created a new formula, and this was just one of many groundbreaking discoveries in the lab."}"#);
    coll.add(r#"{"id": "3", "text": "Formula One is a popular sport."}"#);

    let mut results =
        search!(coll, "*", ["text"], "text:\"Formula One\"", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(2, results["found"].i());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
}

#[test]
fn FilterByNegatedExactPhraseMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("text", field_types::STRING, false)];
    let mut coll = env.create_collection("coll_negated_phrase", 1, &fields, "").get();

    coll.add(r#"{"id": "1", "text": "this is a test"}"#);
    coll.add(r#"{"id": "2", "text": "this is not a test"}"#);
    coll.add(r#"{"id": "3", "text": "another test case"}"#);

    let mut results =
        search!(coll, "*", ["text"], "text:!=\"this is a test\"", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(2, results["found"].i());

    let mut expected_ids = set(&["2", "3"]);
    let mut actual_ids = std::collections::BTreeSet::<String>::new();
    for hit in results["hits"].iter() {
        actual_ids.insert(hit["document"]["id"].s());
    }
    assert_eq!(expected_ids, actual_ids);
}

#[test]
fn FilterByExactPhraseMatchInArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("tags", field_types::STRING_ARRAY, true)];
    let mut coll = env.create_collection("coll_phrase_array", 1, &fields, "").get();

    coll.add(r#"{"id": "1", "tags": ["new york", "travel"]}"#);
    coll.add(r#"{"id": "2", "tags": ["new", "york", "travel"]}"#);
    coll.add(r#"{"id": "3", "tags": ["paris", "travel"]}"#);
    coll.add(r#"{"id": "4", "tags": ["new york", "paris"]}"#);

    let mut results =
        search!(coll, "*", ["tags"], "tags:[\"new york\", paris]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(3, results["found"].i());

    let mut expected_ids = set(&["1", "3", "4"]);
    let mut actual_ids = std::collections::BTreeSet::<String>::new();
    for hit in results["hits"].iter() {
        actual_ids.insert(hit["document"]["id"].s());
    }
    assert_eq!(expected_ids, actual_ids);
}

#[test]
fn FilterByNegatedExactPhraseMatchInArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("tags", field_types::STRING_ARRAY, true)];
    let mut coll = env.create_collection("coll_phrase_array_negated", 1, &fields, "").get();

    coll.add(r#"{"id": "1", "tags": ["new york", "travel"]}"#);
    coll.add(r#"{"id": "2", "tags": ["new", "york", "travel"]}"#);
    coll.add(r#"{"id": "3", "tags": ["paris", "travel"]}"#);
    coll.add(r#"{"id": "4", "tags": ["new york", "paris"]}"#);

    let mut results =
        search!(coll, "*", ["tags"], "tags:!=[\"new york\", paris]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(1, results["found"].i());

    let mut expected_ids = set(&["2"]);
    let mut actual_ids = std::collections::BTreeSet::<String>::new();
    for hit in results["hits"].iter() {
        actual_ids.insert(hit["document"]["id"].s());
    }
    assert_eq!(expected_ids, actual_ids);
}

#[test]
fn LazyEvaluationOfFilterBy() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("field", field_types::STRING, false)];
    let mut coll = env.create_collection("coll_lazy", 1, &fields, "").get();

    coll.add(r#"{"id": "1", "field": "foo"}"#);
    coll.add(r#"{"id": "2", "field": "foo bar baz"}"#);
    coll.add(r#"{"id": "3", "field": "foo bar"}"#);
    coll.add(r#"{"id": "4", "field": "bar"}"#);
    coll.add(r#"{"id": "5", "field": "foo bar baz"}"#);
    coll.add(r#"{"id": "6", "field": "baz"}"#);
    coll.add(r#"{"id": "7", "field": "foo baz bar"}"#);
    coll.add(r#"{"id": "8", "field": "foo bar baz"}"#);

    let mut req_params = params(&[
        (&*("collection"), &*("coll_lazy")),
        (&*("q"), &*("foo")),
        (&*("query_by"), &*("field")),
        (&*("filter_by"), &*("field:\"foo bar baz\"")),
        (&*("enable_lazy_filter"), &*("true")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());

    let mut expected_ids = set(&["2", "5", "8"]);
    let mut actual_ids = std::collections::BTreeSet::<String>::new();
    for hit in res_obj["hits"].iter() {
        actual_ids.insert(hit["document"]["id"].s());
    }
    assert_eq!(expected_ids, actual_ids);
}

#[test]
fn LazyEvaluationOfFilterByNegated() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("field", field_types::STRING, false)];
    let mut coll = env.create_collection("coll_lazy_negated", 1, &fields, "").get();

    coll.add(r#"{"id": "1", "field": "foo"}"#);
    coll.add(r#"{"id": "2", "field": "foo bar baz"}"#);
    coll.add(r#"{"id": "3", "field": "foo bar"}"#);
    coll.add(r#"{"id": "4", "field": "bar"}"#);
    coll.add(r#"{"id": "5", "field": "foo bar baz"}"#);
    coll.add(r#"{"id": "6", "field": "baz"}"#);
    coll.add(r#"{"id": "7", "field": "foo baz bar"}"#);
    coll.add(r#"{"id": "8", "field": "foo bar baz"}"#);

    let mut req_params = params(&[
        (&*("collection"), &*("coll_lazy_negated")),
        (&*("q"), &*("foo")),
        (&*("query_by"), &*("field")),
        (&*("filter_by"), &*("field:!=\"foo bar baz\"")),
        (&*("enable_lazy_filter"), &*("true")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());

    let mut expected_ids = set(&["1", "3", "7"]);
    let mut actual_ids = std::collections::BTreeSet::<String>::new();
    for hit in res_obj["hits"].iter() {
        actual_ids.insert(hit["document"]["id"].s());
    }
    assert_eq!(expected_ids, actual_ids);
}

#[test]
fn LazyEvaluationOfFilterByInArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("field", field_types::STRING, false)];
    let mut coll = env.create_collection("coll_lazy", 1, &fields, "").get();

    coll.add(r#"{"id": "1", "field": "foo"}"#);
    coll.add(r#"{"id": "2", "field": "foo bar baz"}"#);
    coll.add(r#"{"id": "3", "field": "foo bar"}"#);
    coll.add(r#"{"id": "4", "field": "bar"}"#);
    coll.add(r#"{"id": "5", "field": "foo bar baz"}"#);
    coll.add(r#"{"id": "6", "field": "baz"}"#);
    coll.add(r#"{"id": "7", "field": "foo baz bar"}"#);
    coll.add(r#"{"id": "8", "field": "foo bar baz"}"#);

    let mut req_params = params(&[
        (&*("collection"), &*("coll_lazy")),
        (&*("q"), &*("foo")),
        (&*("query_by"), &*("field")),
        (&*("filter_by"), &*("field:[foo, bar, baz, \"foo bar baz\"]")),
        (&*("enable_lazy_filter"), &*("true")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());

    let mut expected_ids = set(&["1", "2", "5", "8"]);
    let mut actual_ids = std::collections::BTreeSet::<String>::new();
    for hit in res_obj["hits"].iter() {
        actual_ids.insert(hit["document"]["id"].s());
    }
    assert_eq!(expected_ids, actual_ids);
}

#[test]
fn LazyEvaluationOfFilterByInArrayNegated() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("field", field_types::STRING, false)];
    let mut coll = env.create_collection("coll_lazy_array_negated", 1, &fields, "").get();

    coll.add(r#"{"id": "1", "field": "foo"}"#);
    coll.add(r#"{"id": "2", "field": "foo bar baz"}"#);
    coll.add(r#"{"id": "3", "field": "foo bar"}"#);
    coll.add(r#"{"id": "4", "field": "bar"}"#);
    coll.add(r#"{"id": "5", "field": "foo bar baz"}"#);
    coll.add(r#"{"id": "6", "field": "baz"}"#);
    coll.add(r#"{"id": "7", "field": "foo baz bar"}"#);
    coll.add(r#"{"id": "8", "field": "foo bar baz"}"#);

    let mut req_params = params(&[
        (&*("collection"), &*("coll_lazy_array_negated")),
        (&*("q"), &*("foo")),
        (&*("query_by"), &*("field")),
        (&*("filter_by"), &*("field:!=[foo, bar, baz, \"foo bar baz\"]")),
        (&*("enable_lazy_filter"), &*("true")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());

    let mut expected_ids = set(&["3", "7"]);
    let mut actual_ids = std::collections::BTreeSet::<String>::new();
    for hit in res_obj["hits"].iter() {
        actual_ids.insert(hit["document"]["id"].s());
    }
    assert_eq!(expected_ids, actual_ids);
}

#[test]
fn FacetFieldStringFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, true),
        field!("cast", field_types::STRING_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll_str = env.create_collection("coll_str", 1, &fields, "points").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut document = parse(&json_line);
        coll_str.add(document.dump());
    }

    query_fields = strs(&["title"]);
    let mut facets: Vec<String> = vec![];

    // exact filter on string field must fail when single token is used
    facets.clear();
    facets.emplace_back("starring");
    let mut results =
        search!(coll_str, "*", query_fields, "starring:= samuel", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"].i());

    // multiple tokens but with a typo on one of them
    results = search!(
        coll_str,
        "*",
        query_fields,
        "starring:= ssamuel l. Jackson",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"].i());

    // same should succeed when verbatim filter is made
    results = search!(
        coll_str,
        "*",
        query_fields,
        "starring:= samuel l. Jackson",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());

    // with backticks
    results = search!(
        coll_str,
        "*",
        query_fields,
        "starring:= `samuel l. Jackson`",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());

    // contains filter with a single token should work as well
    results =
        search!(coll_str, "*", query_fields, "starring: jackson", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());

    results =
        search!(coll_str, "*", query_fields, "starring: samuel", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());

    // contains when only 1 token so should not match
    results = search!(
        coll_str,
        "*",
        query_fields,
        "starring: samuel johnson",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll_str");
}

#[test]
fn FacetFieldStringArrayFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("name_facet", field_types::STRING, true),
        field!("age", field_types::INT32, true),
        field!("years", field_types::INT32_ARRAY, true),
        field!("rating", field_types::FLOAT, true),
        field!("timestamps", field_types::INT64_ARRAY, true),
        field!("tags", field_types::STRING_ARRAY, true),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC")];

    let coll_array_fields = env.create_collection("coll_array_fields", 1, &fields, "age").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut document = parse(&json_line);
        document["name_facet"] = json!(document["name"]);
        let mut patched_json_line = (document.dump()).to_string();
        coll_array_fields.add(&patched_json_line);
    }

    query_fields = strs(&["name"]);
    let mut facets: Vec<String> = strs(&["tags"]);

    // facet with filter on string array field must fail when exact token is used
    facets.clear();
    facets.push_back("tags");
    let mut results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= PLATINUM",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(0, results["found"].i());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= FINE",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= FFINE PLATINUM",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // partial token filter should be made without "=" operator
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags: PLATINUM",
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
    assert_eq!(1, results["found"].i());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags: FINE",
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
    assert_eq!(1, results["found"].i());

    // to make tokens match facet value exactly, use "=" operator
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= FINE PLATINUM",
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
    assert_eq!(1, results["found"].i());

    // allow exact filter on non-faceted field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "name:= Jeremy Howard",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(5, results["found"].i());

    // multi match exact query (OR condition)
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= [Gold, bronze]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(3, results["found"].i());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= [Gold, bronze, fine PLATINUM]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!(4, results["found"].i());

    // single array multi match
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= [fine PLATINUM]",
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
    assert_eq!(1, results["found"].i());

    env.drop_collection("coll_array_fields");
}

#[test]
fn FilterOnTextFieldWithColon() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("url", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["url"] = json!("https://example.com/1");
    doc1["points"] = json!(1);

    coll1.add(doc1.dump());

    query_fields = strs(&["url"]);
    let mut facets: Vec<String> = vec![];

    let mut res = search!(
        coll1,
        "*",
        query_fields,
        "url:= https://example.com/1",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());

    res = search!(
        coll1,
        "*",
        query_fields,
        "url: https://example.com/1",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn HandleBadlyFormedFilterQuery() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // should not crash when filter query is malformed!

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

    query_fields = strs(&["name"]);
    let mut facets: Vec<String> = vec![];

    // when filter field does not exist in the schema
    let mut results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tagzz: gold",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // compound filter expression containing an unknown field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "(age:>0 ||  timestamps:> 0) || tagzz: gold",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // unbalanced paranthesis
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "(age:>0 ||  timestamps:> 0) || ",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // searching using a string for a numeric field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: abcdef",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // searching using a string for a numeric array field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "timestamps: abcdef",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // malformed k:v syntax
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "timestamps abcdef",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // just spaces - must be treated as empty filter
    results =
        search!(coll_array_fields, "Jeremy", query_fields, "  ", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(5 as usize, results["hits"].size());

    // wrapping number with quotes
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: '21'",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    // empty value for a numerical filter field
    let mut res_op =
        search!(coll_array_fields, "Jeremy", query_fields, "age:", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `age`: Numerical field has an invalid comparator.", res_op.error());

    // empty value for string filter field
    res_op = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `tags`: Filter value cannot be empty.", res_op.error());

    res_op = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "tags:= ",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `tags`: Filter value cannot be empty.", res_op.error());

    env.drop_collection("coll_array_fields");
}

#[test]
fn FilterAndQueryFieldRestrictions() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, false),
        field!("cast", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_mul_fields.add(&json_line);
    }

    let mut facets: Vec<String> = vec![];

    // query shall be allowed on faceted text fields as well
    query_fields = strs(&["cast"]);
    let mut result_op =
        search!(coll_mul_fields, "anton", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(result_op.ok(), "{}", result_op.error());

    let mut results = result_op.get();
    assert_eq!(1 as usize, results["hits"].size());
    let mut solo_id = (results["hits"][0]["document"]["id"]).s();
    assert_eq!("14", solo_id);

    // filtering on string field should be possible
    query_fields = strs(&["title"]);
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "starring: Samuel L. Jackson",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(true, result_op.ok());
    results = result_op.get();
    assert_eq!(1 as usize, results["hits"].size());
    solo_id = results["hits"][0]["document"]["id"].s();
    assert_eq!("6", solo_id);

    // filtering on facet field should be possible (supports partial word search but without typo tolerance)
    query_fields = strs(&["title"]);
    result_op =
        search!(coll_mul_fields, "*", query_fields, "cast: chris", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert_eq!(true, result_op.ok());
    results = result_op.get();
    assert_eq!(4 as usize, results["hits"].size());

    // bad query string
    result_op =
        search!(coll_mul_fields, "captain", query_fields, "BLAH", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert_eq!(false, result_op.ok());
    assert_eq!("Could not parse the filter query.", result_op.error());

    // missing field
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "age: 100",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(false, result_op.ok());
    assert_eq!("Could not find a filter field named `age` in the schema.", result_op.error());

    // bad filter value type
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points: \"100\"",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(false, result_op.ok());
    assert_eq!("Error with filter field `points`: Numerical field has an invalid comparator.", result_op.error());

    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points:<= foo",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(!result_op.ok());
    assert_eq!("Error with filter field `points`: Not an int32.", result_op.error());

    // bad filter value type - equaling float on an integer field
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points: 100.34",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(false, result_op.ok());
    assert_eq!("Error with filter field `points`: Not an int32.", result_op.error());

    // bad filter value type - less than float on an integer field
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points: <100.0",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(false, result_op.ok());
    assert_eq!("Error with filter field `points`: Not an int32.", result_op.error());

    // when an int32 field is queried with a 64-bit number
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points: <2230070399",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(false, result_op.ok());
    assert_eq!("Error with filter field `points`: `2230070399` exceeds the range of an int32.", result_op.error());

    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points:<= 9223372036854775808",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(!result_op.ok());
    assert_eq!(
        "Error with filter field `points`: `9223372036854775808` exceeds the range of an int32.",
        result_op.error()
    );

    // using a string filter value against an integer field
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points: <sdsdfsdf",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(false, result_op.ok());

    // large negative number
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points: >-3230070399",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(false, result_op.ok());

    // but should allow small negative number
    result_op = search!(
        coll_mul_fields,
        "captain",
        query_fields,
        "points: >-3230",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert_eq!(true, result_op.ok());

    env.drop_collection("coll_mul_fields");
}

#[test]
fn FilterOnNumericFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("rating", field_types::FLOAT, false),
        field!("age", field_types::INT32, false),
        field!("years", field_types::INT32_ARRAY, false),
        field!("timestamps", field_types::INT64_ARRAY, false),
        field!("tags", field_types::STRING_ARRAY, true),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC")];

    // ensure that default_sorting_field is a non-array numerical field
    let mut coll_op = env.create_collection("coll_array_fields", 4, &fields, "years");
    assert_eq!(false, coll_op.ok());
    assert_eq!("Default sorting field `years` is not a sortable type.", coll_op.error());

    // let's try again properly
    coll_op = env.create_collection("coll_array_fields", 4, &fields, "age");
    let coll_array_fields = coll_op.get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_array_fields.add(&json_line);
    }

    // Plain search with no filters - results should be sorted by rank fields
    query_fields = strs(&["name"]);
    let mut facets: Vec<String> = vec![];
    let mut results =
        search!(coll_array_fields, "Jeremy", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(5 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["3", "1", "4", "0", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // Searching on an int32 field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:>24",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["3", "1", "4"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:>=24",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:24",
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

    // alternative `:=` syntax
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:=24",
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

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:= 24",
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

    // Searching a number against an int32 array field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "years:>2002",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["1", "0", "2"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "years:<1989",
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

    ids = strs(&["3"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // not equals
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:!= 24",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["3", "1", "4", "2"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:!= 0",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(5 as usize, results["hits"].size());

    ids = strs(&["3", "1", "4", "0", "2"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // multiple filters
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "years:<2005 && years:>1987",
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

    ids = strs(&["4"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // multiple search values (works like SQL's IN operator) against a single int field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:[21, 24, 63]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["3", "0", "2"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // alternative `:=` syntax
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:= [21, 24, 63]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    // individual comparators can still be applied.
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: [!=21, >30]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["3", "1", "4", "0"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // negate multiple search values (works like SQL's NOT IN) against a single int field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:!= [21, 24, 63]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    ids = strs(&["1", "4"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // individual comparators can still be applied.
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: != [<30, >60]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    ids = strs(&["1", "4"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // multiple search values against an int32 array field - also use extra padding between symbols
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "years : [ 2015, 1985 , 1999]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["3", "1", "4", "0"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // searching on an int64 array field - also ensure that padded space causes no issues
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "timestamps : > 475205222",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["1", "4", "0", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // range based filter
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: 21..32",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["4", "0", "2"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: 0 .. 100",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(5 as usize, results["hits"].size());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: [21..24, 40..65]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["3", "1", "0", "2"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating: 7.812 .. 9.999",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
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

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating: [7.812 .. 9.999, 1.05 .. 1.09]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    // when filters don't match any record, no results should be returned
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "timestamps:>1591091288061",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:!= [21, 24, 63, 44, 32]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll_array_fields");

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "quantity", "type": "int32", "range_index": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "quantity": 20
            }"#,
        ),
        parse(
            r#"{
                "quantity": 45
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("quantity: !=[20, 45]")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"]);
}

#[test]
fn FilterOnFloatFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("age", field_types::INT32, false),
        field!("top_3", field_types::FLOAT_ARRAY, false),
        field!("rating", field_types::FLOAT, false),
    ];
    let mut sort_fields_desc: Vec<SortBy> = vec![sort_by("rating", "DESC")];
    let mut sort_fields_asc: Vec<SortBy> = vec![sort_by("rating", "ASC")];

    let coll_array_fields = env.create_collection("coll_array_fields", 4, &fields, "age").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut add_op = coll_array_fields.add(&json_line);
        assert!(add_op.ok(), "{}", add_op.error());
    }

    // Plain search with no filters - results should be sorted by rating field DESC
    query_fields = strs(&["name"]);
    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(5 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["1", "2", "4", "0", "3"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // Plain search with no filters - results should be sorted by rating field ASC
    results =
        search!(coll_array_fields, "Jeremy", query_fields, "", facets, sort_fields_asc, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(5 as usize, results["hits"].size());

    ids = strs(&["3", "0", "4", "2", "1"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id); //?
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating:!=0",
        facets,
        sort_fields_asc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["0", "4", "2", "1"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id); //?
    }

    // Searching on a float field, sorted desc by rating
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating:>0.0",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["1", "2", "4", "0"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // Searching a float against an float array field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "top_3:>7.8",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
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

    // multiple filters
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "top_3:>7.8 && rating:>7.9",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());

    ids = strs(&["1"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // multiple search values (works like SQL's IN operator) against a single float field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating:[1.09, 7.812]",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    ids = strs(&["2", "0"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // negate multiple search values (works like SQL's NOT IN operator) against a single float field
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating:!= [1.09, 7.812]",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["1", "4", "3"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // individual comparators can still be applied.
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating: != [<5.4, >9]",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    ids = strs(&["2", "4"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating: [!= 1]",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(5 as usize, results["hits"].size());

    ids = strs(&["1", "2", "4", "0", "3"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // multiple search values against a float array field - also use extra padding between symbols
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "top_3 : [ 5.431, 0.001 , 7.812, 11.992]",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["2", "4", "0"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // when filters don't match any record, no results should be returned
    let mut results_op = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating:<-2.78",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(results_op.ok(), "{}", results_op.error());
    results = results_op.get();
    assert_eq!(0 as usize, results["hits"].size());

    // rank tokens by default sorting field
    results_op =
        search!(coll_array_fields, "j", query_fields, "", facets, sort_fields_desc, [0], 10, 1, MAX_SCORE, [true]);
    assert!(results_op.ok(), "{}", results_op.error());
    results = results_op.get();
    assert_eq!(5 as usize, results["hits"].size());

    ids = strs(&["1", "2", "4", "0", "3"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating:!= [1.09, 7.812, 9.999, 0.0, 5.5]",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll_array_fields");

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "price", "type": "float", "range_index": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "price": 9.99
            }"#,
        ),
        parse(
            r#"{
                "price": 15.80
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("price: !=[15.8, 9.99]")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"]);
}

#[test]
fn FilterOnNegativeNumericalFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("int32_field", field_types::INT32, false),
        field!("int64_field", field_types::INT64, false),
        field!("float_field", field_types::FLOAT, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "int32_field").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Title 1", "-100", "5000000", "-10.45124"]),
        strs(&["Title 2", "100", "-1000000", "0.45124"]),
        strs(&["Title 3", "-200", "3000000", "-0.45124"]),
        strs(&["Title 4", "150", "10000000", "1.45124"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["int32_field"] = json!((records[i][1]).parse::<i64>().unwrap());
        doc["int64_field"] = json!((records[i][2]).parse::<i64>().unwrap());
        doc["float_field"] = json!((records[i][3]).parse::<f32>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results =
        search!(coll1, "*", EMPTY, "int32_field:<0", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    results = search!(coll1, "*", EMPTY, "int64_field:<0", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "float_field:<0",
        EMPTY,
        [sort_by("float_field", "desc")],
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
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn ComparatorsOnMultiValuedNumericalField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("age", field_types::INT32, false),
        field!("top_3", field_types::FLOAT_ARRAY, false),
        field!("rating", field_types::FLOAT, false),
    ];

    let mut sort_fields_desc: Vec<SortBy> = vec![sort_by("rating", "DESC")];

    let coll_array_fields = env.create_collection("coll_array_fields", 4, &fields, "age").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut add_op = coll_array_fields.add(&json_line);
        assert!(add_op.ok(), "{}", add_op.error());
    }

    query_fields = strs(&["name"]);
    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: [24, >32]",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["1", "0", "3"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // with <= and >=

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: [<=24, >=44]",
        facets,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["1", "2", "0", "3"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    env.drop_collection("coll_array_fields");
}

#[test]
fn FilteringWithPrefixSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["elephant"]),
        strs(&["emerald"]),
        strs(&["effective"]),
        strs(&["esther"]),
        strs(&["eagle"]),
        strs(&["empty"]),
        strs(&["elite"]),
        strs(&["example"]),
        strs(&["elated"]),
        strs(&["end"]),
        strs(&["ear"]),
        strs(&["eager"]),
        strs(&["earmark"]),
        strs(&["envelop"]),
        strs(&["excess"]),
        strs(&["ember"]),
        strs(&["earth"]),
        strs(&["envoy"]),
        strs(&["emerge"]),
        strs(&["emigrant"]),
        strs(&["envision"]),
        strs(&["envy"]),
        strs(&["envisage"]),
        strs(&["executive"]),
        strs(&["end"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    // pick a location close to only the Sacre Coeur
    let mut res_op = search!(coll1, "e", ["title"], "points: 23", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]);

    let mut results = res_op.get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("23", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn NumericalFilteringWithAnd() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("company_name", field_types::STRING, false), field!("num_employees", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "num_employees").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["123", "Company 1", "50"]),
        strs(&["125", "Company 2", "150"]),
        strs(&["127", "Company 3", "250"]),
        strs(&["129", "Stark Industries 4", "500"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!(records[i][0]);
        doc["company_name"] = json!(records[i][1]);
        doc["num_employees"] = json!((records[i][2]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("num_employees", "ASC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>=100 && num_employees:<=300",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("125", results["hits"][0]["document"]["id"].s());
    assert_eq!("127", results["hits"][1]["document"]["id"].s());

    // when filter number is well below all values
    results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>=100 && num_employees:<=10",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(0, results["found"].i());

    // check boundaries
    results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>=150 && num_employees:<=250",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!("125", results["hits"][0]["document"]["id"].s());
    assert_eq!("127", results["hits"][1]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>150 && num_employees:<250",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(0, results["found"].i());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>50 && num_employees:<250",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!("125", results["hits"][0]["document"]["id"].s());

    // extreme boundaries

    results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>50 && num_employees:<=500",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!("125", results["hits"][0]["document"]["id"].s());
    assert_eq!("127", results["hits"][1]["document"]["id"].s());
    assert_eq!("129", results["hits"][2]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>=50 && num_employees:<500",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!("123", results["hits"][0]["document"]["id"].s());
    assert_eq!("125", results["hits"][1]["document"]["id"].s());
    assert_eq!("127", results["hits"][2]["document"]["id"].s());

    // no match
    results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>3000 && num_employees:<10",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(0, results["found"].i());

    env.drop_collection("coll1");
}

#[test]
fn FilteringViaDocumentIds() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("company_name", field_types::STRING, false), field!("num_employees", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "num_employees").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["123", "Company 1", "50"]),
        strs(&["125", "Company 2", "150"]),
        strs(&["127", "Company 3", "250"]),
        strs(&["129", "Stark Industries 4", "500"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!(records[i][0]);
        doc["company_name"] = json!(records[i][1]);
        doc["num_employees"] = json!((records[i][2]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("num_employees", "ASC")];

    let mut results = search!(coll1, "*", EMPTY, "id: 123", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("123", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "*", EMPTY, "id: != 123", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("125", results["hits"][0]["document"]["id"].s());
    assert_eq!("127", results["hits"][1]["document"]["id"].s());
    assert_eq!("129", results["hits"][2]["document"]["id"].s());

    // single ID with backtick

    results = search!(coll1, "*", EMPTY, "id: `123`", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("123", results["hits"][0]["document"]["id"].s());

    // single ID with condition
    results =
        search!(coll1, "*", EMPTY, "id: 125 && num_employees: 150", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true])
            .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("125", results["hits"][0]["document"]["id"].s());

    // multiple IDs
    results = search!(
        coll1,
        "*",
        EMPTY,
        "id: [123, 125, 127, 129] && num_employees: <300",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("123", results["hits"][0]["document"]["id"].s());
    assert_eq!("125", results["hits"][1]["document"]["id"].s());
    assert_eq!("127", results["hits"][2]["document"]["id"].s());

    // multiple IDs with exact equals operator with IDs not being ordered
    results = search!(
        coll1,
        "*",
        EMPTY,
        "id:= [129, 123, 127, 125] && num_employees: <300",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("123", results["hits"][0]["document"]["id"].s());
    assert_eq!("125", results["hits"][1]["document"]["id"].s());
    assert_eq!("127", results["hits"][2]["document"]["id"].s());

    // multiple IDs with exact equals operator and backticks
    results = search!(
        coll1,
        "*",
        EMPTY,
        "id:= [`123`, `125`, `127`, `129`] && num_employees: <300",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("123", results["hits"][0]["document"]["id"].s());
    assert_eq!("125", results["hits"][1]["document"]["id"].s());
    assert_eq!("127", results["hits"][2]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "id:!= [123,125] && num_employees: <300",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("127", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "id:![123,125] && num_employees: <300",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("127", results["hits"][0]["document"]["id"].s());

    // empty id list not allowed
    let mut res_op = search!(coll1, "*", EMPTY, "id:=", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `id`: Filter value cannot be empty.", res_op.error());

    res_op = search!(coll1, "*", EMPTY, "id:= ", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `id`: Filter value cannot be empty.", res_op.error());

    res_op = search!(coll1, "*", EMPTY, "id: ", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `id`: Filter value cannot be empty.", res_op.error());

    res_op = search!(coll1, "*", EMPTY, "id: ``", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `id`: Filter value cannot be empty.", res_op.error());

    // when no IDs exist
    results = search!(
        coll1,
        "*",
        EMPTY,
        "id: [1000] && num_employees: <300",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true]
    )
    .get();

    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "id: 1000", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(0, results["found"].i());

    // match all IDs
    results = search!(coll1, "*", EMPTY, "id: *", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(4, results["found"].i());

    results = search!(coll1, "*", EMPTY, "id:= [*]", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(4, results["found"].i());

    // match no IDs
    results = search!(coll1, "*", EMPTY, "id: != *", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(0, results["found"].i());

    results = search!(coll1, "*", EMPTY, "id: != [*]", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(0, results["found"].i());

    env.drop_collection("coll1");
}

#[test]
fn NumericalFilteringWithArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("prices", field_types::INT32_ARRAY, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["1", "T Shirt 1", "1", "2", "3"]),
        strs(&["2", "T Shirt 2", "1", "2", "3"]),
        strs(&["3", "T Shirt 3", "1", "2", "3"]),
        strs(&["4", "T Shirt 4", "1", "1", "1"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!(records[i][0]);
        doc["title"] = json!(records[i][1]);

        let mut prices: Vec<i64> = vec![];
        for j in 2..=4 {
            prices.push_back((records[i][j]).parse::<i64>().unwrap());
        }

        doc["prices"] = json!(prices);

        assert!(coll1.add(doc.dump()).ok());
    }

    // check equals on a repeating price
    let mut results = search!(coll1, "*", EMPTY, "prices:1", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());

    // check ranges

    results = search!(coll1, "*", EMPTY, "prices:>=1", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());

    results = search!(coll1, "*", EMPTY, "prices:>=2", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    results = search!(coll1, "*", EMPTY, "prices:<4", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());

    results = search!(coll1, "*", EMPTY, "prices:<=2", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn NegationOperatorBasics() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 2, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Taylor Swift Karaoke: reputation", "Taylor Swift"]),
        strs(&["Beat it", "Michael Jackson"]),
        strs(&["Style", "Taylor Swift"]),
        strs(&["Thriller", "Michael Joseph Jackson"]),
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
        search!(coll1, "*", ["artist"], "artist:!=Michael Jackson", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10)
            .get();

    assert_eq!(3, results["found"].i());

    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        ["artist"],
        "artist:!= Michael Jackson && points: >0",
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
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    // negation operation on multiple values

    results = search!(
        coll1,
        "*",
        ["artist"],
        "artist:!= [Michael Jackson, Taylor Swift]",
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
    assert_eq!(1, results["found"].i());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    // when no such value exists: should return all results
    results = search!(coll1, "*", ["artist"], "artist:!=Foobar", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(4, results["found"].i());

    results =
        search!(coll1, "*", ["artist"], "artist:! Jackson", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(2, results["found"]);
    assert_eq!("2", results["hits"][0]["document"]["id"]);
    assert_eq!("0", results["hits"][1]["document"]["id"]);

    results =
        search!(coll1, "*", ["artist"], "artist:![Swift, Jack]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(2, results["found"]);
    assert_eq!("3", results["hits"][0]["document"]["id"]);
    assert_eq!("1", results["hits"][1]["document"]["id"]);

    results =
        search!(coll1, "*", ["artist"], "artist:![Swift, Jackson]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10)
            .get();
    assert_eq!(0, results["found"]);

    results = search!(coll1, "*", ["artist"], "artist:!=[]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(4, results["found"]);

    // empty value (bad filtering)
    let mut res_op = search!(coll1, "*", ["artist"], "artist:!=", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `artist`: Filter value cannot be empty.", res_op.error());

    res_op = search!(coll1, "*", ["artist"], "artist:!= ", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `artist`: Filter value cannot be empty.", res_op.error());

    res_op = search!(coll1, "*", ["artist"], "artist:!=``", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `artist`: Filter value cannot be empty.", res_op.error());

    res_op = search!(coll1, "*", ["artist"], "artist:!=[`foo`, ``]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Error with filter field `artist`: Filter value cannot be empty.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn FilterStringsWithComma() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("place", field_types::STRING, true),
        field!("state", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["St. John's Cathedral, Denver, Colorado", "Colorado"]),
        strs(&["Crater Lake National Park, Oregon", "Oregon"]),
        strs(&["St. Patrick's Cathedral, Manhattan", "New York"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["place"] = json!(records[i][0]);
        doc["state"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "*",
        ["place"],
        "place:= St. John's Cathedral, Denver, Colorado",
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

    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        ["place"],
        "place:= `St. John's Cathedral, Denver, Colorado`",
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

    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        ["place"],
        "place:= [`St. John's Cathedral, Denver, Colorado`]",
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

    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        ["place"],
        "place:= [`St. John's Cathedral, Denver, Colorado`, `St. Patrick's Cathedral, Manhattan`]",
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
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        ["place"],
        "place: [`Cathedral, Denver, Colorado`]",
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

    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "*", ["place"], "place: []", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(0, results["found"].i());

    env.drop_collection("coll1");
}

#[test]
fn NumericalRangeFilter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("company", field_types::STRING, true), field!("num_employees", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "num_employees").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["123", "Company 1", "50"]),
        strs(&["125", "Company 2", "150"]),
        strs(&["127", "Company 3", "250"]),
        strs(&["129", "Stark Industries 4", "500"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!(records[i][0]);
        doc["company"] = json!(records[i][1]);
        doc["num_employees"] = json!((records[i][2]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("num_employees", "ASC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "num_employees:>=100 && num_employees:<=300",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!("125", results["hits"][0]["document"]["id"].s());
    assert_eq!("127", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn RangeFilterOnTimestamp() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("ts", field_types::INT64, false)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((["."]).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["ts"] = json!(1646092800000i64);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["ts"] = json!(1648771199000i64);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["ts"] = json!(1647111199000i64);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut results =
        search!(coll1, "*", EMPTY, "ts:[1646092800000..1648771199000]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false])
            .get();

    assert_eq!(3 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn QueryBoolFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/bool_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("popular", field_types::BOOL, false),
        field!("title", field_types::STRING, false),
        field!("rating", field_types::FLOAT, false),
        field!("bool_array", field_types::BOOL_ARRAY, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("popular", "DESC"), sort_by("rating", "DESC")];

    let coll_bool = env.create_collection("coll_bool", 1, &fields, "rating").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_bool.add(&json_line);
    }

    // Plain search with no filters - results should be sorted correctly
    query_fields = strs(&["title"]);
    let mut facets: Vec<String> = vec![];
    let mut results =
        search!(coll_bool, "the", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(5 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["1", "3", "4", "9", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // Searching on a bool field
    results =
        search!(coll_bool, "the", query_fields, "popular:true", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["1", "3", "4"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results =
        search!(coll_bool, "*", query_fields, "popular:true", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(7 as usize, results["hits"].size());

    ids = strs(&["1", "0", "3", "5", "6", "7", "4"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // alternative `:=` syntax
    results =
        search!(coll_bool, "the", query_fields, "popular:=true", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(3 as usize, results["hits"].size());

    results =
        search!(coll_bool, "the", query_fields, "popular:false", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(2 as usize, results["hits"].size());

    results =
        search!(coll_bool, "the", query_fields, "popular:= false", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(2 as usize, results["hits"].size());

    ids = strs(&["9", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // searching against a bool array field

    // should be able to filter with an array of boolean values
    let mut res_op = search!(
        coll_bool,
        "the",
        query_fields,
        "bool_array:[true, false]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(res_op.ok(), "{}", res_op.error());
    results = res_op.get();

    assert_eq!(5 as usize, results["hits"].size());

    results = search!(
        coll_bool,
        "the",
        query_fields,
        "bool_array: true",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());
    ids = strs(&["1", "4", "9", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // should be able to search using array with a single element boolean value

    results = search!(
        coll_bool,
        "the",
        query_fields,
        "bool_array:[true]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // not equals on bool field

    results =
        search!(coll_bool, "the", query_fields, "popular:!= true", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("9", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    // not equals on bool array field
    results = search!(
        coll_bool,
        "the",
        query_fields,
        "bool_array:!= [true]",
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
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    // empty filter value
    res_op =
        search!(coll_bool, "the", query_fields, "bool_array:=", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]);

    assert!(!res_op.ok());
    assert_eq!("Error with filter field `bool_array`: Filter value cannot be empty.", res_op.error());

    results = search!(
        coll_bool,
        "the",
        query_fields,
        "popular: !=[true, false]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll_bool");
}

#[test]
fn FilteringWithTokenSeparators() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("code", field_types::STRING, true)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((["."]).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["code"] = json!("7318.15");

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(coll1, "*", EMPTY, "code:=7318.15", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1 as usize, results["hits"].size());

    results = search!(coll1, "*", EMPTY, "code:=`7318.15`", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");

    let mut coll2 = env
        .create_collection_with(
            "coll2",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((["."]).clone()),
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    doc1["id"] = json!("0");
    doc1["code"] = json!("7318.15");

    assert!(coll2.add(doc1.dump()).ok());

    results = search!(coll2, "*", EMPTY, "code:=7318.15", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll2");
}

#[test]
fn ExactFilteringSingleQueryTerm() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("tags", field_types::STRING_ARRAY, false)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((["."]).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("AT&T GoPhone");
    doc1["tags"] = json!(json!(["AT&T GoPhone"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("AT&T");
    doc2["tags"] = json!(json!(["AT&T"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(coll1, "*", EMPTY, "name:=AT&T", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results = search!(coll1, "*", EMPTY, "tags:=AT&T", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Phone");
    doc3["tags"] = json!(json!(["Samsung Phone", "Phone"]));

    assert!(coll1.add(doc3.dump()).ok());

    results = search!(coll1, "*", EMPTY, "tags:=Phone", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn ExactFilteringRepeatingTokensSingularField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("name", field_types::STRING, false)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((["."]).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Cardiology - Interventional Cardiology");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Cardiology - Interventional");

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!("Cardiology - Interventional Cardiology Department");

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["name"] = json!("Interventional Cardiology - Interventional Cardiology");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "name:=Cardiology - Interventional Cardiology",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results =
        search!(coll1, "*", EMPTY, "name:=Cardiology - Interventional", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results =
        search!(coll1, "*", EMPTY, "name:=Interventional Cardiology", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, "*", EMPTY, "name:=Cardiology", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn ExactFilteringRepeatingTokensArrayField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("name", field_types::STRING_ARRAY, false)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((["."]).clone()),
            ],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!(json!(["Cardiology - Interventional Cardiology"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!(json!(["Cardiology - Interventional"]));

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["name"] = json!(json!(["Cardiology - Interventional Cardiology Department"]));

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["name"] = json!(json!(["Interventional Cardiology - Interventional Cardiology"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "name:=Cardiology - Interventional Cardiology",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results =
        search!(coll1, "*", EMPTY, "name:=Cardiology - Interventional", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results =
        search!(coll1, "*", EMPTY, "name:=Interventional Cardiology", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(coll1, "*", EMPTY, "name:=Cardiology", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn ExcludeMultipleTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["alpha"]),
        strs(&["TXBT0eiYnFhkJHqz02Wv0PWN5hp1"]),
        strs(&["3u7RtEn5S9fcnizoUojWUwW23Yf2"]),
        strs(&["HpPALvzDDVc3zMmlAAUySwp8Ir33"]),
        strs(&["9oF2qhYI8sdBa2xJSerfmntpvBr2"]),
        strs(&["5fAnLlld5obG4vhhNIbIeoHe1uB2"]),
        strs(&["4OlIYKbzwIUoAOYy6dfDzCREezg1"]),
        strs(&["4JK1BvoqCuTeMwEZorlKj8hnSl02"]),
        strs(&["3tQBmRH0AQPEWyoKcDNYJyIxQQe2"]),
        strs(&["3Mvl5HZgNwQkHykAqL77oMfo8DW2"]),
        strs(&["3Ipnw5JATpYFyCcdUKTBhCicjoH3"]),
        strs(&["2rizUF2ntNSUVpaXwPdHmSBB6C63"]),
        strs(&["2kMHFOUQhAQK9cQbFNoXGpcAFVD2"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1,
            "-TXBT0eiYnFhkJHqz02Wv0PWN5hp1 -3u7RtEn5S9fcnizoUojWUwW23Yf2 -HpPALvzDDVc3zMmlAAUySwp8Ir33 -9oF2qhYI8sdBa2xJSerfmntpvBr2 -5fAnLlld5obG4vhhNIbIeoHe1uB2 -4OlIYKbzwIUoAOYy6dfDzCREezg1 -4JK1BvoqCuTeMwEZorlKj8hnSl02 -3tQBmRH0AQPEWyoKcDNYJyIxQQe2 -3Mvl5HZgNwQkHykAqL77oMfo8DW2 -3Ipnw5JATpYFyCcdUKTBhCicjoH3 -2rizUF2ntNSUVpaXwPdHmSBB6C63 -2kMHFOUQhAQK9cQbFNoXGpcAFVD2",
            ["title"], "",
            EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn FilteringAfterUpsertOnArrayWithTokenSeparators() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
        field!("tag", field_types::STRING, false),
    ];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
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
    doc1["name"] = json!("david");
    doc1["tags"] = json!(json!(["alpha-beta-gamma", "foo-bar-baz"]));
    doc1["tag"] = json!("foo-bar-baz");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("david");
    doc2["tags"] = json!(json!(["alpha-gamma-beta", "bar-foo-baz"]));
    doc2["tag"] = json!("alpha-beta");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results =
        search!(coll1, "david", ["name"], "tags:=[foo-bar-baz]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // upsert with "foo-bar-baz" removed
    doc1["tags"] = json!(json!(["alpha-beta-gamma"]));
    coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);

    results =
        search!(coll1, "david", ["name"], "tags:=[foo-bar-baz]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());

    results =
        search!(coll1, "david", ["name"], "tags:=[bar-foo-baz]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // repeat for singular string field: upsert with "foo-bar-baz" removed
    doc1["tag"] = json!("alpha-beta-gamma");
    coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);

    results =
        search!(coll1, "david", ["name"], "tag:=[foo-bar-baz]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn FilteringAfterUpsertOnArrayWithSymbolsToIndex() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, false),
        field!("tag", field_types::STRING, false),
    ];

    let mut coll1 = env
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

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("david");
    doc1["tags"] = json!(json!(["alpha-beta-gamma", "foo-bar-baz"]));
    doc1["tag"] = json!("foo-bar-baz");

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("david");
    doc2["tags"] = json!(json!(["alpha-gamma-beta", "bar-foo-baz"]));
    doc2["tag"] = json!("alpha-beta");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results =
        search!(coll1, "david", ["name"], "tags:=[foo-bar-baz]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // upsert with "foo-bar-baz" removed
    doc1["tags"] = json!(json!(["alpha-beta-gamma"]));
    coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);

    results =
        search!(coll1, "david", ["name"], "tags:=[foo-bar-baz]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());

    results =
        search!(coll1, "david", ["name"], "tags:=[bar-foo-baz]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // repeat for singular string field: upsert with "foo-bar-baz" removed
    doc1["tag"] = json!("alpha-beta-gamma");
    coll1.add_with(doc1.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT);

    results =
        search!(coll1, "david", ["name"], "tag:=[foo-bar-baz]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn ComplexFilterQuery() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "ComplexFilterQueryCollection",
                "fields": [
                    {"name": "name", "type": "string"},
                    {"name": "age", "type": "int32"},
                    {"name": "years", "type": "int32[]"},
                    {"name": "rating", "type": "float"},
                    {"name": "tags", "type": "string[]"}
                ]
            }"#,
    );

    let mut op = env.create_collection_json(schema_json.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut json_line = String::new();
    for json_line in infile.iter() {
        let mut add_op = coll.add(&json_line);
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut sort_fields_desc: Vec<SortBy> = vec![sort_by("rating", "DESC")];
    let mut results = search!(
        coll,
        "Jeremy",
        ["name"],
        "(rating:>=0 && years:>2000) && age:>50",
        EMPTY,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());

    results = search!(
        coll,
        "*",
        ["name"],
        "(age:>50 && rating:>5) || years:<2000",
        EMPTY,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    results = search!(
        coll,
        "Jeremy",
        ["name"],
        "(age:>50 || rating:>5) && years:<2000",
        EMPTY,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["4", "3"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll,
        "Jeremy",
        ["name"],
        "(age:<50 && rating:10) || (years:>2000 && rating:<5)",
        EMPTY,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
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

    results = search!(
        coll,
        "Jeremy",
        ["name"],
        "years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))",
        EMPTY,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());

    ids = strs(&["2"]);
    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    let mut extreme_filter = ("(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5))) ||(years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5)))").to_string();

    let mut search_op =
        search!(coll, "Jeremy", ["name"], extreme_filter, EMPTY, sort_fields_desc, [0], 10, 1, FREQUENCY, [false]);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1 as usize, search_op.get()["hits"].size());

    extreme_filter.push_str(&("|| (years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5)))"));
    search_op =
        search!(coll, "Jeremy", ["name"], extreme_filter, EMPTY, sort_fields_desc, [0], 10, 1, FREQUENCY, [false]);
    assert!(!search_op.ok());
    assert_eq!(
        "`filter_by` has too many operations. Maximum allowed: 100. Use `--filter-by-max-ops` command line argument to customize this value.",
        search_op.error()
    );

    env.set_filter_by_max_ops(109);

    let mut coll2 = env.get_collection("ComplexFilterQueryCollection").unwrap();
    search_op =
        search!(coll2, "Jeremy", ["name"], extreme_filter, EMPTY, sort_fields_desc, [0], 10, 1, FREQUENCY, [false]);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(1 as usize, search_op.get()["hits"].size());

    extreme_filter.push_str(&("|| (years:>2000 && ((age:<30 && rating:>5) || (age:>50 && rating:<5)))"));
    search_op =
        search!(coll2, "Jeremy", ["name"], extreme_filter, EMPTY, sort_fields_desc, [0], 10, 1, FREQUENCY, [false]);
    assert!(!search_op.ok());
    assert_eq!(
        "`filter_by` has too many operations. Maximum allowed: 109. Use `--filter-by-max-ops` command line argument to customize this value.",
        search_op.error()
    );

    env.drop_collection("ComplexFilterQueryCollection");
}

#[test]
fn PrefixSearchWithFilter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/documents.jsonl");
    let mut search_fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    query_fields = strs(&["title"]);
    sort_fields = vec![sort_by(sort_field_const::text_match, "DESC"), sort_by("points", "DESC")];

    let mut collection = env.create_collection("collection", 4, &search_fields, "points").get();

    let mut json_line = String::new();

    // dummy record for record id 0: to make the test record IDs to match with line numbers
    json_line = "{\"points\":10,\"title\":\"z\"}".to_string();
    collection.add(&json_line);

    for json_line in infile.iter() {
        collection.add(&json_line);
    }

    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        collection,
        "what ex",
        query_fields,
        "points: >10",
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
    assert_eq!(7 as usize, results["hits"].size());
    let mut ids: Vec<String> = strs(&["6", "12", "19", "22", "13", "8", "15"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    env.drop_collection("collection");
}

#[test]
fn LargeFilterToken() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut json = parse(
        r#"{
                "name": "LargeFilterTokenCollection",
                "fields": [
                    {"name": "uri", "type": "string"}
                ],
                "symbols_to_index": [
                    "/",
                    "-"
                ]
            }"#,
    );

    let mut op = env.create_collection_json(json.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    json.clear();
    let mut token = ("rade/aols/insolvenzrecht/persoenliche-risiken-fuer-organe-von-kapitalgesellschaften-gmbh-geschaeftsfuehrer-ag-vorstand").to_string();
    json["uri"] = json!(token);
    let mut add_op = coll.add(json.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll, "*", query_fields, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    results = search!(
        coll,
        "*",
        query_fields,
        format!("{}{}", "uri:", token),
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

    token.truncate(100); // Max token length that's indexed is 100, we'll still get a match.
    results = search!(
        coll,
        "*",
        query_fields,
        format!("{}{}", "uri:", token),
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

    token.truncate(99);
    results = search!(
        coll,
        "*",
        query_fields,
        format!("{}{}", "uri:", token),
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());
}

#[test]
fn NonIndexedFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut json = parse(
        r#"{
                "name": "NonIndexedCollection",
                "fields": [
                    {"name": "uri", "type": "string"},
                    {"name": "non_index", "type": "string", "index": false, "optional": true}
                ]
            }"#,
    );

    let mut op = env.create_collection_json(json.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    json.clear();
    json = parse(
        r#"{
                "uri": "token",
                "non_index": "foo"
            }"#,
    );
    let mut add_op = coll.add(json.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert_eq!(1 as usize, search_op.get()["hits"].size());

    search_op = search!(coll, "*", EMPTY, "non_index:= bar", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(!search_op.ok());
    assert_eq!("Cannot filter on non-indexed field `non_index`.", search_op.error());
}

#[test]
fn ComputeFilterResult() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    for i in 0..50 {
        let mut doc = json!({});

        doc["title"] = json!((if i < 10 { "foo" } else { "bar" }));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut res_op = search!(coll1, "*", EMPTY, "title: foo", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]);

    let mut results = res_op.get();

    assert_eq!(10, results["found"]);

    res_op = search!(coll1, "*", EMPTY, "title: bar && points:>=10", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]);

    results = res_op.get();

    assert_eq!(40, results["found"]);

    env.drop_collection("coll1");
}

#[test]
fn PrefixFilterOnTextFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, false),
        field!("cast", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_mul_fields.add(&json_line);
    }

    let mut results =
        search!(coll_mul_fields, "*", EMPTY, "cast: Chris", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["6", "8", "1", "7"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(coll_mul_fields, "*", EMPTY, "cast: Ch*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["6", "8", "1", "7"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(coll_mul_fields, "*", EMPTY, "cast: M*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["3", "2", "16"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results =
        search!(coll_mul_fields, "*", EMPTY, "cast: Chris P*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(2 as usize, results["hits"].size());

    ids = strs(&["1", "7"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results =
        search!(coll_mul_fields, "*", EMPTY, "cast: [Martin, Chris P*]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(3 as usize, results["hits"].size());

    ids = strs(&["2", "1", "7"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results =
        search!(coll_mul_fields, "*", EMPTY, "cast: [M*, Chris P*]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(5 as usize, results["hits"].size());

    ids = strs(&["3", "2", "16", "1", "7"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    let mut schema_json = parse(
        r#"{
                "name": "Names",
                "fields": [
                    {"name": "name", "type": "string", "optional": true},
                    {"name": "names", "type": "string[]", "optional": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "name": "Steve Jobs"
            }"#,
        ),
        parse(
            r#"{
                "name": "Adam Stator"
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("name:= S*")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("Steve Jobs", res_obj["hits"][0]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("name: S*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("Adam Stator", res_obj["hits"][0]["document"]["name"]);
    assert_eq!("Steve Jobs", res_obj["hits"][1]["document"]["name"]);

    documents = vec![
        parse(
            r#"{
                "name": "Steve Reiley"
            }"#,
        ),
        parse(
            r#"{
                "name": "Storm"
            }"#,
        ),
        parse(
            r#"{
                "name": "Steve Rogers"
            }"#,
        ),
    ];

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("name:= St*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["name"]);
    assert_eq!("Storm", res_obj["hits"][1]["document"]["name"]);
    assert_eq!("Steve Reiley", res_obj["hits"][2]["document"]["name"]);
    assert_eq!("Steve Jobs", res_obj["hits"][3]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("name: St*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["name"]);
    assert_eq!("Storm", res_obj["hits"][1]["document"]["name"]);
    assert_eq!("Steve Reiley", res_obj["hits"][2]["document"]["name"]);
    assert_eq!("Adam Stator", res_obj["hits"][3]["document"]["name"]);
    assert_eq!("Steve Jobs", res_obj["hits"][4]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("name:= Steve R*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["name"]);
    assert_eq!("Steve Reiley", res_obj["hits"][1]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("name: Steve R*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["name"]);
    assert_eq!("Steve Reiley", res_obj["hits"][1]["document"]["name"]);

    documents = vec![
        parse(
            r#"{
                "names": []
            }"#,
        ),
        parse(
            r#"{
                "names": ["Steve Jobs"]
            }"#,
        ),
        parse(
            r#"{
                "names": ["Adam Stator"]
            }"#,
        ),
    ];

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names:= St*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("Steve Jobs", res_obj["hits"][0]["document"]["names"][0]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names: St*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("Adam Stator", res_obj["hits"][0]["document"]["names"][0]);
    assert_eq!("Steve Jobs", res_obj["hits"][1]["document"]["names"][0]);

    documents = vec![
        parse(
            r#"{
                "names": ["Steve Reiley"]
            }"#,
        ),
        parse(
            r#"{
                "names": ["Storm"]
            }"#,
        ),
        parse(
            r#"{
                "names": ["Adam", "Steve Rogers"]
            }"#,
        ),
    ];

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names:= St*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["names"][1]);
    assert_eq!("Storm", res_obj["hits"][1]["document"]["names"][0]);
    assert_eq!("Steve Reiley", res_obj["hits"][2]["document"]["names"][0]);
    assert_eq!("Steve Jobs", res_obj["hits"][3]["document"]["names"][0]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names: St*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["names"][1]);
    assert_eq!("Storm", res_obj["hits"][1]["document"]["names"][0]);
    assert_eq!("Steve Reiley", res_obj["hits"][2]["document"]["names"][0]);
    assert_eq!("Adam Stator", res_obj["hits"][3]["document"]["names"][0]);
    assert_eq!("Steve Jobs", res_obj["hits"][4]["document"]["names"][0]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names:= Steve*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["names"][1]);
    assert_eq!("Steve Reiley", res_obj["hits"][1]["document"]["names"][0]);
    assert_eq!("Steve Jobs", res_obj["hits"][2]["document"]["names"][0]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names: Steve*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["names"][1]);
    assert_eq!("Steve Reiley", res_obj["hits"][1]["document"]["names"][0]);
    assert_eq!("Steve Jobs", res_obj["hits"][2]["document"]["names"][0]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names:= Steve R*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["names"][1]);
    assert_eq!("Steve Reiley", res_obj["hits"][1]["document"]["names"][0]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names: Steve R*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(2, res_obj["found"].i());
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("Steve Rogers", res_obj["hits"][0]["document"]["names"][1]);
    assert_eq!("Steve Reiley", res_obj["hits"][1]["document"]["names"][0]);

    documents = vec![
        parse(
            r#"{
                "names": ["Steve Runner foo"]
            }"#,
        ),
        parse(
            r#"{
                "names": ["foo Steve Runner"]
            }"#,
        ),
    ];

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names:= Steve R*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(3, res_obj["found"].i());
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("Steve Runner foo", res_obj["hits"][0]["document"]["names"][0]);
    assert_eq!("Steve Rogers", res_obj["hits"][1]["document"]["names"][1]);
    assert_eq!("Steve Reiley", res_obj["hits"][2]["document"]["names"][0]);

    req_params = params(&[
        (&*("collection"), &*("Names")),
        (&*("q"), &*("s")),
        (&*("query_by"), &*("names")),
        (&*("filter_by"), &*("names: Steve R*")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("foo Steve Runner", res_obj["hits"][0]["document"]["names"][0]);
    assert_eq!("Steve Runner foo", res_obj["hits"][1]["document"]["names"][0]);
    assert_eq!("Steve Rogers", res_obj["hits"][2]["document"]["names"][1]);
    assert_eq!("Steve Reiley", res_obj["hits"][3]["document"]["names"][0]);
}

#[test]
fn InfixFilterOnTextFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // Create collection with infix: true on string fields
    let mut schema_json = parse(
        r#"{
                "name": "InfixFilterColl",
                "fields": [
                    {"name": "title", "type": "string", "infix": true},
                    {"name": "cast", "type": "string[]", "infix": true},
                    {"name": "name_no_infix", "type": "string"},
                    {"name": "points", "type": "int32"}
                ],
                "default_sorting_field": "points"
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{"title": "Captain America", "cast": ["Chris Evans", "Scarlett Johansson"], "name_no_infix": "foo", "points": 78}"#,
        ),
        parse(
            r#"{"title": "Anchorman", "cast": ["Chris Parnell", "Josh Lawson"], "name_no_infix": "bar", "points": 63}"#,
        ),
        parse(
            r#"{"title": "There Will Be Blood", "cast": ["Martin Stringer", "Jacob Stringer"], "name_no_infix": "baz", "points": 81}"#,
        ),
        parse(
            r#"{"title": "Good Will Hunting", "cast": ["Matt Damon", "Ben Affleck"], "name_no_infix": "qux", "points": 83}"#,
        ),
        parse(
            r#"{"title": "Percy Jackson", "cast": ["Logan Lerman", "Alexandra Daddario"], "name_no_infix": "quux", "points": 59}"#,
        ),
        parse(r#"{"title": "Quantum Quest", "cast": ["Chris Pine"], "name_no_infix": "corge", "points": 52}"#),
    ];

    for json in documents.iter() {
        let mut add_op = coll.add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    // Test 1: Basic single-token infix on array field - *ris* should match "Chris" (Evans, Parnell, Pine)
    let mut results = search!(coll, "*", EMPTY, "cast: *ris*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(3 as usize, results["hits"].size());
    let mut result_ids = std::collections::BTreeSet::<String>::new();
    for i in 0..results["hits"].size() {
        result_ids.insert(results["hits"][i]["document"]["id"].s());
    }
    assert!((result_ids.count("0") != 0));
    assert!((result_ids.count("1") != 0));
    assert!((result_ids.count("5") != 0));

    // Test 2: Infix on string field - *pta* should match "Captain America"
    results = search!(coll, "*", EMPTY, "title: *pta*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("Captain America", results["hits"][0]["document"]["title"]);

    // Test 3: Infix with no matches
    results = search!(coll, "*", EMPTY, "cast: *zzz*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());

    // Test 4: OR of infix values - [*ris*, *art*] matches Chris* and Martin
    results = search!(coll, "*", EMPTY, "cast: [*ris*, *art*]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    result_ids.clear();
    for i in 0..results["hits"].size() {
        result_ids.insert(results["hits"][i]["document"]["id"].s());
    }
    assert!((result_ids.count("0") != 0));
    assert!((result_ids.count("1") != 0));
    assert!((result_ids.count("2") != 0));
    assert!((result_ids.count("5") != 0));

    // Test 5: Error when field lacks infix: true
    let mut res_op = search!(coll, "*", EMPTY, "name_no_infix: *foo*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
    assert!(!res_op.ok());
    assert_eq!(400, res_op.code());
    assert_eq!(
        "Error with filter field `name_no_infix`: Infix filtering requires the field to have `infix: true` in the schema.",
        res_op.error()
    );

    // Test 6: Mixed infix + exact in OR - [*ris*, Martin]
    results = search!(coll, "*", EMPTY, "cast: [*ris*, Martin]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    result_ids.clear();
    for i in 0..results["hits"].size() {
        result_ids.insert(results["hits"][i]["document"]["id"].s());
    }
    assert!((result_ids.count("0") != 0));
    assert!((result_ids.count("1") != 0));
    assert!((result_ids.count("2") != 0));
    assert!((result_ids.count("5") != 0));

    // Test 7: Mixed infix + prefix in OR - [*ris*, Ma*]
    results = search!(coll, "*", EMPTY, "cast: [*ris*, Ma*]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    result_ids.clear();
    for i in 0..results["hits"].size() {
        result_ids.insert(results["hits"][i]["document"]["id"].s());
    }
    assert!((result_ids.count("0") != 0));
    assert!((result_ids.count("1") != 0));
    assert!((result_ids.count("2") != 0));
    assert!((result_ids.count("3") != 0));
    assert!((result_ids.count("5") != 0));

    // Test 8: Infix combined with AND on another field
    results =
        search!(coll, "*", EMPTY, "cast: *ris* && points: >60", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    result_ids.clear();
    for i in 0..results["hits"].size() {
        result_ids.insert(results["hits"][i]["document"]["id"].s());
    }
    assert_eq!(2 as usize, results["hits"].size());
    assert!((result_ids.count("0") != 0));
    assert!((result_ids.count("1") != 0));

    // Test 9: Infix on title (non-array string field) - *unt* matches "Good Will Hunting"
    results = search!(coll, "*", EMPTY, "title: *unt*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("Good Will Hunting", results["hits"][0]["document"]["title"]);

    // Test 10: enable_lazy_filter=true + OR of infix values, cast:[*an*,*in*] with q:"will".
    {
        let mut req_params = params(&[
            (&*("collection"), &*("InfixFilterColl")),
            (&*("q"), &*("will")),
            (&*("query_by"), &*("title")),
            (&*("filter_by"), &*("cast: [*an*, *in*]")),
            (&*("enable_lazy_filter"), &*("true")),
        ]);
        let mut embedded_params = json!({});
        let mut json_res = String::new();

        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());
        let mut res_obj = parse(&json_res);
        assert_eq!(1, res_obj["found"].i());
        assert_eq!("2", res_obj["hits"][0]["document"]["id"].s());
    }

    // Test 11: enable_lazy_filter=true + negated OR of infix values, cast:![*an*,*in*] with q:"will".
    // NOT([0,2,4,5]) = {1,3}. "will" in title: {2,3}. Result = {3}.
    {
        let mut req_params = params(&[
            (&*("collection"), &*("InfixFilterColl")),
            (&*("q"), &*("will")),
            (&*("query_by"), &*("title")),
            (&*("filter_by"), &*("cast: ! [*an*, *in*]")),
            (&*("enable_lazy_filter"), &*("true")),
        ]);
        let mut embedded_params = json!({});
        let mut json_res = String::new();

        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());
        let mut res_obj = parse(&json_res);
        assert_eq!(1, res_obj["found"].i());
        assert_eq!("3", res_obj["hits"][0]["document"]["id"].s());
    }

    // Test 12: Exact-match operator (:=) with infix-style value — cast:= *in*.
    // No exact matches to "in" in our cast so should return 0
    results = search!(coll, "*", EMPTY, "cast:= *in*", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());
}

#[test]
fn ExactFilterOnLongField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
         "name": "companies",
         "fields": [
           {"name": "keywords", "type": "string[]"}
         ]
       }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut coll = op.get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");

    let mut arr_value = String::new();

    // when value exceeds 128 tokens, we will fail gracefully
    for i in 0..130 {
        arr_value.push_str(&(format!("{}{}{}", "foo", (i).to_string(), " ")));
    }
    doc1["keywords"] = json!(json!([arr_value]));

    assert!(coll.add(doc1.dump()).ok());

    let mut results = search!(
        coll,
        "*",
        EMPTY,
        format!("{}{}", "keywords:=", arr_value),
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(0 as usize, results["hits"].size());
}

#[test]
fn FilterOnStemmedField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
         "name": "companies",
         "fields": [
           {"name": "keywords", "type": "string[]", "facet": true, "stem": true }
         ]
       }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut coll = op.get();

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "id": "124",
                "keywords": ["Running Shoes"]
            }"#,
        ),
        parse(
            r#"{
                "id": "125",
                "keywords": ["Baking"]
            }"#,
        ),
    ];
    for json in documents.iter() {
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut results = search!(coll, "*", EMPTY, "keywords:=Baking", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("125", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "keywords:=Running Shoes", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("124", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "keywords:=run Shoes", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("124", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "keywords:=run Shoe", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("124", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "keywords:shoe", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("124", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "keywords:[shoe, baking]", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("125", results["hits"][0]["document"]["id"].s());
    assert_eq!("124", results["hits"][1]["document"]["id"].s());
}

#[test]
fn MaxFilterByCandidates() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    for i in 0..20 {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "Independent", (i).to_string()));
        doc["points"] = json!(i);
        coll1.add(doc.dump());
    }

    let mut req_params =
        params(&[(&*("collection"), &*("coll1")), (&*("q"), &*("*")), (&*("filter_by"), &*("title:independent*"))]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());
    assert_eq!("Independent19", res_obj["hits"][0]["document"]["title"]);
    assert_eq!("Independent18", res_obj["hits"][1]["document"]["title"]);
    assert_eq!("Independent17", res_obj["hits"][2]["document"]["title"]);
    assert_eq!("Independent16", res_obj["hits"][3]["document"]["title"]);

    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("title:independent*")),
        (&*("max_filter_by_candidates"), &*("0")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"].i());
    assert_eq!(0 as usize, res_obj["hits"].size());

    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("title:independent*")),
        (&*("max_filter_by_candidates"), &*("1")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("Independent19", res_obj["hits"][0]["document"]["title"]);
}

#[test]
fn FilterOnObjectFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "Products",
                "fields": [
                    {"name": "product_id", "type": "string"},
                    {"name": "product_name", "type": "string", "infix": true},
                    {"name": "product_description", "type": "string"},
                    {"name": "embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}},
                    {"name": "rating", "type": "int32"},
                    {"name": "stocks", "type": "object"},
                    {"name": "stocks.*", "type": "auto", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "product_id": "product_a",
                "product_name": "shampoo",
                "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.",
                "rating": "2",
                "stocks": {
                    "26": {
                        "rec": true
                    }
                }
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_b",
                "product_name": "soap",
                "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.",
                "rating": "4",
                "stocks": {
                    "26": {
                        "rec": false
                    }
                }
            }"#,
        ),
        parse(
            r#"{
                "product_id": "product_c",
                "product_name": "comb",
                "product_description": "Experience the natural elegance and gentle care of our handcrafted wooden combs – because your hair deserves the best.",
                "rating": "3",
                "stocks": {}
            }"#,
        ),
    ];

    env.set_model_dir(test_models_dir());

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("stocks.26.rec:true")),
        (&*("include_fields"), &*("product_id, product_name, stocks")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("stocks"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["stocks"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["stocks"].count("26"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["stocks"]["26"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["stocks"]["26"].count("rec"));
    assert!(res_obj["hits"][0]["document"]["stocks"]["26"]["rec"].b());

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("stocks.26.rec:false")),
        (&*("include_fields"), &*("product_id, product_name, stocks")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"].i());
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("product_b", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("stocks"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["stocks"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["stocks"].count("26"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["stocks"]["26"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["stocks"]["26"].count("rec"));
    assert!(!res_obj["hits"][0]["document"]["stocks"]["26"]["rec"].b());
}

#[test]
fn IgnoreFieldValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, false),
        field!("cast", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_mul_fields.add(&json_line);
    }

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut req_params =
        params(&[(&*("collection"), &*("coll_mul_fields")), (&*("q"), &*("*")), (&*("filter_by"), &*("age: 100"))]);
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Could not find a filter field named `age` in the schema.", search_op.error());

    req_params = params(&[
        (&*("collection"), &*("coll_mul_fields")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("age: 100")),
        (&*("validate_field_names"), &*("false")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"]);

    req_params = params(&[
        (&*("collection"), &*("coll_mul_fields")),
        (&*("q"), &*("the")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*("age: 100")),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("validate_field_names"), &*("false")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"]);

    req_params = params(&[
        (&*("collection"), &*("coll_mul_fields")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("age: 100 && points: 75")),
        (&*("validate_field_names"), &*("false")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(0, res_obj["found"]);

    req_params = params(&[
        (&*("collection"), &*("coll_mul_fields")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("age: 100 || points: 75")),
        (&*("validate_field_names"), &*("false")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("8", res_obj["hits"][0]["document"]["id"]);
}

#[test]
fn NestedObjectFieldsFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "menu",
                "fields": [
                    {"name": "name", "type": "string", "infix": true},
                    {"name": "ingredients", "type": "object[]"},
                    {"name": "ingredients.*", "type": "auto", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "name": "Pasta",
                "ingredients": [{"name": "Che,ese", "concentration": 40}, {"name" : "spinach", "concentration": 10},
                                {"name": "jalepeno", "concentration": 20}]
            }"#,
        ),
        parse(
            r#"{
                "name": "Pizza",
                "ingredients": [{"name": "chee.se", "concentration": 30}, {"name": "pizza sauce", "concentration": 30},
                                {"name": "olives", "concentration": 30}]
            }"#,
        ),
        parse(
            r#"{
                "name": "Lasagna",
                "ingredients": [{"name": "Cheese", "concentration": 60}, {"name": "jalepeno", "concentration": 20},
                                {"name": "olives", "concentration": 20}]
            }"#,
        ),
        parse(
            r#"{
                "name": "Popcorn",
                "ingredients": [{"name": "chee.se", "concentration": 30}]
            }"#,
        ),
        parse(
            r#"{
                "name": "Pizza Rolls",
                "ingredients": [{"name": "chee/se", "concentration": 60}, {"name": "pizza sauce", "concentration": 5},
                                {"name" : "corn", "concentration": 40}]
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("name: p* && ingredients.{name : cheese && concentration :<50}")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&json_res);
    assert_eq!(3, result["found"].i());
    assert_eq!(3 as usize, result["hits"].size());
    assert_eq!("Popcorn", result["hits"][0]["document"]["name"]);
    assert_eq!("Pizza", result["hits"][1]["document"]["name"]);
    assert_eq!("Pasta", result["hits"][2]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients.{name : olives && concentration :<50} && name : l*")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("Lasagna", result["hits"][0]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("p*")),
        (&*("query_by"), &*("name")),
        (&*("filter_by"), &*("ingredients.{name : cheese && concentration :<50}")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(3, result["found"].i());
    assert_eq!(3 as usize, result["hits"].size());
    assert_eq!("Popcorn", result["hits"][0]["document"]["name"]);
    assert_eq!("Pizza", result["hits"][1]["document"]["name"]);
    assert_eq!("Pasta", result["hits"][2]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients.{name : [jalepeno, olives] && concentration :<30}")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(2, result["found"].i());
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("Lasagna", result["hits"][0]["document"]["name"]);
    assert_eq!("Pasta", result["hits"][1]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients.{name : [jalepeno, olives] && concentration :[10..20]}")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(2, result["found"].i());
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("Lasagna", result["hits"][0]["document"]["name"]);
    assert_eq!("Pasta", result["hits"][1]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients.{name : cheese && concentration :[10..30, >=60]}")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(4, result["found"].i());
    assert_eq!(4 as usize, result["hits"].size());
    assert_eq!("Pizza Rolls", result["hits"][0]["document"]["name"]);
    assert_eq!("Popcorn", result["hits"][1]["document"]["name"]);
    assert_eq!("Lasagna", result["hits"][2]["document"]["name"]);
    assert_eq!("Pizza", result["hits"][3]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("a")),
        (&*("query_by"), &*("name")),
        (&*("infix"), &*("always")),
        (&*("filter_by"), &*("ingredients.{name : cheese && concentration :<50} && name: p*")),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(2, result["found"].i());
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("Pizza", result["hits"][0]["document"]["name"]);
    assert_eq!("Pasta", result["hits"][1]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("a")),
        (&*("query_by"), &*("name")),
        (&*("infix"), &*("always")),
        (
            &*("filter_by"),
            &*("ingredients.{name : olives && concentration :<50} || ingredients.{name : cheese && concentration :>50}"),
        ),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(3, result["found"].i());
    assert_eq!(3 as usize, result["hits"].size());
    assert_eq!("Pizza Rolls", result["hits"][0]["document"]["name"]);
    assert_eq!("Lasagna", result["hits"][1]["document"]["name"]);
    assert_eq!("Pizza", result["hits"][2]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("a")),
        (&*("query_by"), &*("name")),
        (&*("infix"), &*("always")),
        (
            &*("filter_by"),
            &*("ingredients.{(name : olives && concentration :<50) || (name : cheese && concentration :>50)}"),
        ),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(3, result["found"].i());
    assert_eq!(3 as usize, result["hits"].size());
    assert_eq!("Pizza Rolls", result["hits"][0]["document"]["name"]);
    assert_eq!("Lasagna", result["hits"][1]["document"]["name"]);
    assert_eq!("Pizza", result["hits"][2]["document"]["name"]);

    //validation tests
    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients.{name : cheese && }")),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Could not parse the filter query: unbalanced `&&` operands.", search_op.error());

    //missing } at end
    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients.{name : cheese && concentration:30")),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Could not parse the object filter: unbalanced curly braces.", search_op.error());

    //typo in nested field name
    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients.{name : cheese && concentrations:30}")),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Could not find a filter field named `ingredients.concentrations` in the schema.", search_op.error());

    //invalid nested field
    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients.{name : cheese && concentration:30 && cost:<100}")),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Could not find a filter field named `ingredients.cost` in the schema.", search_op.error());

    //missing . after {
    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("ingredients{name : cheese && concentration:30}")),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("include_fields"), &*("name, ingredients")),
    ]);

    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Could not find a filter field named `ingredients{name` in the schema.", search_op.error());
}

#[test]
fn NestedObjectFieldsFilteringMultiple() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "menu",
                "fields": [
                    {"name": "name", "type": "string", "infix": true},
                    {"name": "ingredients", "type": "object[]"},
                    {"name": "ingredients.*", "type": "auto", "optional": true},
                    {"name": "country", "type": "object[]"},
                    {"name": "country.*", "type": "auto", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
    );

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "name": "Pasta",
                "ingredients": [{"name": "cheese", "concentration": 40}, {"name" : "spinach", "concentration": 10},
                                {"name": "jalepeno", "concentration": 20}],
                "country": [{"name": "Italy", "consumption": 60}, {"name": "India", "consumption": 20},
                            {"name": "England", "consumption": 45}]
            }"#,
        ),
        parse(
            r#"{
                "name": "Pizza",
                "ingredients": [{"name": "cheese", "concentration": 30}, {"name": "pizza sauce", "concentration": 30},
                                {"name": "olives", "concentration": 30}],
                "country": [{"name": "Italy", "consumption": 80}, {"name": "India", "consumption": 50},
                            {"name": "England", "consumption": 75}]
            }"#,
        ),
        parse(
            r#"{
                "name": "Lasagna",
                "ingredients": [{"name": "cheese", "concentration": 60}, {"name": "jalepeno", "concentration": 20},
                                {"name": "olives", "concentration": 20}],
                "country": [{"name": "Italy", "consumption": 44}, {"name": "India", "consumption": 12},
                            {"name": "England", "consumption": 55}]
            }"#,
        ),
        parse(
            r#"{
                "name": "Popcorn",
                "ingredients": [{"name": "cheese", "concentration": 30}],
                "country": [{"name": "Italy", "consumption": 20}, {"name": "India", "consumption": 70},
                            {"name": "England", "consumption": 35}]
            }"#,
        ),
        parse(
            r#"{
                "name": "Pizza Rolls",
                "ingredients": [{"name": "cheese", "concentration": 60}, {"name": "pizza sauce", "concentration": 5},
                                {"name" : "corn", "concentration": 40}],
                "country": [{"name": "Italy", "consumption": 10}, {"name": "India", "consumption": 50},
                            {"name": "England", "consumption": 15}]
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("country.{name : India && consumption :>20} && ingredients.{name : cheese && concentration :<50}"),
        ),
        (&*("include_fields"), &*("name, ingredients, country")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&json_res);
    assert_eq!(2, result["found"].i());
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("Popcorn", result["hits"][0]["document"]["name"]);
    assert_eq!("Pizza", result["hits"][1]["document"]["name"]);

    req_params = params(&[
        (&*("collection"), &*("menu")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("country.{name : I* && consumption :>20} && name: l* && ingredients.{name : olives && concentration :20}"),
        ),
        (&*("include_fields"), &*("name, ingredients, country")),
    ]);
    json_res.clear();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("Lasagna", result["hits"][0]["document"]["name"]);
}

#[test]
fn FilterOnFieldWithSymbolsToIndex() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // Test filtering with field-level symbols_to_index configuration

    let mut schema = parse(
        r#"{
        "name": "symbols_test",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "root", "type": "string", "symbols_to_index": ["~"]}
        ]
    }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();

    let mut doc1 = parse(
        r#"{
        "title": "Document one",
        "root": "~~"
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "title": "Document two",
        "root": "somethingElse"
    }"#,
    );

    assert!(coll.add(doc1.dump()).ok());
    assert!(coll.add(doc2.dump()).ok());

    let mut results = search!(coll, "*", ["title"], "root:=~~", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("Document one", results["hits"][0]["document"]["title"].s());
    assert_eq!("~~", results["hits"][0]["document"]["root"].s());

    results = search!(coll, "*", ["title"], "root:=somethingElse", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("Document two", results["hits"][0]["document"]["title"].s());

    env.drop_collection("symbols_test");
}

#[test]
fn DeepNestedObjectFieldsFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "menu_nested",
                "fields": [
                    {"name": "main", "type": "object"},
                    {"name": "main.name", "type": "string", "infix": true},
                    {"name": "main.ingredients", "type": "object[]"},
                    {"name": "main.ingredients.*", "type": "auto", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
    );

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{"main": {
                            "name": "Pasta",
                            "ingredients": [{"name": "cheese", "concentration": 40, "vegan_available": true}, {"name" : "spinach", "concentration": 10},
                                            {"name": "jalepeno", "concentration": 20}]
                }
            }"#,
        ),
        parse(
            r#"{"main": {
                            "name": "Pizza",
                            "ingredients": [{"name": "cheese", "concentration": 30, "vegan_available": false}, {"name": "pizza sauce", "concentration": 30},
                                            {"name": "olives", "concentration": 30}]
                }
            }"#,
        ),
        parse(
            r#"{"main": {
                            "name": "Lasagna",
                            "ingredients": [{"name": "cheese", "concentration": 60, "vegan_available": true}, {"name": "jalepeno", "concentration": 20},
                                            {"name": "olives", "concentration": 20}]
                }
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("menu_nested")),
        (&*("q"), &*("*")),
        (
            &*("filter_by"),
            &*("main.name: p* && main.ingredients.{name : cheese && concentration :<50 && vegan_available:true}"),
        ),
        (&*("include_fields"), &*("main.name, main.ingredients")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&json_res);
    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("Pasta", result["hits"][0]["document"]["main"]["name"]);

    //deep nested field
    schema_json = parse(
        r#"{
                "name": "menu_nested_deep",
                "fields": [
                    {"name": "root", "type": "object"},
                    {"name": "root.main", "type": "object"},
                    {"name": "root.main.name", "type": "string", "infix": true},
                    {"name": "root.main.ingredients", "type": "object[]"},
                    {"name": "root.main.ingredients.*", "type": "auto", "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
    );

    documents = vec![
        parse(
            r#"{"root" : {
                            "main": {
                                        "name": "Pasta",
                                        "ingredients": [{"name": "cheese", "concentration": 40}, {"name" : "spinach", "concentration": 10},
                                                        {"name": "jalepeno", "concentration": 20}]
                            }
                }
            }"#,
        ),
        parse(
            r#"{"root": {
                            "main": {
                                        "name": "Pizza",
                                        "ingredients": [{"name": "cheese", "concentration": 30}, {"name": "pizza sauce", "concentration": 30},
                                                        {"name": "olives", "concentration": 30}]
                            }
                }
            }"#,
        ),
        parse(
            r#"{"root": {
                            "main": {
                                        "name": "Lasagna",
                                        "ingredients": [{"name": "cheese", "concentration": 60}, {"name": "jalepeno", "concentration": 20},
                                                        {"name": "olives", "concentration": 20}]
                            }
                }
            }"#,
        ),
    ];

    collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("menu_nested_deep")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("root.main.name: p* && root.main.ingredients.{name : cheese && concentration :<50}")),
        (&*("include_fields"), &*("root.main.name, root.main.ingredients")),
    ]);
    json_res.clear();

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(2, result["found"].i());
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("Pizza", result["hits"][0]["document"]["root"]["main"]["name"]);
    assert_eq!("Pasta", result["hits"][1]["document"]["root"]["main"]["name"]);
}

#[test]
fn DeepNestedFieldsInsideObjectFilter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "show_nested",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "performances", "type": "object[]"},
                    {"name": "performances.startDate.localTimeHour", "type": "int32[]"},
                    {"name": "performances.pricing.minPrice", "type": "int64[]"}
                ],
                "enable_nested_fields": true
            }"#,
    );

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "title": "Same Object Match",
                "performances": [
                    {"startDate": {"localTimeHour": 19}, "pricing": {"minPrice": 4500}},
                    {"startDate": {"localTimeHour": 18}, "pricing": {"minPrice": 9000}}
                ]
            }"#,
        ),
        parse(
            r#"{
                "title": "Split Object Match",
                "performances": [
                    {"startDate": {"localTimeHour": 19}, "pricing": {"minPrice": 9000}},
                    {"startDate": {"localTimeHour": 18}, "pricing": {"minPrice": 4500}}
                ]
            }"#,
        ),
        parse(
            r#"{
                "title": "No Match",
                "performances": [
                    {"startDate": {"localTimeHour": 20}, "pricing": {"minPrice": 9000}}
                ]
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("show_nested")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("performances.{startDate.localTimeHour:19 && pricing.minPrice:<5000}")),
        (&*("include_fields"), &*("title, performances")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&json_res);
    assert_eq!(1, result["found"].i());
    assert_eq!(1 as usize, result["hits"].size());
    assert_eq!("Same Object Match", result["hits"][0]["document"]["title"]);
}

#[test]
fn ArrayFieldInsideObjectFilter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
                "name": "inventory_nested_offers",
                "fields": [
                    {"name": "title", "type": "string"},
                    {"name": "offers", "type": "object[]"},
                    {"name": "offers.quantities", "type": "int32[]", "range_index": true},
                    {"name": "offers.markers", "type": "string[]"},
                    {"name": "offers.enabled", "type": "bool[]"},
                    {"name": "offers.score", "type": "float[]"},
                    {"name": "offers.minCost", "type": "int32[]", "range_index": true},
                    {"name": "offers.maxCost", "type": "int32[]", "range_index": true}
                ],
                "enable_nested_fields": true
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "title": "Same Offer Numeric Match",
                "offers": [
                    {"quantities": [1, 3], "markers": ["standard"], "enabled": [false], "score": [2.0], "minCost": 7000, "maxCost": 4500},
                    {"quantities": [1], "markers": ["backup"], "enabled": [false], "score": [5.0], "minCost": 9000, "maxCost": 12000}
                ]
            }"#,
        ),
        parse(
            r#"{
                "title": "Split Offer Numeric Match",
                "offers": [
                    {"quantities": [2, 3], "markers": ["standard"], "enabled": [false], "score": [1.0], "minCost": 9000, "maxCost": 12000},
                    {"quantities": [1], "markers": ["backup"], "enabled": [false], "score": [5.0], "minCost": 7000, "maxCost": 4500}
                ]
            }"#,
        ),
        parse(
            r#"{
                "title": "String Marker Match",
                "offers": [
                    {"quantities": [1], "markers": ["priority", "manual"], "enabled": [true, false], "score": [1.25], "minCost": 7200, "maxCost": 5000}
                ]
            }"#,
        ),
        parse(
            r#"{
                "title": "Split Marker Match",
                "offers": [
                    {"quantities": [1], "markers": ["priority"], "enabled": [true], "score": [1.0], "minCost": 9000, "maxCost": 10000},
                    {"quantities": [1], "markers": ["standard"], "enabled": [false], "score": [5.0], "minCost": 7200, "maxCost": 5000}
                ]
            }"#,
        ),
        parse(
            r#"{
                "title": "Range Quantity Match",
                "offers": [
                    {"quantities": [4], "markers": ["standard"], "enabled": [false], "score": [1.75], "minCost": 7300, "maxCost": 5000}
                ]
            }"#,
        ),
        parse(
            r#"{
                "title": "No Match",
                "offers": [
                    {"quantities": [1], "markers": ["standard"], "enabled": [false], "score": [5.0], "minCost": 9000, "maxCost": 12000}
                ]
            }"#,
        ),
    ];

    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let search_titles = |filter_by: &str| {
        let mut req_params = params(&[
            (&*("collection"), &*("inventory_nested_offers")),
            (&*("q"), &*("*")),
            (&*("filter_by"), &*(filter_by)),
            (&*("include_fields"), &*("title, offers")),
        ]);
        let mut embedded_params = json!({});
        let mut json_res = String::new();

        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(search_op.ok(), "{}", search_op.error());

        let mut titles: Vec<String> = vec![];
        if search_op.ok() {
            let mut result = parse(&json_res);
            for hit in result["hits"].iter() {
                titles.push_back(hit["document"]["title"].s());
            }
        }
        titles.sort();
        return titles;
    };

    assert_eq!(
        strs(&["Same Offer Numeric Match"]),
        search_titles("offers.{quantities:>=3 && minCost:<=7100 && maxCost:>=4000}")
    );
    assert_eq!(strs(&["String Marker Match"]), search_titles("offers.{markers:=priority && minCost:<=7500}"));
    assert_eq!(strs(&["String Marker Match"]), search_titles("offers.{enabled:true && minCost:<=7500}"));
    assert_eq!(strs(&["String Marker Match"]), search_titles("offers.{score:<1.5 && minCost:<=7500}"));
    assert_eq!(
        strs(&["Range Quantity Match"]),
        search_titles("offers.{quantities:[3..4] && minCost:<=7400 && maxCost:>=4900}")
    );
    assert_eq!(
        strs(&["Range Quantity Match", "Split Marker Match", "String Marker Match"]),
        search_titles("offers.{quantities:!=3 && minCost:<=7400}")
    );
    assert_eq!(
        strs(&["No Match", "Range Quantity Match", "Same Offer Numeric Match", "Split Offer Numeric Match"]),
        search_titles("offers.{markers:!=priority}")
    );
    assert_eq!(
        strs(&["No Match", "Split Marker Match", "String Marker Match"]),
        search_titles("offers.{quantities:![3..4]}")
    );
}

#[test]
fn MissingFilterSchemaValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // track_missing_values on non-optional field should fail
    let mut schema = parse(
        r#"{
        "name": "bad_coll",
        "fields": [
            {"name": "title", "type": "string", "track_missing_values": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!("The `track_missing_values` property can only be set on optional fields.", op.error());

    schema = parse(
        r#"{
        "name": "bad_coll_not_indexed",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "index": false, "track_missing_values": true}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!("The `track_missing_values` property can only be set on indexed optional fields.", op.error());

    // track_missing_values on optional field should succeed and appear in summary
    schema = parse(
        r#"{
        "name": "good_coll",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());

    let mut coll = op.get();
    let mut summary = coll.get_summary_json();
    let mut found = false;
    for f in summary["fields"].iter() {
        if f["name"] == "color" {
            assert!(f["track_missing_values"].b());
            found = true.clone();
        }
    }
    assert!(found);

    env.drop_collection("good_coll");
}

#[test]
fn MissingFilterBasic() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "Shirt", "color": "red", "points": 10}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "Hat", "points": 20}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "Pants", "color": "blue", "points": 30}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "3", "title": "Scarf", "points": 40}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "4", "title": "Shoes", "color": "green", "points": 50}"#).dump()).ok());

    // !_missing: docs with color
    let mut results =
        search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(3, results["found"].i());
    let mut expected_ids: Vec<String> = strs(&["4", "2", "0"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // _missing: docs without color
    results = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(2, results["found"].i());
    expected_ids = strs(&["3", "1"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    env.drop_collection("products");
}

#[test]
fn MissingFilterWithoutTrackMissingValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "Shirt", "color": "red", "points": 10}"#).dump()).ok());

    let mut search_op = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]);
    assert!(!search_op.ok());
    assert_eq!(
        "Missing filter can only be applied to optional fields with `track_missing_values` enabled in the schema.",
        search_op.error()
    );

    search_op = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0]);
    assert!(!search_op.ok());
    assert_eq!(
        "Missing filter can only be applied to optional fields with `track_missing_values` enabled in the schema.",
        search_op.error()
    );

    env.drop_collection("products");
}

#[test]
fn MissingFilterDoesNotHijackStringValuesContainingMissing() {
    let env = Env::new();
    let op = env.create_collection_json(parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true}
        ]
    }"#,
    ));
    assert!(op.ok());
    let coll = op.get();
    assert!(coll.add(r#"{"id": "0", "title": "pre_missing_post", "color": "red"}"#).ok());
    use ts_query::filter::{FilterNodeKind, NumComparator::Missing};
    let root = |q: &str| match coll.parse_filter_query(q).get().kind {
        FilterNodeKind::Filter(f) => f,
        other => panic!("not a field filter: {other:?}"),
    };
    let filter_op = coll.parse_filter_query("title: _missing");
    assert!(!filter_op.ok());
    assert_eq!(
        "Missing filter can only be applied to optional fields with `track_missing_values` enabled in the schema.",
        filter_op.error()
    );
    let f = root("color: _missing");
    assert_eq!(Missing, f.comparators[0]);
    assert!(!f.apply_not_equals);
    for q in ["title: pre_missing_post", "title: `_missing`", "title:=_missing", "title: _missing value"] {
        assert_ne!(Missing, root(q).comparators[0], "{q}");
    }
    env.drop_collection("products");
}

#[test]
fn MissingFilterCombinedWithOtherFilters() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "Shirt", "color": "red", "points": 10}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "Hat", "points": 20}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "Pants", "color": "blue", "points": 30}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "3", "title": "Scarf", "points": 5}"#).dump()).ok());

    // AND with numeric
    let mut results = search!(coll, "*", EMPTY, "color: !_missing && points: >15", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "color: _missing && points: >10", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // OR
    results = search!(coll, "*", EMPTY, "color: !_missing || points: >15", EMPTY, sort_fields, [0]).get();
    assert_eq!(3, results["found"].i());
    let mut expected_ids: Vec<String> = strs(&["2", "1", "0"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // text search + exists
    results = search!(coll, "s", ["title"], "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("products");
}

#[test]
fn MissingFilterMultipleOptionalFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "size", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "A", "color": "red", "size": "M", "points": 10}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "B", "color": "blue", "points": 20}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "C", "size": "L", "points": 30}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "3", "title": "D", "points": 40}"#).dump()).ok());

    // both exist
    let mut results = search!(coll, "*", EMPTY, "color: !_missing && size: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // color exists, size missing
    results = search!(coll, "*", EMPTY, "color: !_missing && size: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // both missing
    results = search!(coll, "*", EMPTY, "color: _missing && size: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    // either exists (OR)
    results = search!(coll, "*", EMPTY, "color: !_missing || size: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(3, results["found"].i());
    let mut expected_ids: Vec<String> = strs(&["2", "1", "0"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    env.drop_collection("products");
}

#[test]
fn MissingFilterNumericAndBoolFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "rating", "type": "float", "optional": true, "track_missing_values": true},
            {"name": "stock", "type": "int32", "optional": true, "track_missing_values": true},
            {"name": "in_stock", "type": "bool", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(
        coll.add(
            parse(r#"{"id": "0", "title": "A", "rating": 4.5, "stock": 100, "in_stock": true, "points": 10}"#).dump()
        )
        .ok()
    );
    assert!(
        coll.add(parse(r#"{"id": "1", "title": "B", "rating": 3.2, "in_stock": false, "points": 20}"#).dump()).ok()
    );
    assert!(coll.add(parse(r#"{"id": "2", "title": "C", "stock": 50, "points": 30}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "3", "title": "D", "points": 40}"#).dump()).ok());

    // float exists
    let mut results = search!(coll, "*", EMPTY, "rating: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    let mut expected_ids: Vec<String> = strs(&["1", "0"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // float not exists
    results = search!(coll, "*", EMPTY, "rating: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    expected_ids = strs(&["3", "2"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // int exists
    results = search!(coll, "*", EMPTY, "stock: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    expected_ids = strs(&["2", "0"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // bool exists: docs 0 and 1 (both true and false count)
    results = search!(coll, "*", EMPTY, "in_stock: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    expected_ids = strs(&["1", "0"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // bool not exists
    results = search!(coll, "*", EMPTY, "in_stock: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    expected_ids = strs(&["3", "2"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // cross-field: rating exists AND stock missing
    results = search!(coll, "*", EMPTY, "rating: !_missing && stock: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    env.drop_collection("products");
}

#[test]
fn MissingFilterAfterDeletion() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "Shirt", "color": "red", "points": 10}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "Hat", "points": 20}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "Pants", "color": "blue", "points": 30}"#).dump()).ok());

    let mut results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());

    // delete doc with color
    coll.remove("0");
    results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // delete doc without color
    coll.remove("1");
    results = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(0, results["found"].i());

    env.drop_collection("products");
}

#[test]
fn MissingFilterAfterUpdate() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "Shirt", "color": "red", "points": 10}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "Hat", "points": 20}"#).dump()).ok());

    let mut results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // upsert doc 1 with color
    assert!(
        coll.add_with(
            parse(r#"{"id": "1", "title": "Hat", "color": "green", "points": 20}"#).dump(),
            UPSERT,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );
    results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());

    results = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(0, results["found"].i());

    // upsert doc 2 without color
    assert!(
        coll.add_with(
            parse(r#"{"id": "2", "title": "Pants", "points": 30}"#).dump(),
            UPSERT,
            "",
            dirty_values::COERCE_OR_REJECT
        )
        .ok()
    );
    results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());

    results = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    env.drop_collection("products");
}

#[test]
fn MissingFilterMixedBatchUpdatePreservesUnchangedFieldState() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "Shirt", "color": "red", "points": 10}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "Hat", "color": "blue", "points": 20}"#).dump()).ok());

    let mut updates: Vec<String> = strs(&[r#"{"id": "0", "points": 15}"#, r#"{"id": "1", "color": "green"}"#]);
    let mut update_doc = json!({});
    let mut import_response = coll.add_many(&mut updates, &mut update_doc, vec![Arg::from((UPDATE).clone())]);
    assert!(import_response["success"].b());
    assert_eq!(2, import_response["num_imported"].i());

    let mut results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());

    results = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(0, results["found"].i());

    env.drop_collection("products");
}

#[test]
fn MissingFilterOnArrayFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "tags", "type": "string[]", "optional": true, "track_missing_values": true},
            {"name": "scores", "type": "int32[]", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(
        coll.add(
            parse(r#"{"id": "0", "title": "A", "tags": ["sport", "outdoor"], "scores": [10, 20], "points": 1}"#).dump()
        )
        .ok()
    );
    assert!(coll.add(parse(r#"{"id": "1", "title": "B", "tags": ["indoor"], "points": 2}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "C", "points": 3}"#).dump()).ok());

    let mut results = search!(coll, "*", EMPTY, "tags: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());

    results = search!(coll, "*", EMPTY, "scores: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "scores: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());

    env.drop_collection("products");
}

#[test]
fn MissingFilterRegexDynamicFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "extra_.*", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    // Index docs before and after concrete regex-matched fields are materialized.
    assert!(coll.add(parse(r#"{"id": "0", "title": "A", "points": 10}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "B", "extra_size": "L", "points": 20}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "C", "extra_color": "green", "points": 30}"#).dump()).ok());

    let mut results = search!(coll, "*", EMPTY, "extra_color: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    let mut expected_ids: Vec<String> = strs(&["1", "0"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    results = search!(coll, "*", EMPTY, "extra_color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "extra_size: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    expected_ids = strs(&["2", "0"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    results = search!(coll, "*", EMPTY, "extra_size: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    env.drop_collection("products");
}

#[test]
fn MissingFilterFallbackField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": ".*", "type": "string*", "track_missing_values": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "A", "color": "red"}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "B"}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "C", "size": "L"}"#).dump()).ok());

    let mut results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    let mut expected_ids: Vec<String> = strs(&["2", "1"]);
    for i in 0..results["hits"].size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    env.drop_collection("products");
}

#[test]
fn MissingFilterSchemaAlter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    assert!(coll.add(parse(r#"{"id": "0", "title": "A", "points": 10}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "1", "title": "B", "points": 20}"#).dump()).ok());
    assert!(coll.add(parse(r#"{"id": "2", "title": "C", "color": "green", "points": 30}"#).dump()).ok());

    // add optional field with track_missing_values
    let mut alter_payload = parse(
        r#"{
        "fields": [
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true}
        ]
    }"#,
    );
    assert!(coll.alter(&mut alter_payload).ok());

    // docs 0 and 1 should be missing; doc 2 had color and gets re-indexed during alter
    let mut results = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());
    results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // add new doc with color
    assert!(coll.add(parse(r#"{"id": "3", "title": "D", "color": "red", "points": 40}"#).dump()).ok());
    results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]).get();
    assert_eq!(2, results["found"].i());

    // drop the field
    alter_payload = parse(r#"{"fields": [{"name": "color", "drop": true}]}"#);
    assert!(coll.alter(&mut alter_payload).ok());

    // filter on dropped field should fail
    let mut search_op = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0]);
    assert!(!search_op.ok());

    env.drop_collection("products");
}

#[test]
fn MissingFilterLargerDataset() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    for i in 0..100 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Product ", (i).to_string()));
        doc["points"] = json!(i);
        if i % 2 == 0 {
            doc["color"] = json!(format!("{}{}", "color_", (i).to_string()));
        }
        assert!(coll.add(doc.dump()).ok());
    }

    let mut results = search!(coll, "*", EMPTY, "color: !_missing", EMPTY, sort_fields, [0], 200).get();
    assert_eq!(50, results["found"].i());

    results = search!(coll, "*", EMPTY, "color: _missing", EMPTY, sort_fields, [0], 200).get();
    assert_eq!(50, results["found"].i());

    results = search!(coll, "*", EMPTY, "color: !_missing && points: >=50", EMPTY, sort_fields, [0], 200).get();
    assert_eq!(25, results["found"].i());

    env.drop_collection("products");
}

#[test]
fn MissingFilterLazyEvaluation() {
    let env = Env::new();
    let op = env.create_collection_json(parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true}
        ]
    }"#,
    ));
    assert!(op.ok());
    let coll = op.get();
    for i in 0..6 {
        let mut doc = json!({"id": i.to_string(), "title": format!("Product {i}")});
        if [0, 1, 5].contains(&i) {
            doc["color"] = json!(format!("color_{i}"));
        }
        assert!(coll.add(doc.dump()).ok());
    }
    assert_eq!(strs(&["0", "1", "5"]), coll.filter_ids("color: !_missing"));
    assert_eq!(strs(&["2", "3", "4"]), coll.filter_ids("color: _missing"));
    env.drop_collection("products");
}

#[test]
fn MissingFilterLazyEvaluationSearchHits() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut expected_ids = std::collections::BTreeSet::<String>::new();
    for i in 0..30 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(format!("{}{}", "Product ", (i).to_string()));
        if i < 25 {
            doc["color"] = json!(format!("{}{}", "color_", (i).to_string()));
            expected_ids.insert((i).to_string());
        }
        assert!(coll.add(doc.dump()).ok());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("products")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("title")),
        (&*("filter_by"), &*("color: !_missing")),
        (&*("enable_lazy_filter"), &*("true")),
        (&*("per_page"), &*("30")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(25, res_obj["found"].i());
    assert_eq!(25 as usize, res_obj["hits"].size());

    let mut actual_ids = std::collections::BTreeSet::<String>::new();
    for hit in res_obj["hits"].iter() {
        actual_ids.insert(hit["document"]["id"].s());
    }
    assert_eq!(expected_ids, actual_ids);

    env.drop_collection("products");
}

#[test]
fn SelectiveAndDoesNotMaterializeWideSide() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
                "name": "and_probe",
                "fields": [
                    {"name": "nid", "type": "string"},
                    {"name": "state", "type": "string"},
                    {"name": "points", "type": "int32"}
                ]
            }"#,
    );

    let mut coll = env.create_collection_json(schema.clone()).get();

    // 25 documents match `nid:=sel`, 900 match `state:=active`, and 23 match both: the ids that are a multiple of
    // 40 and below 900. The wide side is 36x the narrow one, which clears AND_PROBE_RATIO.
    for i in 0..1000 {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["nid"] = json!((if i % 40 == 0 { "sel" } else { "other" }));
        doc["state"] = json!((if i < 900 { "active" } else { "inactive" }));
        doc["points"] = json!(i);
        assert!(coll.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "ASC")];

    let mut results = search!(coll, "*", EMPTY, "nid:=sel", EMPTY, sort_fields, [0], 50, 1, FREQUENCY, [true]).get();
    assert_eq!(25, results["found"].i());

    results = search!(coll, "*", EMPTY, "state:=active", EMPTY, sort_fields, [0], 50, 1, FREQUENCY, [true]).get();
    assert_eq!(900, results["found"].i());

    let mut expected_ids: Vec<String> = vec![];
    for i in (0..900).step_by(40) {
        expected_ids.push_back((i).to_string());
    }
    assert_eq!(23 as usize, expected_ids.size());

    // Either operand order returns the same documents, in the same order, and reports no cutoff.
    for filter_by in ["nid:=sel && state:=active", "state:=active && nid:=sel"].iter() {
        results = search!(coll, "*", EMPTY, filter_by, EMPTY, sort_fields, [0], 50, 1, FREQUENCY, [true]).get();

        assert_eq!(expected_ids.size() as i64, results["found"].i());
        assert_eq!(expected_ids.size(), results["hits"].size());
        assert!(!results["search_cutoff"].b());

        for i in 0..expected_ids.size() {
            assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
        }
    }

    // The same shape with a query term rather than a wildcard.
    results = search!(coll, "sel", ["nid"], "state:=active", EMPTY, sort_fields, [0], 50, 1, FREQUENCY, [true]).get();
    assert_eq!(expected_ids.size() as i64, results["found"].i());
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    env.drop_collection("and_probe");
}
