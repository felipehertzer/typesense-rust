//! v31 `test/collection_sorting_test.cpp`, ported (see `src/lib.rs`).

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
fn SortingOrder() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, false),
        field!("points", field_types::INT32, false),
        field!("cast", field_types::STRING_ARRAY, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_mul_fields.add(&json_line);
    }

    query_fields = strs(&["title"]);
    let mut facets: Vec<String> = vec![];
    sort_fields = vec![sort_by("points", "ASC")];
    let mut results =
        search!(coll_mul_fields, "the", query_fields, "", facets, sort_fields, [0], 15, 1, FREQUENCY, [false]).get();
    assert_eq!(10 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["17", "13", "10", "4", "0", "1", "8", "6", "16", "11"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // limiting results to just 5, "ASC" keyword must be case insensitive
    sort_fields = vec![sort_by("points", "asc")];
    results =
        search!(coll_mul_fields, "the", query_fields, "", facets, sort_fields, [0], 5, 1, FREQUENCY, [false]).get();
    assert_eq!(5 as usize, results["hits"].size());

    ids = strs(&["17", "13", "10", "4", "0"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // desc

    sort_fields = vec![sort_by("points", "dEsc")];
    results =
        search!(coll_mul_fields, "the", query_fields, "", facets, sort_fields, [0], 15, 1, FREQUENCY, [false]).get();
    assert_eq!(10 as usize, results["hits"].size());

    ids = strs(&["11", "16", "6", "8", "1", "0", "10", "4", "13", "17"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // With empty list of sort_by fields:
    // should be ordered desc on the default sorting field, since the match score will be the same for all records.
    sort_fields = vec![];
    results =
        search!(coll_mul_fields, "of", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(5 as usize, results["hits"].size());

    ids = strs(&["11", "12", "5", "4", "17"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    env.drop_collection("coll_mul_fields");
}

#[test]
fn DefaultSortingFieldValidations() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // Default sorting field must be a  numerical field
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("age", field_types::INT32, false),
        field!("in_stock", field_types::BOOL, false),
        field!("average", field_types::INT32, false),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC"), sort_by("average", "DESC")];

    let mut collection_op = env.create_collection("sample_collection", 4, &fields, "name");
    assert!(!collection_op.ok());
    assert_eq!("Default sorting field `name` is not a sortable type.", collection_op.error());
    env.drop_collection("sample_collection");

    // Default sorting field must exist as a field in schema

    sort_fields = vec![sort_by("age", "DESC"), sort_by("average", "DESC")];
    collection_op = env.create_collection("sample_collection", 4, &fields, "NOT-DEFINED");
    assert!(!collection_op.ok());
    assert_eq!(
        "Default sorting field is defined as `NOT-DEFINED` but is not found in the schema.",
        collection_op.error()
    );
    env.drop_collection("sample_collection");

    // must be able to use boolean field as default sorting field
    collection_op = env.create_collection("sample_collection", 4, &fields, "in_stock");
    assert!(collection_op.ok(), "{}", collection_op.error());
    let mut coll = collection_op.get();
    let mut doc = json!({});
    doc["name"] = json!("Example");
    doc["tags"] = json!(json!(["example"]));
    doc["age"] = json!(100);
    doc["in_stock"] = json!(true);
    doc["average"] = json!(45);

    assert!(coll.add(doc.dump()).ok());
}

#[test]
fn NoDefaultSortingField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/documents.jsonl");
    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 4, &fields, "").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll1.add(&json_line);
    }

    // without a default sorting field, matches should be sorted by (text_match, seq_id)
    let mut results = search!(coll1, "rocket", ["title"], "", EMPTY, EMPTY, [1], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(4, results["found"].i());
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!(24, results["out_of"]);

    let mut ids: Vec<String> = strs(&["16", "15", "7", "0"]);

    for i in 0..results["hits"].size() {
        assert_eq!(ids[i], results["hits"][i]["document"]["id"].s());
    }

    // try removing a document and doing wildcard (tests the seq_id array used for wildcard searches)
    let mut remove_op = coll1.remove("0");
    assert!(remove_op.ok(), "{}", remove_op.error());

    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [1], 30, 1, FREQUENCY, [false]).get();

    assert_eq!(23, results["found"].i());
    assert_eq!(23 as usize, results["hits"].size());
    assert_eq!(23, results["out_of"]);

    for i in ((1)..=(23)).rev() {
        let mut doc_id = (if i == 4 { "foo".to_string() } else { (i).to_string() }).to_string();
        assert_eq!(doc_id, results["hits"][23 - i]["document"]["id"].s());
    }
}

#[test]
fn FrequencyOrderedTokensWithoutDefaultSortingField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // when no default sorting field is provided, tokens must be ordered on frequency

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();

    // since only top 4 tokens are fetched for prefixes, the "enyzme" should not show up in the results
    let mut tokens: Vec<String> = strs(&[
        "enter", "elephant", "enamel", "ercot", "enyzme", "energy", "epoch", "epyc", "express", "everest", "end",
    ]);

    for i in 0..tokens.size() {
        let mut num_repeat = tokens.size() - i;

        let mut title = (tokens[i]).to_string();

        for j in 0..num_repeat {
            let mut doc = json!({});
            doc["title"] = json!(title);
            doc["points"] = json!(num_repeat);
            coll1.add(doc.dump());
        }
    }

    // max candidates as default 4
    let mut results = search!(coll1, "e", ["title"], "", EMPTY, EMPTY, [0], 100, 1, NOT_SET, [true]).get();

    // [11 + 10 + 9 + 8] + 7 + 6 + 5 + 4 + 3 + 2
    assert_eq!(38, results["found"].i());

    // we have to ensure that no result contains the word "end" since it occurs least number of times
    let mut found_end = false;
    for res in results["hits"].items().iter() {
        if res.value()["document"]["title"] == "enyzme" {
            found_end = true.clone();
        }
    }

    // 2 candidates
    results = search!(
        coll1,
        "e",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        100,
        1,
        NOT_SET,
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
        2
    )
    .get();

    // [11 + 10] + 9 + 8 + 7 + 6 + 5 + 4 + 3 + 2
    assert_eq!(21, results["found"].i());

    assert!(!found_end);
}

#[test]
fn TokenOrderingOnFloatValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::FLOAT, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut tokens: Vec<String> = strs(&[
        "enter", "elephant", "enamel", "ercot", "enyzme", "energy", "epoch", "epyc", "express", "everest", "end",
    ]);

    for i in 0..tokens.size() {
        let mut title = (tokens[i]).to_string();
        let mut fpoint = (0.01 * (i as f64));
        let mut doc = json!({});
        doc["title"] = json!(title);
        doc["points"] = json!(fpoint);
        coll1.add(doc.dump());
    }

    let mut results = search!(coll1, "e", ["title"], "", EMPTY, EMPTY, [0], 3, 1, MAX_SCORE, [true]).get();
    assert_eq!("10", results["hits"][0]["document"]["id"].s());
    assert_eq!("9", results["hits"][1]["document"]["id"].s());
    assert_eq!("8", results["hits"][2]["document"]["id"].s());
}

#[test]
fn Int64AsDefaultSortingField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, false),
        field!("points", field_types::INT64, false),
        field!("cast", field_types::STRING_ARRAY, false),
    ];

    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();

    let mut doc_str1 =
        "{\"title\": \"foo\", \"starring\": \"bar\", \"points\": 343234324234233234, \"cast\": [\"baz\"] }";
    let add_op = coll_mul_fields.add(&doc_str1);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc_str2 =
        "{\"title\": \"foo\", \"starring\": \"bar\", \"points\": 343234324234233232, \"cast\": [\"baz\"] }";
    let mut doc_str3 =
        "{\"title\": \"foo\", \"starring\": \"bar\", \"points\": 343234324234233235, \"cast\": [\"baz\"] }";
    let mut doc_str4 =
        "{\"title\": \"foo\", \"starring\": \"bar\", \"points\": 343234324234233231, \"cast\": [\"baz\"] }";

    coll_mul_fields.add(&doc_str2);
    coll_mul_fields.add(&doc_str3);
    coll_mul_fields.add(&doc_str4);

    query_fields = strs(&["title"]);
    let mut facets: Vec<String> = vec![];
    sort_fields = vec![sort_by("points", "ASC")];
    let mut results =
        search!(coll_mul_fields, "foo", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["3", "1", "0", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // DESC
    sort_fields = vec![sort_by("points", "desc")];
    results =
        search!(coll_mul_fields, "foo", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["2", "0", "1", "3"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }
}

#[test]
fn SortOnFloatFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/float_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("score", field_types::FLOAT, false),
        field!("average", field_types::FLOAT, false),
    ];

    let mut sort_fields_desc: Vec<SortBy> = vec![sort_by("score", "DESC"), sort_by("average", "DESC")];

    let coll_float_fields = env.create_collection("coll_float_fields", 4, &fields, "score").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_float_fields.add(&json_line);
    }

    query_fields = strs(&["title"]);
    let mut facets: Vec<String> = vec![];
    let mut results = search!(
        coll_float_fields,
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
    assert_eq!(7 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["2", "0", "3", "1", "5", "4", "6"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    let mut sort_fields_asc: Vec<SortBy> = vec![sort_by("score", "ASC"), sort_by("average", "ASC")];
    results =
        search!(coll_float_fields, "Jeremy", query_fields, "", facets, sort_fields_asc, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(7 as usize, results["hits"].size());

    ids = strs(&["6", "4", "5", "1", "3", "0", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // second field by desc

    let mut sort_fields_asc_desc: Vec<SortBy> = vec![sort_by("score", "ASC"), sort_by("average", "DESC")];
    results = search!(
        coll_float_fields,
        "Jeremy",
        query_fields,
        "",
        facets,
        sort_fields_asc_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(7 as usize, results["hits"].size());

    ids = strs(&["5", "4", "6", "1", "3", "0", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    env.drop_collection("coll_float_fields");
}

#[test]
fn ThreeSortFieldsLimit() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("points", field_types::INT32, false),
        field!("average", field_types::INT32, false),
        field!("min", field_types::INT32, false),
        field!("max", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc1 = json!({});

    doc1["id"] = json!("100");
    doc1["title"] = json!("The quick brown fox");
    doc1["points"] = json!(25);
    doc1["average"] = json!(25);
    doc1["min"] = json!(25);
    doc1["max"] = json!(25);

    coll1.add(doc1.dump());

    let mut sort_fields_desc: Vec<SortBy> =
        vec![sort_by("points", "DESC"), sort_by("average", "DESC"), sort_by("max", "DESC"), sort_by("min", "DESC")];

    query_fields = strs(&["title"]);
    let mut res_op = search!(coll1, "the", query_fields, "", EMPTY, sort_fields_desc, [0], 10, 1, FREQUENCY, [false]);

    assert!(!res_op.ok());
    assert_eq!("Only upto 3 sort_by fields can be specified.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn ThreeSortFieldsTextMatchLast() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("popularity", field_types::INT32, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Coby Grant", "100"]),   // text_match: 33684577
        strs(&["Coby Prant", "84642"]), // text_match: 129377
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][0]);
        doc["popularity"] = json!((records[i][1]).parse::<i64>().unwrap());
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> =
        vec![sort_by("popularity", "DESC"), sort_by("points", "DESC"), sort_by(sort_field_const::text_match, "DESC")];

    let mut res = search!(
        coll1,
        "grant",
        ["title", "artist"],
        "",
        EMPTY,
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

    assert_eq!(2, res["found"].i());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());
    assert_eq!("0", res["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SingleFieldTextMatchScoreDefault() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // when queried with a single field, _text_match score should be used implicitly as the second sorting field

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![strs(&["Alppha Beta"]), strs(&["Alpha Beta"]), strs(&["Alphas Beta"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(100);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "alpha",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        5,
        "",
        10
    )
    .get();

    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn NegativeInt64Value() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT64, false)];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc1 = json!({});

    doc1["id"] = json!("100");
    doc1["title"] = json!("The quick brown fox");
    doc1["points"] = json!(-2678400);

    coll1.add(doc1.dump());

    let mut sort_fields_desc: Vec<SortBy> = vec![sort_by("points", "DESC")];

    query_fields = strs(&["title"]);
    let mut res = search!(
        coll1,
        "*",
        query_fields,
        "points:>=1577836800",
        EMPTY,
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();

    assert_eq!(0, res["found"].i());

    env.drop_collection("coll1");
}

#[test]
fn GeoPointSorting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Palais Garnier", "48.872576479306765, 2.332291112241466"]),
        strs(&["Sacre Coeur", "48.888286721920934, 2.342340862419206"]),
        strs(&["Arc de Triomphe", "48.87538726829884, 2.296113163780903"]),
        strs(&["Place de la Concorde", "48.86536119187326, 2.321850747347093"]),
        strs(&["Louvre Musuem", "48.86065813197502, 2.3381285349616725"]),
        strs(&["Les Invalides", "48.856648379569904, 2.3118555692631357"]),
        strs(&["Eiffel Tower", "48.85821022164442, 2.294239067890161"]),
        strs(&["Notre-Dame de Paris", "48.852455825574495, 2.35071182406452"]),
        strs(&["Musee Grevin", "48.872370541246816, 2.3431536410008906"]),
        strs(&["Pantheon", "48.84620987789056, 2.345152755563131"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        let mut lat_lng: Vec<String> = vec![];
        lat_lng.extend(split(&records[i][1], ", "));

        let mut lat = (lat_lng[0]).parse::<f64>().unwrap();
        let mut lng = (lat_lng[1]).parse::<f64>().unwrap();

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["loc"] = json!(json!([lat, lng]));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    // pick a large radius covering all points, with a point close to Pantheon
    let mut geo_sort_fields: Vec<SortBy> = vec![sort_by("loc(48.84442912268208, 2.3490714964332353)", "ASC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (48.84442912268208, 2.3490714964332353, 20km)",
        EMPTY,
        geo_sort_fields,
        [0],
        10,
        1,
        FREQUENCY
    )
    .get();

    assert_eq!(10, results["found"].i());

    let mut expected_ids: Vec<String> = strs(&["9", "7", "4", "5", "3", "8", "0", "6", "1", "2"]);

    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    assert_eq!(348, results["hits"][0]["geo_distance_meters"]["loc"].i());
    assert_eq!(900, results["hits"][1]["geo_distance_meters"]["loc"].i());
    assert_eq!(1973, results["hits"][2]["geo_distance_meters"]["loc"].i());

    // desc, without filter
    geo_sort_fields = vec![sort_by("loc(48.84442912268208, 2.3490714964332353)", "DESC")];

    results = search!(coll1, "*", EMPTY, "", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY).get();

    assert_eq!(10, results["found"].i());

    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[expected_ids.size() - 1 - i], results["hits"][i]["document"]["id"].s());
    }

    // with bad sort field formats
    let mut bad_geo_sort_fields: Vec<SortBy> = vec![sort_by("loc(,2.3490714964332353)", "ASC")];

    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, bad_geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `loc`", res_op.error());

    bad_geo_sort_fields = vec![sort_by("loc(x, y)", "ASC")];

    res_op = search!(coll1, "*", EMPTY, "", EMPTY, bad_geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `loc`", res_op.error());

    bad_geo_sort_fields = vec![sort_by("loc(", "ASC")];

    res_op = search!(coll1, "*", EMPTY, "", EMPTY, bad_geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `loc(` in the schema for sorting.", res_op.error());

    bad_geo_sort_fields = vec![sort_by("loc)", "ASC")];

    res_op = search!(coll1, "*", EMPTY, "", EMPTY, bad_geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `loc)` in the schema for sorting.", res_op.error());

    bad_geo_sort_fields = vec![sort_by("l()", "ASC")];

    res_op = search!(coll1, "*", EMPTY, "", EMPTY, bad_geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `l` in the schema for sorting.", res_op.error());

    // should not allow creation of collection with geo field as default_sorting_field
    let mut schema = parse(
        r#"{
        "name": "coll_geo",
        "fields": [
          {"name": "title", "type": "string"},
          {"name": "location", "type": "geopoint" }
        ],
        "default_sorting_field": "location"
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!("Default sorting field cannot be of type geopoint.", op.error());

    schema = parse(
        r#"{
        "name": "coll_geo",
        "fields": [
          {"name": "title", "type": "string"},
          {"name": "location", "type": "geopoint[]" }
        ],
        "default_sorting_field": "location"
    }"#,
    );

    op = env.create_collection_json(schema.clone());
    assert!(!op.ok());
    assert_eq!("Default sorting field cannot be of type geopoint.", op.error());

    env.drop_collection("coll1");
    env.drop_collection("coll_geo");
}

#[test]
fn GeoPointSortingWithExcludeRadius() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Tibetan Colony", "32.24678, 77.19239"]),
        strs(&["Civil Hospital", "32.23959, 77.18763"]),
        strs(&["Johnson Lodge", "32.24751, 77.18814"]),
        strs(&["Lion King Rock", "32.24493, 77.17038"]),
        strs(&["Jai Durga Handloom", "32.25749, 77.17583"]),
        strs(&["Panduropa", "32.26059, 77.21798"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        let mut lat_lng: Vec<String> = vec![];
        lat_lng.extend(split(&records[i][1], ", "));

        let mut lat = (lat_lng[0]).parse::<f64>().unwrap();
        let mut lng = (lat_lng[1]).parse::<f64>().unwrap();

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["loc"] = json!(json!([lat, lng]));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut geo_sort_fields: Vec<SortBy> =
        vec![sort_by("loc(32.24348, 77.1893, exclude_radius: 1km)", "ASC"), sort_by("points", "DESC")];

    let mut results =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY)
            .get();

    assert_eq!(6, results["found"].i());

    let mut expected_ids: Vec<String> = strs(&["2", "1", "0", "3", "4", "5"]);

    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // without exclusion filter

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893)", "ASC"), sort_by("points", "DESC")];

    results =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY)
            .get();

    assert_eq!(6, results["found"].i());

    expected_ids = strs(&["1", "2", "0", "3", "4", "5"]);

    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, precision: 2mi)", "ASC")];
    let mut res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);
    assert!(res_op.ok(), "{}", res_op.error());

    // bad vertex -- Edge 0 is degenerate (duplicate vertex)
    geo_sort_fields = vec![sort_by("loc(28.7040592, 77.10249019999999)", "ASC")];
    res_op = search!(
        coll1,
        "*",
        EMPTY,
        "loc: (28.7040592, 77.10249019999999, 28.7040592, 77.10249019999999, 28.7040592, 77.10249019999999, 28.7040592, 77.10249019999999)",
        EMPTY,
        geo_sort_fields,
        [0],
        10,
        1,
        FREQUENCY
    );
    assert!(!res_op.ok());
    assert_eq!("Polygon is invalid: Edge 0 is degenerate (duplicate vertex)", res_op.error());

    // badly formatted exclusion filter

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, exclude_radius 1 km)", "ASC")];
    res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `loc`", res_op.error());

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, exclude_radius: 1 meter)", "ASC")];
    res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Sort field's parameter unit must be either `km` or `mi`.", res_op.error());

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, exclude_radius: -10 km)", "ASC")];
    res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Sort field's parameter must be a positive number.", res_op.error());

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, exclude_radius: 10 km 20 mi)", "ASC")];
    res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `loc`", res_op.error());

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, exclude_radius: 1k)", "ASC")];
    res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);
    assert!(!res_op.ok());
    assert_eq!("Sort field's parameter unit must be either `km` or `mi`.", res_op.error());

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, exclude_radius: 5)", "ASC")];
    res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);
    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `loc`", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn GeoPointSortingWithPrecision() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Tibetan Colony", "32.24678, 77.19239"]),
        strs(&["Civil Hospital", "32.23959, 77.18763"]),
        strs(&["Johnson Lodge", "32.24751, 77.18814"]),
        strs(&["Lion King Rock", "32.24493, 77.17038"]),
        strs(&["Jai Durga Handloom", "32.25749, 77.17583"]),
        strs(&["Panduropa", "32.26059, 77.21798"]),
        strs(&["Police Station", "32.23743, 77.18639"]),
        strs(&["Panduropa Post", "32.26263, 77.2196"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        let mut lat_lng: Vec<String> = vec![];
        lat_lng.extend(split(&records[i][1], ", "));

        let mut lat = (lat_lng[0]).parse::<f64>().unwrap();
        let mut lng = (lat_lng[1]).parse::<f64>().unwrap();

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["loc"] = json!(json!([lat, lng]));
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut geo_sort_fields: Vec<SortBy> =
        vec![sort_by("loc(32.24348, 77.1893, precision: 0.9 km)", "ASC"), sort_by("points", "DESC")];

    let mut results =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY)
            .get();

    assert_eq!(8, results["found"].i());

    let mut expected_ids: Vec<String> = strs(&["6", "2", "1", "0", "3", "4", "7", "5"]);
    let mut geo_distance_meters: Vec<f64> = vec![726.0, 461.0, 460.0, 467.0, 1786.0, 2007.0, 3556.0, 3299.0];

    for i in 0..expected_ids.size() {
        let mut hit = results["hits"][i].clone();
        assert_eq!(expected_ids[i], hit["document"]["id"]);
        assert_float_eq(&geo_distance_meters[i], &hit["geo_distance_meters"]["loc"]);
    }

    // badly formatted precision

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, precision 1 km)", "ASC")];
    let mut res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `loc`", res_op.error());

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, precision: 1 meter)", "ASC")];
    res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Sort field's parameter unit must be either `km` or `mi`.", res_op.error());

    geo_sort_fields = vec![sort_by("loc(32.24348, 77.1893, precision: -10 km)", "ASC")];
    res_op =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY);

    assert!(!res_op.ok());
    assert_eq!("Sort field's parameter must be a positive number.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn GeoPointAsOptionalField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT, false, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Tibetan Colony", "32.24678, 77.19239"]),
        strs(&["Civil Hospital", "32.23959, 77.18763"]),
        strs(&["Johnson Lodge", "32.24751, 77.18814"]),
        strs(&["Lion King Rock", "32.24493, 77.17038"]),
        strs(&["Jai Durga Handloom", "32.25749, 77.17583"]),
        strs(&["Panduropa", "32.26059, 77.21798"]),
        strs(&["Police Station", "32.23743, 77.18639"]),
        strs(&["Panduropa Post", "32.26263, 77.2196"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        let mut lat_lng: Vec<String> = vec![];
        lat_lng.extend(split(&records[i][1], ", "));

        let mut lat = (lat_lng[0]).parse::<f64>().unwrap();
        let mut lng = (lat_lng[1]).parse::<f64>().unwrap();

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);

        if i != 2 {
            doc["loc"] = json!(json!([lat, lng]));
        }

        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut geo_sort_fields: Vec<SortBy> =
        vec![sort_by("loc(32.24348, 77.1893, precision: 0.9 km)", "ASC"), sort_by("points", "DESC")];

    let mut results =
        search!(coll1, "*", EMPTY, "loc: (32.24348, 77.1893, 20 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY)
            .get();

    assert_eq!(7, results["found"].i());
    env.drop_collection("coll1");
}

#[test]
fn GeoPointArraySorting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("loc", field_types::GEOPOINT_ARRAY, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<Vec<&str>>> = vec![
        vec![vec!["Alpha Inc", "Ennore", "13.22112, 80.30511"], vec!["Alpha Inc", "Velachery", "12.98973, 80.23095"]],
        vec![vec!["Veera Inc", "Thiruvallur", "13.12752, 79.90136"]],
        vec![
            vec!["B1 Inc", "Bengaluru", "12.98246, 77.5847"],
            vec!["B1 Inc", "Hosur", "12.74147, 77.82915"],
            vec!["B1 Inc", "Vellore", "12.91866, 79.13075"],
        ],
        vec![vec!["M Inc", "Nashik", "20.11282, 73.79458"], vec!["M Inc", "Pune", "18.56309, 73.855"]],
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0][0]);
        doc["points"] = json!(i);

        let mut lat_lngs: Vec<Vec<f64>> = vec![];
        for k in 0..records[i].size() {
            let mut lat_lng_str: Vec<String> = vec![];
            lat_lng_str.extend(split(&records[i][k][2], ", "));

            let mut lat_lng: Vec<f64> =
                vec![(lat_lng_str[0]).parse::<f64>().unwrap(), (lat_lng_str[1]).parse::<f64>().unwrap()];

            lat_lngs.push_back(lat_lng);
        }

        doc["loc"] = json!(lat_lngs);
        let mut add_op = coll1.add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut geo_sort_fields: Vec<SortBy> = vec![sort_by("loc(13.12631, 80.20252)", "ASC"), sort_by("points", "DESC")];

    // pick a location close to Chennai
    let mut results =
        search!(coll1, "*", EMPTY, "loc: (13.12631, 80.20252, 100 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY)
            .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // pick a large radius covering all points

    geo_sort_fields = vec![sort_by("loc(13.03388, 79.25868)", "ASC"), sort_by("points", "DESC")];

    results =
        search!(coll1, "*", EMPTY, "loc: (13.03388, 79.25868, 1000 km)", EMPTY, geo_sort_fields, [0], 10, 1, FREQUENCY)
            .get();

    assert_eq!(4, results["found"].i());

    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("0", results["hits"][2]["document"]["id"].s());
    assert_eq!("3", results["hits"][3]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SortByTitle() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", true),
        field!("artist", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let mut create_op = env.create_collection("coll1", 2, &fields, "title");
    assert!(create_op.ok(), "{}", create_op.error());
    let coll1 = create_op.get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["aaa", "ABCD"]),
        strs(&["a", "ABCD"]),
        strs(&["abcd", "ABCD"]),
        strs(&["abdde", "ABCD"]),
        strs(&["b", "ABCD"]),
        strs(&["bab", "ABCD"]),
        strs(&["baa", "ABCD"]),
        strs(&["bcma", "ABCD"]),
        strs(&["cdma", "ABCD"]),
        strs(&["cc", "ABCD"]),
        strs(&["c", "ABCD"]),
        strs(&["cxya", "ABCD"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("title", "ASC")];

    let mut expected_order: Vec<String> =
        strs(&["a", "aaa", "abcd", "abdde", "b", "baa", "bab", "bcma", "c", "cc", "cdma", "cxya"]);

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 20, 1, FREQUENCY, [true], 10).get();

    assert_eq!(12, results["found"].i());

    for i in 0..results["hits"].size() {
        assert_eq!(expected_order[i], results["hits"][i]["document"]["title"].s());
    }

    // descending order
    sort_fields = vec![sort_by("title", "DESC")];

    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 20, 1, FREQUENCY, [true], 10).get();

    assert_eq!(12, results["found"].i());

    for i in 0..results["hits"].size() {
        assert_eq!(expected_order[expected_order.size() - i - 1], results["hits"][i]["document"]["title"].s());
    }

    // when querying for a string field with sort disabled
    sort_fields = vec![sort_by("artist", "DESC")];

    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 20, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `artist` in the schema for sorting.", res_op.error());

    // don't allow non-sort string field to be used as default sorting field

    fields = vec![
        field!("title", field_types::STRING, false, false, true, "", false),
        field!("artist", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let mut create_op = env.create_collection("coll2", 2, &fields, "title");
    assert!(!create_op.ok());
    assert_eq!("Default sorting field `title` is not a sortable type.", create_op.error());

    env.drop_collection("coll1");
}

#[test]
fn SortByIntegerAndString() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", true),
        field!("points", field_types::INT32, false),
    ];

    let mut create_op = env.create_collection("coll1", 2, &fields, "title");
    assert!(create_op.ok(), "{}", create_op.error());
    let coll1 = create_op.get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["abdde", "2"]),
        strs(&["b", "2"]),
        strs(&["b", "1"]),
        strs(&["a", "1"]),
        strs(&["c", "1"]),
        strs(&["dd", "4"]),
        strs(&["bab", "3"]),
        strs(&["baa", "3"]),
        strs(&["bcma", "3"]),
        strs(&["cdma", "3"]),
        strs(&["c", "5"]),
        strs(&["x", "6"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!((records[i][1]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "ASC"), sort_by("title", "ASC")];

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 20, 1, FREQUENCY, [true], 10).get();

    assert_eq!("a", results["hits"][0]["document"]["title"].s());
    assert_eq!("b", results["hits"][1]["document"]["title"].s());
    assert_eq!("c", results["hits"][2]["document"]["title"].s());
    assert_eq!("abdde", results["hits"][3]["document"]["title"].s());
    assert_eq!("b", results["hits"][4]["document"]["title"].s());
    assert_eq!("baa", results["hits"][5]["document"]["title"].s());

    sort_fields = vec![sort_by("_text_match", "DESC"), sort_by("points", "ASC"), sort_by("title", "ASC")];

    results = search!(coll1, "b", ["title"], "", EMPTY, sort_fields, [0], 20, 1, FREQUENCY, [true], 10).get();

    assert_eq!("b", results["hits"][0]["document"]["title"].s());
    assert_eq!("b", results["hits"][1]["document"]["title"].s());
    assert_eq!("baa", results["hits"][2]["document"]["title"].s());
    assert_eq!("bab", results["hits"][3]["document"]["title"].s());
    assert_eq!("bcma", results["hits"][4]["document"]["title"].s());

    env.drop_collection("coll1");
}

#[test]
fn SortByStringEmptyValuesConfigFirstField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", true),
        field!("points1", field_types::INT32, false),
        field!("points2", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points1").get();

    let mut tokens: Vec<String> = strs(&["alpha", "beta", "", "gamma"]);

    for i in 0..tokens.size() {
        let mut title = (tokens[i]).to_string();
        let mut doc = json!({});
        doc["title"] = json!(title);
        doc["points1"] = json!(100);
        doc["points2"] = json!(100);
        coll1.add(doc.dump());
    }

    // ascending
    let mut sort_fields: Vec<SortBy> = vec![sort_by("title(missing_values: first)", "ASC")];
    let mut results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields = vec![sort_by("title(missing_values: last)", "ASC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // descending
    sort_fields = vec![sort_by("title(missing_values: first)", "DESC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields = vec![sort_by("title(missing_values: last)", "DESC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // without explicit arg, missing values will be deemed as having largest value (same as SQL)
    sort_fields = vec![sort_by("title", "asc")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    sort_fields = vec![sort_by("title", "desc")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // natural order
    sort_fields = vec![sort_by("title(missing_values: normal)", "asc")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    sort_fields = vec![sort_by("title(missing_values: normal)", "desc")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // bad syntax
    sort_fields = vec![sort_by("title(foo: bar)", "desc")];
    let mut res_op = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]);
    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `title`", res_op.error());

    sort_fields = vec![sort_by("title(missing_values: bar)", "desc")];
    res_op = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]);
    assert!(!res_op.ok());
    assert_eq!("Bad syntax for sorting field `title`", res_op.error());
}

#[test]
fn SortByStringEmptyValuesConfigSecondField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", true),
        field!("points1", field_types::INT32, false),
        field!("points2", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points1").get();

    let mut tokens: Vec<String> = strs(&["alpha", "beta", "", "gamma"]);

    for i in 0..tokens.size() {
        let mut title = (tokens[i]).to_string();
        let mut doc = json!({});
        doc["title"] = json!(title);
        doc["points1"] = json!(100);
        doc["points2"] = json!(100);
        coll1.add(doc.dump());
    }

    // ascending
    let mut sort_fields: Vec<SortBy> = vec![sort_by("points1", "ASC"), sort_by("title(missing_values: first)", "ASC")];
    let mut results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields = vec![sort_by("points1", "ASC"), sort_by("title(missing_values: last)", "ASC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // descending
    sort_fields = vec![sort_by("points1", "ASC"), sort_by("title(missing_values: first)", "DESC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields = vec![sort_by("points1", "ASC"), sort_by("title(missing_values: last)", "DESC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // without explicit arg, missing values will be deemed as having largest value (same as SQL)
    sort_fields = vec![sort_by("points1", "ASC"), sort_by("title", "ASC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    sort_fields = vec![sort_by("points1", "ASC"), sort_by("title", "DESC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
}

#[test]
fn SortByStringEmptyValuesConfigThirdField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", true),
        field!("points1", field_types::INT32, false),
        field!("points2", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points1").get();

    let mut tokens: Vec<String> = strs(&["alpha", "beta", "", "gamma"]);

    for i in 0..tokens.size() {
        let mut title = (tokens[i]).to_string();
        let mut doc = json!({});
        doc["title"] = json!(title);
        doc["points1"] = json!(100);
        doc["points2"] = json!(100);
        coll1.add(doc.dump());
    }

    // ascending
    let mut sort_fields: Vec<SortBy> =
        vec![sort_by("points1", "ASC"), sort_by("points2", "ASC"), sort_by("title(missing_values: first)", "ASC")];
    let mut results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields =
        vec![sort_by("points1", "ASC"), sort_by("points2", "ASC"), sort_by("title(missing_values: last)", "ASC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // descending
    sort_fields =
        vec![sort_by("points1", "ASC"), sort_by("points2", "ASC"), sort_by("title(missing_values: first)", "DESC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    sort_fields =
        vec![sort_by("points1", "ASC"), sort_by("points2", "ASC"), sort_by("title(missing_values: last)", "DESC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    // without explicit arg, missing values will be deemed as having largest value (same as SQL)
    sort_fields = vec![sort_by("points1", "ASC"), sort_by("points2", "ASC"), sort_by("title", "ASC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][3]["document"]["id"].s());

    sort_fields = vec![sort_by("points1", "ASC"), sort_by("points2", "ASC"), sort_by("title", "DESC")];
    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [0], 10, 1, MAX_SCORE, [true]).get();
    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
}

#[test]
fn SortByStringAccentedChars() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", true),
        field!("artist", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let mut create_op = env.create_collection("coll1", 2, &fields, "title");
    assert!(create_op.ok(), "{}", create_op.error());
    let coll1 = create_op.get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["The unbearable lightness of being", "ABCD"]),
        strs(&["A brief history of time", "ABCD"]),
        strs(&["Über den Wolken", "ABCD"]),
        strs(&["Ändere deine Coding Gewohnheiten", "ABCD"]),
        strs(&["Zodiac", "ABCD"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("title", "ASC")];

    let mut expected_order: Vec<String> = strs(&[
        "A brief history of time",
        "Ändere deine Coding Gewohnheiten",
        "The unbearable lightness of being",
        "Über den Wolken",
        "Zodiac",
    ]);

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 20, 1, FREQUENCY, [true], 10).get();

    assert_eq!(5, results["found"].i());

    for i in 0..results["hits"].size() {
        assert_eq!(expected_order[i], results["hits"][i]["document"]["title"].s());
    }

    // descending order
    sort_fields = vec![sort_by("title", "DESC")];

    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 20, 1, FREQUENCY, [true], 10).get();

    assert_eq!(5, results["found"].i());

    for i in 0..results["hits"].size() {
        assert_eq!(expected_order[expected_order.size() - i - 1], results["hits"][i]["document"]["title"].s());
    }
}

#[test]
fn TextMatchBucketRanking() {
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
    doc1["title"] = json!("Mark Antony");
    doc1["description"] = json!("Counsellor");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Marks Spencer");
    doc2["description"] = json!("Sales Expert");
    doc2["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    sort_fields = vec![sort_by("_text_match(buckets: 10)", "DESC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    )
    .get();

    // when there are more buckets than results, no bucketing will happen
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // bucketing by 1 makes the text match score the same
    sort_fields = vec![sort_by("_text_match(buckets: 1)", "DESC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    let mut score1 = (results["hits"][0]["text_match_info"]["score"].s()).parse::<u64>().unwrap();
    let mut score2 = (results["hits"][1]["text_match_info"]["score"].s()).parse::<u64>().unwrap();
    assert!(score1 < score2);

    // bucketing by 0 produces original text match
    sort_fields = vec![sort_by("_text_match(buckets: 0)", "DESC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // don't allow bad parameter name
    sort_fields[0] = sort_by("_text_match(foobar: 0)", "DESC");

    let mut res_op = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    );

    assert!(!res_op.ok());
    assert_eq!("Invalid sorting parameter passed for _text_match.", res_op.error());

    // handle bad syntax
    sort_fields[0] = sort_by("_text_match(foobar:", "DESC");
    res_op = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    );
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `_text_match(foobar:` in the schema for sorting.", res_op.error());

    // handle bad value
    sort_fields[0] = sort_by("_text_match(buckets: x)", "DESC");
    res_op = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    );
    assert!(!res_op.ok());
    assert_eq!("Invalid value passed for _text_match `buckets` or `bucket_size` configuration.", res_op.error());

    // handle negative value
    sort_fields[0] = sort_by("_text_match(buckets: -1)", "DESC");
    res_op = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    );
    assert!(!res_op.ok());
    assert_eq!("Invalid value passed for _text_match `buckets` or `bucket_size` configuration.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn TextMatchMoreDocsThanBuckets() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Mark Antony"]), strs(&["Marks Spencer"]), strs(&["Marking Rhine"]), strs(&["Markolm Spane"])];

    for i in 0..records.size() {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!(i);
        assert!(coll1.add(doc.dump()).ok());
    }

    sort_fields = vec![sort_by("_text_match(buckets: 2)", "DESC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [1],
        1000,
        true
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("1", results["hits"][3]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn BucketingWithGroupByNoDuplicates() {
    let env = Env::new();
    let mut sort_fields: Vec<SortBy> = vec![];
    // non-deterministic sorting after bucketing causes the same group to appear on different pages across different requests
    let fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("group_key", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];
    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    // More than 250 unique groups, so bucketing (first DEFAULT_TOPSTER_SIZE = 250 results) spans pages.
    let num_groups = 500;
    let docs_per_group = 2;
    for group_idx in 0..num_groups {
        let group_key = format!("GROUP_{group_idx}");
        for doc_idx in 0..docs_per_group {
            let doc_id = group_idx * docs_per_group + doc_idx;
            let doc = json!({"id": doc_id.to_string(), "title": format!("Test Document {group_idx} Item {doc_idx}"),
                             "group_key": group_key, "points": 100});
            assert!(coll1.add(doc.dump()).ok());
        }
    }
    sort_fields = vec![sort_by("_text_match(buckets: 20)", "DESC"), sort_by("points", "DESC")];
    let per_page = 30;
    let group_limit = 10;
    let num_test_iterations = 10;
    // `static` in the C++ test: kept across iterations.
    let mut expected_group_to_page: std::collections::BTreeMap<String, usize> = Default::default();
    for iteration in 0..num_test_iterations {
        let mut group_to_pages: std::collections::BTreeMap<String, Vec<usize>> = Default::default();
        for page in 1..=20 {
            let results = search!(
                coll1,
                "test",
                ["title"],
                "",
                EMPTY,
                sort_fields,
                [0],
                per_page,
                page,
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
                ["group_key"],
                group_limit,
                "<mark>",
                "</mark>",
                EMPTY,
                1000,
                true
            )
            .get();
            if !results.contains("grouped_hits") || results["grouped_hits"].size() == 0 {
                break;
            }
            for group_hit in results["grouped_hits"].iter() {
                if !group_hit.contains("group_key") || group_hit["group_key"].size() == 0 {
                    continue;
                }
                group_to_pages.entry(group_hit["group_key"][0].s()).or_default().push(page);
            }
        }
        for (group_key, pages) in &group_to_pages {
            assert_eq!(
                1,
                pages.len(),
                "Group key '{group_key}' appears on multiple pages {pages:?} in iteration {iteration}"
            );
        }
        if iteration == 0 {
            for (group_key, pages) in &group_to_pages {
                expected_group_to_page.insert(group_key.clone(), pages[0]);
            }
        } else {
            for (group_key, pages) in &group_to_pages {
                if let Some(expected_page) = expected_group_to_page.get(group_key) {
                    assert_eq!(
                        *expected_page, pages[0],
                        "Group key '{group_key}' appears on different pages across requests"
                    );
                }
            }
        }
    }
    env.drop_collection("coll1");
}

#[test]
fn RepeatingTokenRanking() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Mong Mong");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Mong Spencer");
    doc2["points"] = json!(200);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["title"] = json!("Mong Mong Spencer");
    doc3["points"] = json!(300);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["title"] = json!("Spencer Mong Mong");
    doc4["points"] = json!(400);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());

    sort_fields = vec![sort_by("_text_match", "DESC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "mong mong",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    )
    .get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("3", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("1", results["hits"][3]["document"]["id"].s());

    assert_eq!(1157451471583709209i64, results["hits"][0]["text_match"].i());
    assert_eq!(1157451471575320601i64, results["hits"][1]["text_match"].i());
    assert_eq!(1157451471575320601i64, results["hits"][2]["text_match"].i());
    assert_eq!(1157451471575320601i64, results["hits"][3]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn SortingDoesNotHaveTextMatchComponent() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // text_match_score field should not be present in response
    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Test Title");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    sort_fields = vec![sort_by("points", "DESC"), sort_by("points", "DESC"), sort_by("points", "DESC")];

    let mut results = search!(coll1, "test", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(0, results["hits"][0].count("text_match"));

    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(0, results["hits"][0].count("text_match"));

    env.drop_collection("coll1");
}

#[test]
fn IntegerFloatAndBoolShouldDefaultSortTrue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string", "infix": true },
              {"name": "points", "type": "int32" },
              {"name": "timestamp", "type": "int64" },
              {"name": "max", "type": "float" },
              {"name": "is_valid", "type": "bool" }
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Right on");
    doc1["points"] = json!(100);
    doc1["timestamp"] = json!(7273272372732i64);
    doc1["max"] = json!(97.6);
    doc1["is_valid"] = json!(true);

    assert!(coll1.add(doc1.dump()).ok());

    let mut res_op =
        search!(coll1, "*", ["title"], "", EMPTY, [sort_by("points", "DESC")], [2], 10, 1, FREQUENCY, [true], 10);
    assert!(res_op.ok(), "{}", res_op.error());

    res_op =
        search!(coll1, "*", ["title"], "", EMPTY, [sort_by("timestamp", "DESC")], [2], 10, 1, FREQUENCY, [true], 10);
    assert!(res_op.ok(), "{}", res_op.error());

    res_op = search!(coll1, "*", ["title"], "", EMPTY, [sort_by("max", "DESC")], [2], 10, 1, FREQUENCY, [true], 10);
    assert!(res_op.ok(), "{}", res_op.error());

    res_op =
        search!(coll1, "*", ["title"], "", EMPTY, [sort_by("is_valid", "DESC")], [2], 10, 1, FREQUENCY, [true], 10);
    assert!(res_op.ok(), "{}", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn DisallowSortingOnNonIndexedIntegerField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string" },
              {"name": "points", "type": "int32", "index": false, "optional": true }
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Right on");
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut res_op =
        search!(coll1, "*", ["title"], "", EMPTY, [sort_by("points", "DESC")], [2], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `points` in the schema for sorting.", res_op.error());

    res_op = search!(
        coll1,
        "*",
        ["title"],
        "",
        EMPTY,
        [sort_by("points(missing_values: first)", "DESC")],
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10
    );
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `points` in the schema for sorting.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn WildcardSearchSequenceIdSort() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "category", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["category"] = json!("Shoes");

    for i in 0..30 {
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_seq_id", "DESC")];

    let mut res = search!(coll1, "*", ["category"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(10 as usize, res["hits"].size());
    assert_eq!(30, res["found"].i());
}

#[test]
fn DefaultSortingFieldStringNotIndexed() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "category", "type": "string", "sort": true, "index": false}
        ],
        "default_sorting_field": "category"
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["category"] = json!("Shoes");
    assert!(coll1.add(doc.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![];

    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0);
    assert!(!res_op.ok());
    assert_eq!(
        "Default sorting field not found in the schema or it has been marked as a non-indexed field.",
        res_op.error()
    );
}

#[test]
fn SortingFieldNotIndexed() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "category", "type": "int32", "sort": true, "index": false}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["category"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("category", "DESC")];

    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 0);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `category` in the schema for sorting.", res_op.error());
}

#[test]
fn OptionalFilteringViaSortingWildcard() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string" },
              {"name": "brand", "type": "string", "infix": true },
              {"name": "points", "type": "int32" }
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll1 = env.create_collection_json(schema.clone()).get();

    for i in 0..5 {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        doc["brand"] = json!((if i == 0 || i == 3 { "Nike" } else { "Adidas" }));
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by_eval(&["brand:nike"], &[1], "DESC"), sort_by("points", "DESC")];

    let mut results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(5 as usize, results["hits"].size());
    let mut expected_ids: Vec<String> = strs(&["3", "0", "4", "2", "1"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // compound query
    sort_fields = vec![sort_by_eval(&["brand:nike && points:0"], &[1], "DESC"), sort_by("points", "DESC")];

    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(5 as usize, results["hits"].size());

    expected_ids = strs(&["0", "4", "3", "2", "1"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    sort_fields = vec![sort_by_eval(&["brand:nike", "points:1"], &[2, 1], "DESC"), sort_by("points", "DESC")];

    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(5 as usize, results["hits"].size());

    expected_ids = strs(&["3", "0", "1", "4", "2"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // when no results are found for eval query
    sort_fields = vec![sort_by_eval(&["brand:foobar"], &[1], "DESC"), sort_by("points", "DESC")];

    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(5 as usize, results["hits"].size());
    expected_ids = strs(&["4", "3", "2", "1", "0"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    let mut doc = parse(
        r#"
        {
            "title": "title5",
            "brand": "puma",
            "points": 5
        }
    "#,
    );
    assert!(coll1.add(doc.dump()).ok());

    sort_fields = vec![sort_by_eval(&["brand:nike", "brand:adidas"], &[3, 2], "DESC"), sort_by("points", "DESC")];

    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(6 as usize, results["hits"].size());

    expected_ids = strs(&["3", "0", "4", "2", "1", "5"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // Score associated with the first match is assigned to the document.
    sort_fields =
        vec![sort_by_eval(&["brand:nike", "brand:adidas", "points: 1"], &[3, 2, 5], "DESC"), sort_by("points", "DESC")];

    results = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(6 as usize, results["hits"].size());

    expected_ids = strs(&["3", "0", "4", "2", "1", "5"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // bad syntax for eval query
    sort_fields = vec![sort_by_eval(&["brandnike || points:0"], &[1], "DESC"), sort_by("points", "DESC")];

    let mut res_op = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Error parsing eval expression in sort_by clause.", res_op.error());

    // when eval condition is empty
    let mut req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("title")),
        (&*("sort_by"), &*("_eval():desc")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("The eval expression in sort_by is empty.", search_op.error());

    // when no eval query has invalid field name.
    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("brand")),
        (&*("sort_by"), &*("_eval(foo:puma):desc, _text_match:desc")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Error parsing eval expression in sort_by clause.", search_op.error());

    // when no eval query has invalid field name but validate_field_names is false.
    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("brand")),
        (&*("sort_by"), &*("_eval(foo:puma):desc, _text_match:desc")),
        (&*("validate_field_names"), &*("false")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);

    assert_eq!(6 as usize, results["hits"].size());
    expected_ids = strs(&["5", "4", "3", "2", "1", "0"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // more bad syntax!
    sort_fields = vec![sort_by(")", "DESC"), sort_by("points", "DESC")];

    res_op = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `)` in the schema for sorting.", res_op.error());

    // don't allow multiple sorting eval expressions
    sort_fields = vec![
        sort_by_eval(&["brand: nike || points:0"], &[1], "DESC"),
        sort_by_eval(&["brand: nike || points:0"], &[1], "DESC"),
    ];

    res_op = search!(coll1, "*", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Only one sorting eval expression is allowed.", res_op.error());

    env.drop_collection("coll1");

    schema = parse(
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
        parse(
            r#"{
                "product_id": "product_d",
                "product_name": "hair oil",
                "product_description": "Revitalize your hair with our nourishing hair oil – nature's secret to lustrous, healthy locks.",
                "rating": "1",
                "stocks": {
                    "26": {
                        "rec": false
                    }
                }
            }"#,
        ),
    ];

    env.set_model_dir(test_models_dir());

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    req_params = params(&[
        (&*("collection"), &*("Products")),
        (&*("q"), &*("*")),
        (&*("sort_by"), &*("_eval([(stocks.26.rec:true):3, (stocks.26.rec:false):2]):desc")),
        (&*("include_fields"), &*("product_id, product_name, stocks")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(4, res_obj["found"].i());
    assert_eq!(4 as usize, res_obj["hits"].size());

    assert_eq!("product_a", res_obj["hits"][0]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][0]["document"].count("stocks"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["stocks"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["stocks"].count("26"));
    assert_eq!(1 as usize, res_obj["hits"][0]["document"]["stocks"]["26"].size());
    assert_eq!(1, res_obj["hits"][0]["document"]["stocks"]["26"].count("rec"));
    assert!(res_obj["hits"][0]["document"]["stocks"]["26"]["rec"].b());

    assert_eq!("product_d", res_obj["hits"][1]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][1]["document"].count("stocks"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["stocks"].size());
    assert_eq!(1, res_obj["hits"][1]["document"]["stocks"].count("26"));
    assert_eq!(1 as usize, res_obj["hits"][1]["document"]["stocks"]["26"].size());
    assert_eq!(1, res_obj["hits"][1]["document"]["stocks"]["26"].count("rec"));
    assert!(!res_obj["hits"][1]["document"]["stocks"]["26"]["rec"].b());

    assert_eq!("product_b", res_obj["hits"][2]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][2]["document"].count("stocks"));
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["stocks"].size());
    assert_eq!(1, res_obj["hits"][2]["document"]["stocks"].count("26"));
    assert_eq!(1 as usize, res_obj["hits"][2]["document"]["stocks"]["26"].size());
    assert_eq!(1, res_obj["hits"][2]["document"]["stocks"]["26"].count("rec"));
    assert!(!res_obj["hits"][2]["document"]["stocks"]["26"]["rec"].b());

    assert_eq!("product_c", res_obj["hits"][3]["document"]["product_id"]);
    assert_eq!(1, res_obj["hits"][3]["document"].count("stocks"));
    assert_eq!(0 as usize, res_obj["hits"][3]["document"]["stocks"].size());
}

#[test]
fn OptionalFilteringViaSortingSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string" },
              {"name": "brand", "type": "string", "infix": true },
              {"name": "points", "type": "int32" }
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll1 = env.create_collection_json(schema.clone()).get();

    for i in 0..5 {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(i);

        doc["brand"] = json!((if i == 0 || i == 3 { "Nike" } else { "Adidas" }));
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by_eval(&["brand:nike"], &[1], "DESC"), sort_by("points", "DESC")];

    let mut results =
        search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(5 as usize, results["hits"].size());
    let mut expected_ids: Vec<String> = strs(&["3", "0", "4", "2", "1"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // compound query
    sort_fields = vec![sort_by_eval(&["brand:nike && points:0"], &[1], "DESC"), sort_by("points", "DESC")];

    results = search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(5 as usize, results["hits"].size());

    let mut req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("title")),
        (&*("query_by"), &*("title")),
        (&*("sort_by"), &*("_eval(brand:[nike, adidas] && points:0):desc, points:DESC")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);
    assert_eq!(5 as usize, results["hits"].size());

    expected_ids = strs(&["0", "4", "3", "2", "1"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // when no results are found for eval query
    sort_fields = vec![sort_by_eval(&["brand:foobar"], &[1], "DESC"), sort_by("points", "DESC")];

    results = search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(5 as usize, results["hits"].size());
    expected_ids = strs(&["4", "3", "2", "1", "0"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    let mut doc = parse(
        r#"
        {
            "title": "title5",
            "brand": "puma",
            "points": 5
        }
    "#,
    );
    assert!(coll1.add(doc.dump()).ok());

    req_params = params(&[
        (&*("collection"), &*("coll1")),
        (&*("q"), &*("a")),
        (&*("query_by"), &*("brand")),
        (&*("sort_by"), &*("_eval(brand:puma):desc, _text_match:desc")),
        (&*("infix"), &*("always")),
    ]);

    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);

    assert_eq!(4 as usize, results["hits"].size()); // 3 Adidas 1 Puma documents
    // Because of `_eval`, Puma document will be on top even when having a lower text match score than Adidas documents.
    expected_ids = strs(&["5", "4", "2", "1"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // bad syntax for eval query
    sort_fields = vec![sort_by_eval(&["brandnike || points:0"], &[1], "DESC"), sort_by("points", "DESC")];

    let mut res_op = search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Error parsing eval expression in sort_by clause.", res_op.error());

    // more bad syntax!
    sort_fields = vec![sort_by(")", "DESC"), sort_by("points", "DESC")];

    res_op = search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `)` in the schema for sorting.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn DisallowIdAsDefaultSortingField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "default_sorting_field": "id",
            "fields": [
              {"name": "id", "type": "string" }
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll_op = env.create_collection_json(schema.clone());
    assert!(!coll_op.ok());
    assert_eq!("Invalid `default_sorting_field` value: cannot be `id`.", coll_op.error());
}

#[test]
fn OptionalFilteringViaSortingSecondThirdParams() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string" },
              {"name": "brand", "type": "string" },
              {"name": "points", "type": "int32" },
              {"name": "val", "type": "int32" }
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll1 = env.create_collection_json(schema.clone()).get();

    for i in 0..5 {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["val"] = json!(0);
        doc["points"] = json!(i);
        doc["brand"] = json!((if i == 0 || i == 3 { "Nike" } else { "Adidas" }));
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> =
        vec![sort_by("val", "DESC"), sort_by_eval(&["brand:nike"], &[1], "DESC"), sort_by("points", "DESC")];

    let mut results =
        search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(5 as usize, results["hits"].size());
    let mut expected_ids: Vec<String> = strs(&["3", "0", "4", "2", "1"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    // eval expression as 3rd sorting argument
    sort_fields = vec![sort_by("val", "DESC"), sort_by("val", "DESC"), sort_by_eval(&["brand:nike"], &[1], "DESC")];

    results = search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(5 as usize, results["hits"].size());
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    sort_fields = vec![
        sort_by("val", "DESC"),
        sort_by_eval(&["brand:adidas", "brand:nike"], &[2, 1], "DESC"),
        sort_by("points", "DESC"),
    ];
    expected_ids = strs(&["4", "2", "1", "3", "0"]);

    results = search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(5 as usize, results["hits"].size());
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }

    sort_fields = vec![
        sort_by("val", "DESC"),
        sort_by("val", "DESC"),
        sort_by_eval(&["brand:adidas", "brand:nike"], &[2, 1], "DESC"),
    ];

    results = search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(5 as usize, results["hits"].size());
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }
}

#[test]
fn AscendingVectorDistance() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string" },
              {"name": "points", "type": "float[]", "num_dim": 2}
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut points: Vec<Vec<f64>> =
        vec![vec![3.0, 4.0], vec![9.0, 21.0], vec![8.0, 15.0], vec![1.0, 1.0], vec![5.0, 7.0]];

    for i in 0..points.size() {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(points[i]);
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_vector_distance", "asc")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "points:([8.0, 15.0])"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    let mut expected_ids: Vec<String> = strs(&["2", "1", "4", "0", "3"]);
    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }
}

#[test]
fn DescendingVectorDistance() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string" },
              {"name": "points", "type": "float[]", "num_dim": 2}
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut points: Vec<Vec<f64>> =
        vec![vec![3.0, 4.0], vec![9.0, 21.0], vec![8.0, 15.0], vec![1.0, 1.0], vec![5.0, 7.0]];

    for i in 0..points.size() {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(points[i]);
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_vector_distance", "DESC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "points:([8.0, 15.0])"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    let mut expected_ids: Vec<String> = strs(&["3", "0", "4", "1", "2"]);

    for i in 0..expected_ids.size() {
        assert_eq!(expected_ids[i], results["hits"][i]["document"]["id"].s());
    }
}

#[test]
fn InvalidVectorDistanceSorting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "title", "type": "string" },
              {"name": "points", "type": "float[]", "num_dim": 2}
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut points: Vec<Vec<f64>> =
        vec![vec![1.0, 1.0], vec![2.0, 2.0], vec![3.0, 3.0], vec![4.0, 4.0], vec![5.0, 5.0]];

    for i in 0..points.size() {
        let mut doc = json!({});
        doc["title"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(points[i]);
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_vector_distance", "desc")];

    let mut results = search!(coll1, "title", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY, [true], 10);

    assert!(!results.ok());

    assert_eq!(
        "sort_by vector_distance is only supported for vector queries, semantic search and hybrid search.",
        results.error()
    );
}

#[test]
fn TestSortByVectorQuery() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_schema = (r#"
        {
            "name": "coll1",
            "fields": [
              {"name": "name", "type": "string" },
              {"name": "points", "type": "float[]", "num_dim": 2}
            ]
        }
    "#)
    .to_string();

    let mut schema = parse(&coll_schema);
    let mut create_coll = env.create_collection_json(schema.clone());
    assert!(create_coll.ok(), "{}", create_coll.error());

    let mut coll = create_coll.get();

    let mut points: Vec<Vec<f64>> = vec![vec![7.0, 8.0], vec![8.0, 15.0], vec![5.0, 12.0]];

    for i in 0..points.size() {
        let mut doc = json!({});
        doc["name"] = json!(format!("{}{}", "Title ", (i).to_string()));
        doc["points"] = json!(points[i]);
        assert!(coll.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![];

    let mut results = search!(
        coll,
        "title",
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
        true,
        ""
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"]);
    assert_eq!("1", results["hits"][1]["document"]["id"]);
    assert_eq!("0", results["hits"][2]["document"]["id"]);

    sort_fields = vec![sort_by("_vector_query(points:([5.0, 5.0]))", "asc")];

    results = search!(
        coll,
        "title",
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
        true,
        ""
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"]);
    assert_eq!("1", results["hits"][1]["document"]["id"]);
    assert_eq!("2", results["hits"][2]["document"]["id"]);

    sort_fields = vec![sort_by("_vector_query(points:([5.0, 5.0]))", "desc")];

    results = search!(
        coll,
        "title",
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
        true,
        ""
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"]);
    assert_eq!("1", results["hits"][1]["document"]["id"]);
    assert_eq!("0", results["hits"][2]["document"]["id"]);
}

#[test]
fn TestVectorQueryQsSorting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
        "name": "test",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}}
        ]
    }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut collection_create_op = env.create_collection_json(schema_json.clone());

    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut coll = collection_create_op.get();

    let mut add_op = coll.add(
        parse(
            r#"{
        "name": "buttercup"
    }"#,
        )
        .dump(),
    );
    assert!(add_op.ok(), "{}", add_op.error());

    add_op = coll.add(
        parse(
            r#"{
        "name": "butter"
    }"#,
        )
        .dump(),
    );
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(
        coll,
        "butter",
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
        true,
        ""
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"]);
    assert_eq!("0", results["hits"][1]["document"]["id"]);

    sort_fields = vec![sort_by("_vector_query(embedding:([], queries: [powerpuff girls, cartoon]))", "asc")];

    results = search!(
        coll,
        "butter",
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
        true,
        ""
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"]);
    assert_eq!("1", results["hits"][1]["document"]["id"]);
}

#[test]
fn TestVectorQueryDistanceThresholdSorting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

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
                        "model_name": "ts/e5-small"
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

    let mut products: Vec<String> = strs(&["Mobile Phone", "Cell Phone", "Telephone"]);
    let mut doc = json!({});
    for product in products.iter() {
        doc["product_name"] = json!(product);
        assert!(coll.add(doc.dump()).ok());
    }

    // when eval condition is empty
    let mut req_params = params(&[
        (&*("collection"), &*("products")),
        (&*("q"), &*("phone")),
        (&*("query_by"), &*("product_name")),
        (&*("sort_by"), &*("_text_match:desc,_vector_query(embedding:([],distance_threshold:0.3)):asc")),
        (&*("exclude_fields"), &*("embedding")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);

    let mut res = parse(&json_res);

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!("Mobile Phone", res["hits"][0]["document"]["product_name"]);
    assert_eq!(0.07853113859891891, res["hits"][0]["vector_distance"].f());
    assert_eq!("Cell Phone", res["hits"][1]["document"]["product_name"]);
    assert_near(0.08472149819135666, res["hits"][1]["vector_distance"].f(), 1e-6);
}

#[test]
fn TestSortByRandomOrder() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
            "name": "digital_products",
            "fields":[
            {
                "name": "product_name","type": "string"
            }]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema_json.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();

    let mut products: Vec<String> =
        strs(&["Samsung Smartphone", "Vivo SmartPhone", "Oneplus Smartphone", "Pixel Smartphone", "Moto Smartphone"]);
    let mut doc = json!({});
    for product in products.iter() {
        doc["product_name"] = json!(product);
        assert!(coll.add(doc.dump()).ok());
    }

    sort_fields = vec![sort_by("_rand(5)", "asc")];

    let mut results = search!(coll, "smartphone", ["product_name"], "", EMPTY, sort_fields, [0]).get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"]);
    assert_eq!("4", results["hits"][1]["document"]["id"]);
    assert_eq!("0", results["hits"][2]["document"]["id"]);
    assert_eq!("3", results["hits"][3]["document"]["id"]);
    assert_eq!("2", results["hits"][4]["document"]["id"]);

    sort_fields = vec![sort_by("_rand(8)", "asc")];

    results = search!(coll, "smartphone", ["product_name"], "", EMPTY, sort_fields, [0]).get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"]);
    assert_eq!("3", results["hits"][1]["document"]["id"]);
    assert_eq!("4", results["hits"][2]["document"]["id"]);
    assert_eq!("0", results["hits"][3]["document"]["id"]);
    assert_eq!("2", results["hits"][4]["document"]["id"]);

    //without seed value it takes current time as seed
    sort_fields = vec![sort_by("_rand()", "asc")];

    results = search!(coll, "smartphone", ["product_name"], "", EMPTY, sort_fields, [0]).get();
    assert_eq!(5 as usize, results["hits"].size());

    sort_fields = vec![sort_by("_rand", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]).get();
    assert_eq!(5 as usize, results["hits"].size());

    //should work with other sort params as tie breaker for first param
    sort_fields = vec![sort_by("_text_match", "desc"), sort_by("_rand(5)", "asc")];
    results = search!(coll, "smartphone", ["product_name"], "", EMPTY, sort_fields, [0]).get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"]);
    assert_eq!("4", results["hits"][1]["document"]["id"]);
    assert_eq!("0", results["hits"][2]["document"]["id"]);
    assert_eq!("3", results["hits"][3]["document"]["id"]);
    assert_eq!("2", results["hits"][4]["document"]["id"]);

    sort_fields = vec![sort_by("_text_match", "desc"), sort_by("_rand(8)", "asc")];
    results = search!(coll, "smartphone", ["product_name"], "", EMPTY, sort_fields, [0]).get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"]);
    assert_eq!("3", results["hits"][1]["document"]["id"]);
    assert_eq!("4", results["hits"][2]["document"]["id"]);
    assert_eq!("0", results["hits"][3]["document"]["id"]);
    assert_eq!("2", results["hits"][4]["document"]["id"]);

    //negative seed value is not allowed
    sort_fields = vec![sort_by("_rand(-1)", "asc")];

    let mut results_op = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("Only positive integer seed value is allowed.", results_op.error());

    sort_fields = vec![sort_by("_rand(sadkjkj)", "asc")];

    results_op = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("Only positive integer seed value is allowed.", results_op.error());

    //typos
    sort_fields = vec![sort_by("rand()", "asc")];

    results_op = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("Could not find a field named `rand` in the schema for sorting.", results_op.error());

    sort_fields = vec![sort_by("_random()", "asc")];

    results_op = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("Could not find a field named `_random` in the schema for sorting.", results_op.error());
}

#[test]
fn DiffFunctionSort() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
            "name": "products",
            "fields":[
            {
                "name": "name","type": "string",
                "name": "timestamp","type": "int64"
            }]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema_json.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();

    let mut products: Vec<String> =
        strs(&["Samsung Smartphone", "Vivo SmartPhone", "Oneplus Smartphone", "Pixel Smartphone", "Moto Smartphone"]);
    let mut doc = json!({});
    for i in 0..products.size() {
        doc["name"] = json!(products[i]);
        doc["timestamp"] = json!(1728383250i64 + (i as i64) * 1000);
        assert!(coll.add(doc.dump()).ok());
    }

    //put 1728383250 + 3000 as base value
    sort_fields = vec![sort_by("timestamp(origin: 1728386250, func: diff)", "asc")];

    let mut results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]).get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"]);
    assert_eq!(1728386250, results["hits"][0]["document"]["timestamp"].i());
    assert_eq!("4", results["hits"][1]["document"]["id"]);
    assert_eq!(1728387250, results["hits"][1]["document"]["timestamp"].i());
    assert_eq!("2", results["hits"][2]["document"]["id"]);
    assert_eq!(1728385250, results["hits"][2]["document"]["timestamp"].i());
    assert_eq!("1", results["hits"][3]["document"]["id"]);
    assert_eq!(1728384250, results["hits"][3]["document"]["timestamp"].i());
    assert_eq!("0", results["hits"][4]["document"]["id"]);
    assert_eq!(1728383250, results["hits"][4]["document"]["timestamp"].i());

    //desc sort
    sort_fields = vec![sort_by("timestamp(func:diff, origin: 1728386250)", "desc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]).get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"]);
    assert_eq!(1728383250, results["hits"][0]["document"]["timestamp"].i());
    assert_eq!("1", results["hits"][1]["document"]["id"]);
    assert_eq!(1728384250, results["hits"][1]["document"]["timestamp"].i());
    assert_eq!("4", results["hits"][2]["document"]["id"]);
    assert_eq!(1728387250, results["hits"][2]["document"]["timestamp"].i());
    assert_eq!("2", results["hits"][3]["document"]["id"]);
    assert_eq!(1728385250, results["hits"][3]["document"]["timestamp"].i());
    assert_eq!("3", results["hits"][4]["document"]["id"]);
    assert_eq!(1728386250, results["hits"][4]["document"]["timestamp"].i());
}

#[test]
fn DecayFunctionsValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
            "name": "products",
            "fields":[
            {
                "name": "name","type": "string",
                "name": "timestamp","type": "int64"
            }]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema_json.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();

    let mut products: Vec<String> =
        strs(&["Samsung Smartphone", "Vivo SmartPhone", "Oneplus Smartphone", "Pixel Smartphone", "Moto Smartphone"]);
    let mut doc = json!({});
    for i in 0..products.size() {
        doc["name"] = json!(products[i]);
        doc["timestamp"] = json!(1728383250i64 + (i as i64) * 1000);
        assert!(coll.add(doc.dump()).ok());
    }

    //non integer scale value
    sort_fields = vec![sort_by("timestamp(origin: 1728386250, scale: 100.4, func: linear)", "asc")];

    let mut results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("sort_by: scale param should be non-zero integer.", results.error());

    //non integer origin value
    sort_fields = vec![sort_by("timestamp(origin: 1728386250.5, scale: 100, func: linear)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("sort_by: origin param should be integer.", results.error());

    //non integer offset value
    sort_fields = vec![sort_by("timestamp(origin: 1728386250, scale: 100, func: linear, offset: -2.5)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("sort_by: offset param should be integer.", results.error());

    //0 scale value
    sort_fields = vec![sort_by("timestamp(origin: 1728386250, scale: 0, func: linear, offset: -2)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("sort_by: scale param should be non-zero integer.", results.error());

    //missing scale param
    sort_fields = vec![sort_by("timestamp(origin: 1728386250, func: linear, offset: -2)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("Bad syntax. origin and scale are mandatory params for decay function linear", results.error());

    //missing origin param
    sort_fields = vec![sort_by("timestamp(scale: 100, func: linear, offset: -2)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("Bad syntax. origin and scale are mandatory params for decay function linear", results.error());

    //decay value should be between 0.0 to 1.0
    sort_fields = vec![sort_by("timestamp(origin: 1728386250, func: linear, scale: -10, decay: 1.4)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("sort_by: decay param should be float in range [0.0, 1.0].", results.error());

    //only gauss, linear, diff, and exp keys are supported for decay functions
    sort_fields = vec![sort_by("timestamp(origin: 1728386250, func: expo, scale: -10, decay: 0.4)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("Bad syntax. Not a valid decay function key `expo`.", results.error());

    //missing func
    sort_fields = vec![sort_by("timestamp(origin: 1728386250)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert_eq!("Bad syntax. Missing param `func`.", results.error());

    //correct params
    sort_fields = vec![sort_by("timestamp(origin: 1728386250, func: exp, scale: -10, decay: 0.4)", "asc")];

    results = search!(coll, "*", EMPTY, "", EMPTY, sort_fields, [0]);
    assert!(results.ok(), "{}", results.error());
}

#[test]
fn DecayFunctionsTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
            "name": "products",
            "fields":[
                {"name": "product_name","type": "string"},
                {"name": "timestamp","type": "int64"}
            ]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema_json.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();

    let mut products: Vec<String> =
        strs(&["Samsung Smartphone", "Vivo SmartPhone", "Oneplus Smartphone", "Pixel Smartphone", "Moto Smartphone"]);
    let mut doc = json!({});
    for i in 0..products.size() {
        doc["product_name"] = json!(products[i]);
        doc["timestamp"] = json!(1728383250i64 + (i as i64) * 1000);
        assert!(coll.add(doc.dump()).ok());
    }

    sort_fields = vec![sort_by("timestamp(origin: 1728385250, func: gauss, scale: 1000, decay: 0.5)", "desc")];

    let mut results = search!(coll, "smartphone", ["product_name"], "", EMPTY, sort_fields, [0]).get();
    assert_eq!(5 as usize, results["hits"].size());
    //score reduces by half respecting gaussian curve with scale value from origin
    assert_eq!("2", results["hits"][0]["document"]["id"]);
    assert_eq!(1728385250, results["hits"][0]["document"]["timestamp"].i());
    assert_eq!("3", results["hits"][1]["document"]["id"]);
    assert_eq!(1728386250, results["hits"][1]["document"]["timestamp"].i());
    assert_eq!("1", results["hits"][2]["document"]["id"]);
    assert_eq!(1728384250, results["hits"][2]["document"]["timestamp"].i());
    assert_eq!("4", results["hits"][3]["document"]["id"]);
    assert_eq!(1728387250, results["hits"][3]["document"]["timestamp"].i());
    assert_eq!("0", results["hits"][4]["document"]["id"]);
    assert_eq!(1728383250, results["hits"][4]["document"]["timestamp"].i());
}

#[test]
fn TextMatchBucketSizeRanking() {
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
    doc1["title"] = json!("Mark Antony");
    doc1["description"] = json!("Counsellor");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Marks Spencer");
    doc2["description"] = json!("Sales Expert");
    doc2["points"] = json!(200);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["title"] = json!("Mark Twain");
    doc3["description"] = json!("Writer");
    doc3["points"] = json!(100);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["title"] = json!("Mark Zuckerberg");
    doc4["description"] = json!("Entrepreneur");
    doc4["points"] = json!(300);

    let mut doc5 = json!({});
    doc5["id"] = json!("4");
    doc5["title"] = json!("Marks Henry");
    doc5["description"] = json!("Wrestler");
    doc5["points"] = json!(200);

    let mut doc6 = json!({});
    doc6["id"] = json!("5");
    doc6["title"] = json!("Mark Hughes");
    doc6["description"] = json!("Football Coach");
    doc6["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());
    assert!(coll1.add(doc6.dump()).ok());

    sort_fields = vec![sort_by("_text_match(bucket_size: 3)", "DESC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    )
    .get();

    //two buckets will be formed and results will rank as per points among buckets
    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("5", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("4", results["hits"][3]["document"]["id"].s());
    assert_eq!("1", results["hits"][4]["document"]["id"].s());
    assert_eq!("0", results["hits"][5]["document"]["id"].s());

    //in case of bucket_size more than results, no bucketing happens
    sort_fields = vec![sort_by("_text_match(bucket_size: 10)", "DESC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    )
    .get();

    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("5", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("0", results["hits"][3]["document"]["id"].s());
    assert_eq!("4", results["hits"][4]["document"]["id"].s());
    assert_eq!("1", results["hits"][5]["document"]["id"].s());

    //in case of bucket_size 0, no bucketing happens
    sort_fields = vec![sort_by("_text_match(bucket_size: 0)", "DESC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "mark",
        ["title"],
        "",
        EMPTY,
        sort_fields,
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
        [3],
        1000,
        true
    )
    .get();

    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("5", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("0", results["hits"][3]["document"]["id"].s());
    assert_eq!("4", results["hits"][4]["document"]["id"].s());
    assert_eq!("1", results["hits"][5]["document"]["id"].s());
}

#[test]
fn VectorSearchBucketRanking() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        &r#"{
        "name": "test",
        "fields": [
            {"name": "points", "type": "int32"},
            {"name": "vec", "type": "float[]", "num_dim": 3}
        ],
        "default_sorting_field": "points"
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["points"] = json!(100);
    doc1["vec"] = json!(json!([0.8, 0.6, 0.0]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["points"] = json!(200);
    doc2["vec"] = json!(json!([0.2, 0.1, 0.9]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    sort_fields = vec![sort_by("_vector_distance(buckets: 10)", "ASC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    )
    .get();

    // when there are more buckets than results, no bucketing will happen
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // bucketing by 1 makes the text match score the same
    sort_fields = vec![sort_by("_vector_distance(buckets: 1)", "ASC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    let mut score1 = results["hits"][0]["vector_distance"].f();
    let mut score2 = results["hits"][1]["vector_distance"].f();
    assert!(score1 > score2);

    // bucketing by 0 produces original text match
    sort_fields = vec![sort_by("_vector_distance(buckets: 0)", "ASC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    )
    .get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("1", results["hits"][1]["document"]["id"].s());

    // don't allow bad parameter name
    sort_fields[0] = sort_by("_vector_distance(foobar: 0)", "ASC");

    let mut res_op = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    );

    assert!(!res_op.ok());
    assert_eq!("Invalid sorting parameter passed for _vector_distance.", res_op.error());

    // handle bad syntax
    sort_fields[0] = sort_by("_vector_distance(foobar:", "ASC");
    res_op = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    );
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `_vector_distance(foobar:` in the schema for sorting.", res_op.error());

    // handle bad value
    sort_fields[0] = sort_by("_vector_distance(buckets: x)", "ASC");
    res_op = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    );
    assert!(!res_op.ok());
    assert_eq!("Invalid value passed for _vector_distance `buckets` or `bucket_size` configuration.", res_op.error());

    // handle negative value
    sort_fields[0] = sort_by("_vector_distance(buckets: -1)", "ASC");
    res_op = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    );
    assert!(!res_op.ok());
    assert_eq!("Invalid value passed for _vector_distance `buckets` or `bucket_size` configuration.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn VectorSearchBucketSizeRanking() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        &r#"{
        "name": "test",
        "fields": [
            {"name": "points", "type": "int32"},
            {"name": "vec", "type": "float[]", "num_dim": 3}
        ],
        "default_sorting_field": "points"
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["vec"] = json!(json!([0.1, 0.1, 0.1]));
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["vec"] = json!(json!([0.2, 0.1, 0.9]));
    doc2["points"] = json!(200);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["vec"] = json!(json!([0.8, 0.6, 0.0]));
    doc3["points"] = json!(100);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["vec"] = json!(json!([0.7, 0.4, 0.1]));
    doc4["points"] = json!(300);

    let mut doc5 = json!({});
    doc5["id"] = json!("4");
    doc5["vec"] = json!(json!([0.3, 0.4, 0.5]));
    doc5["points"] = json!(200);

    let mut doc6 = json!({});
    doc6["id"] = json!("5");
    doc6["vec"] = json!(json!([0.9, 0.7, 0.1]));
    doc6["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());
    assert!(coll1.add(doc6.dump()).ok());

    sort_fields = vec![sort_by("_vector_distance(bucket_size: 3)", "ASC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    )
    .get();

    //two buckets will be formed and results will rank as per points among buckets
    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("5", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("4", results["hits"][3]["document"]["id"].s());
    assert_eq!("1", results["hits"][4]["document"]["id"].s());
    assert_eq!("0", results["hits"][5]["document"]["id"].s());

    //in case of bucket_size more than results, no bucketing happens
    sort_fields = vec![sort_by("_vector_distance(bucket_size: 10)", "ASC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    )
    .get();

    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("5", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("0", results["hits"][3]["document"]["id"].s());
    assert_eq!("4", results["hits"][4]["document"]["id"].s());
    assert_eq!("1", results["hits"][5]["document"]["id"].s());

    //in case of bucket_size 0, no bucketing happens
    sort_fields = vec![sort_by("_vector_distance(bucket_size: 0)", "ASC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    )
    .get();

    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("5", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());
    assert_eq!("0", results["hits"][3]["document"]["id"].s());
    assert_eq!("4", results["hits"][4]["document"]["id"].s());
    assert_eq!("1", results["hits"][5]["document"]["id"].s());
}

#[test]
fn VectorSearchBucketRankingTwoBuckets() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        &r#"{
        "name": "test",
        "fields": [
            {"name": "points", "type": "int32"},
            {"name": "vec", "type": "float[]", "num_dim": 3}
        ],
        "default_sorting_field": "points"
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["points"] = json!(200);
    doc1["vec"] = json!(json!([0.8, 0.6, 0.0]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["points"] = json!(300);
    doc2["vec"] = json!(json!([0.3, 0.4, 0.5]));

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["points"] = json!(500);
    doc3["vec"] = json!(json!([0.2, 0.1, 0.9]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    sort_fields = vec![sort_by("_vector_distance(buckets: 2)", "ASC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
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
        true,
        "vec:([0.85, 0.5, 0.1])"
    )
    .get();

    // when there are more buckets than results, no bucketing will happen
    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
    assert_eq!("2", results["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn EvalExpressionWithBackticks() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        &r#"{
        "name": "test",
        "fields": [
            {"name": "text", "type": "string", "sort": true},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    // Add documents with special characters in text field
    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["text"] = json!("some (annoying) value");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("2");
    doc2["text"] = json!("another text");
    doc2["points"] = json!(200);

    let mut doc3 = json!({});
    doc3["id"] = json!("3");
    doc3["text"] = json!("some other text");
    doc3["points"] = json!(150);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut sort_fields: Vec<SortBy> =
        vec![sort_by_eval(&["text:`some (anno`*"], &[1], "DESC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "*",
        ["text"],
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
        true,
        ""
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    sort_fields =
        vec![sort_by_eval(&["text:`some (anno`*", "text:another*"], &[2, 1], "DESC"), sort_by("points", "DESC")];

    results = search!(
        coll1,
        "*",
        ["text"],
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
        true,
        ""
    )
    .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("2", results["hits"][1]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        ["text"],
        "text:`some (anno`*",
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
        true,
        ""
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    let mut req_params = params(&[
        (&*("collection"), &*("test")),
        (&*("q"), &*("*")),
        (&*("query_by"), &*("text")),
        (&*("filter_by"), &*("text:`some (anno`*")),
        (&*("sort_by"), &*("_eval(text:`some (anno`*):desc")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"].s());

    env.drop_collection("test");
}

#[test]
fn EvalExpressionWithIdField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        &r#"{
        "name": "eval_ids",
        "fields": [
            {"name": "id", "type": "string"},
            {"name": "text", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    // Add documents with special characters in text field
    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["text"] = json!("some (annoying) value");

    let mut doc2 = json!({});
    doc2["id"] = json!("2");
    doc2["text"] = json!("another text");

    let mut doc3 = json!({});
    doc3["id"] = json!("3");
    doc3["text"] = json!("some other text");

    let mut doc4 = json!({});
    doc4["id"] = json!("4");
    doc4["text"] = json!("different other text");

    let mut doc5 = json!({});
    doc5["id"] = json!("5");
    doc5["text"] = json!("important other text");

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());

    let mut req_params = params(&[
        (&*("collection"), &*("eval_ids")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("id:=[1,2,3,4,5]")),
        (&*("sort_by"), &*("_eval([(id:1):10000,(id:2):9999,(id:3):9998]):desc")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(5 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("2", res_obj["hits"][1]["document"]["id"].s());
    assert_eq!("3", res_obj["hits"][2]["document"]["id"].s());
    assert_eq!("5", res_obj["hits"][3]["document"]["id"].s());
    assert_eq!("4", res_obj["hits"][4]["document"]["id"].s());
}

#[test]
fn IgnoreInvalidFieldsIfNotValidateFieldNames() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema_json = parse(
        r#"{
            "name": "products_ignore_invalid",
            "fields":[
                {"name": "title","type": "string"},
                {"name": "points","type": "int32"}
            ]
    }"#,
    );

    let mut coll_op = env.create_collection_json(schema_json.clone());
    assert!(coll_op.ok(), "{}", coll_op.error());
    let mut coll = coll_op.get();
    let mut doc = json!({});
    doc["title"] = json!("test1");
    doc["points"] = json!(100);
    assert!(coll.add(doc.dump()).ok());
    doc["title"] = json!("test2");
    doc["points"] = json!(200);
    assert!(coll.add(doc.dump()).ok());

    sort_fields = vec![sort_by("non_existing_field", "DESC"), sort_by("points", "ASC")];

    let mut results = search!(
        coll,
        "test",
        ["title"],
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
        true,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        3000,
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
        false,
        true,
        DEFAULT_FILTER_BY_CANDIDATES,
        false,
        true
    );
    assert!(!results.ok());
    assert_eq!("Could not find a field named `non_existing_field` in the schema for sorting.", results.error());

    results = search!(
        coll,
        "test",
        ["title"],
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
        true,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        0,
        "exhaustive",
        3000,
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
        false,
        true,
        DEFAULT_FILTER_BY_CANDIDATES,
        false,
        false
    );
    assert!(results.ok(), "{}", results.error());
    assert_eq!(2 as usize, results.get()["hits"].size());
}

#[test]
fn ReferenceAndNormalEvalKeepSeparateCursors() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // 16 expressions against a referenced-doc count of 1: indices 1..15 used to fall past the end of
    // the shared cursor vector, so the ranking came back different on every run.
    let mut NUM_EVAL_FIELDS = 16;

    // A reference `_eval` and a normal `_eval` can coexist in one query: `eval_sort_count` is only
    // incremented for non-reference clauses, so the "Only one sorting eval expression is allowed"
    // guard does not catch the pair. They used to share one cursor vector, which the reference
    // clause sized to the referenced-doc count (1 here) and the normal clause then indexed past.
    let mut prod_schema = json!({});
    prod_schema["name"] = json!("eval_prod");
    prod_schema["fields"] = json!(json!([]));
    let mut pid_field = json!({});
    pid_field["name"] = json!("pid");
    pid_field["type"] = json!("string");
    prod_schema["fields"].push_back(pid_field);

    for n in 1..=NUM_EVAL_FIELDS {
        let mut bool_field = json!({});
        bool_field["name"] = json!(format!("{}{}", "f", (n).to_string()));
        bool_field["type"] = json!("bool");
        prod_schema["fields"].push_back(bool_field);
    }
    assert!(env.create_collection_json(prod_schema.clone()).ok());

    let mut stock_schema = parse(
        r#"{
        "name": "eval_stock",
        "fields": [
            {"name": "pid", "type": "string", "reference": "eval_prod.pid"},
            {"name": "in_stock", "type": "bool"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(stock_schema.clone()).ok());

    // Document i matches only f(i+1), so scoring has to walk deep into the expression list.
    for i in 0..NUM_EVAL_FIELDS {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["pid"] = json!(format!("{}{}", "p", (i).to_string()));
        for n in 1..=NUM_EVAL_FIELDS {
            doc[format!("{}{}", "f", (n).to_string())] = json!((n == i + 1));
        }
        assert!(env.get_collection("eval_prod").unwrap().add(doc.dump()).ok());

        let mut stock = json!({});
        stock["id"] = json!((i).to_string());
        stock["pid"] = json!(format!("{}{}", "p", (i).to_string()));
        stock["in_stock"] = json!(true);
        assert!(env.get_collection("eval_stock").unwrap().add(stock.dump()).ok());
    }

    let mut rules = String::new();
    for n in 1..=NUM_EVAL_FIELDS {
        rules.push_str(&(if n == 1 { "" } else { "," }));
        rules.push_str(&(format!("{}{}{}{}", "(f", (n).to_string(), ":true):", (NUM_EVAL_FIELDS + 1 - n).to_string())));
    }

    // Every doc is in stock, so the reference clause ties and the second clause decides the order.
    let mut req_params = params(&[
        (&*("collection"), &*("eval_prod")),
        (&*("q"), &*("*")),
        (&*("per_page"), &*((NUM_EVAL_FIELDS).to_string())),
        (&*("filter_by"), &*("$eval_stock(id:*)")),
        (
            &*("sort_by"),
            &*(format!("{}{}{}", "$eval_stock(_eval([(in_stock:true):5]):desc), _eval([", rules, "]):desc")),
        ),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    assert!(env.do_search_into(&mut req_params, &embedded_params, &mut json_res).ok());
    let mut res_obj = parse(&json_res);

    assert_eq!(NUM_EVAL_FIELDS as usize, res_obj["hits"].size());
    for i in 0..NUM_EVAL_FIELDS {
        assert_eq!((i).to_string(), res_obj["hits"][i]["document"]["id"].s());
    }

    env.drop_collection("eval_stock");
    env.drop_collection("eval_prod");
}

#[test]
fn EvalSumAddsEveryMatchingExpression() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // `_eval` scores the first matching expression only; `mode: sum` adds them all up. The two
    // produce a different order for the same rules, which is what this asserts.
    let mut schema = parse(
        r#"{
        "name": "eval_sum",
        "fields": [
            {"name": "domain", "type": "string"},
            {"name": "seniority", "type": "int32"},
            {"name": "skills", "type": "string[]"}
        ]
    }"#,
    );

    let mut coll = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["domain"] = json!("engineering");
    doc1["seniority"] = json!(1);
    doc1["skills"] = json!(json!(["java"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("2");
    doc2["domain"] = json!("design");
    doc2["seniority"] = json!(3);
    doc2["skills"] = json!(json!(["react", "typescript", "graphql"]));

    let mut doc3 = json!({});
    doc3["id"] = json!("3");
    doc3["domain"] = json!("sales");
    doc3["seniority"] = json!(2);
    doc3["skills"] = json!(json!(["excel"]));

    assert!(coll.add(doc1.dump()).ok());
    assert!(coll.add(doc2.dump()).ok());
    assert!(coll.add(doc3.dump()).ok());

    let mut rules = ("[(domain:=engineering):25, (seniority:=3):6, (skills:=react):8, (skills:=typescript):8, (skills:=graphql):8]").to_string();

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    // doc1 = 25, doc2 = 6+8+8+8 = 30, doc3 = 0
    let mut sum_params = params(&[
        (&*("collection"), &*("eval_sum")),
        (&*("q"), &*("*")),
        (&*("sort_by"), &*(format!("{}{}{}", "_eval(", rules, ", mode: sum):desc"))),
    ]);
    assert!(env.do_search_into(&mut sum_params, &embedded_params, &mut json_res).ok());
    let mut res_obj = parse(&json_res);
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("2", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("1", res_obj["hits"][1]["document"]["id"].s());
    assert_eq!("3", res_obj["hits"][2]["document"]["id"].s());

    // Same rules under `_eval`: doc1 = 25, doc2 = 6, doc3 = 0. The top two swap.
    let mut first_match_params = params(&[
        (&*("collection"), &*("eval_sum")),
        (&*("q"), &*("*")),
        (&*("sort_by"), &*(format!("{}{}{}", "_eval(", rules, "):desc"))),
    ]);
    json_res.clear();
    assert!(env.do_search_into(&mut first_match_params, &embedded_params, &mut json_res).ok());
    res_obj = parse(&json_res);
    assert_eq!(3 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("2", res_obj["hits"][1]["document"]["id"].s());
    assert_eq!("3", res_obj["hits"][2]["document"]["id"].s());

    env.drop_collection("eval_sum");
}

#[test]
fn EvalSumSaturatesInsteadOfOverflowing() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "eval_sum_overflow",
        "fields": [
            {"name": "domain", "type": "string"},
            {"name": "rank", "type": "int32"}
        ]
    }"#,
    );

    let mut coll = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["id"] = json!("1");
    doc1["domain"] = json!("engineering");
    doc1["rank"] = json!(0);

    let mut doc2 = json!({});
    doc2["id"] = json!("2");
    doc2["domain"] = json!("design");
    doc2["rank"] = json!(1);

    assert!(coll.add(doc1.dump()).ok());
    assert!(coll.add(doc2.dump()).ok());

    // Both expressions match doc1; the sum would wrap negative without saturation, dropping it last.
    let mut req_params = params(&[
        (&*("collection"), &*("eval_sum_overflow")),
        (&*("q"), &*("*")),
        (
            &*("sort_by"),
            &*("_eval([(domain:=engineering):9223372036854775806, (domain:=engineering):9223372036854775806], mode: sum):desc"),
        ),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    assert!(env.do_search_into(&mut req_params, &embedded_params, &mut json_res).ok());
    let mut res_obj = parse(&json_res);
    assert_eq!(2 as usize, res_obj["hits"].size());
    assert_eq!("1", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("2", res_obj["hits"][1]["document"]["id"].s());

    // Clamp only after every matching weight is added. Both expression orders sum doc1 to
    // INT64_MAX, tying doc2 and leaving rank:asc to put doc1 first.
    req_params.insert(("sort_by").to_string(), ("_eval([(domain:=engineering):9223372036854775807, (domain:=engineering):1, (domain:=engineering):-1, (domain:=design):9223372036854775807], mode: sum):desc, rank:asc").into());
    json_res.clear();
    assert!(env.do_search_into(&mut req_params, &embedded_params, &mut json_res).ok());
    res_obj = parse(&json_res);
    assert_eq!("1", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("2", res_obj["hits"][1]["document"]["id"].s());

    req_params.insert(("sort_by").to_string(), ("_eval([(domain:=engineering):9223372036854775807, (domain:=engineering):-1, (domain:=engineering):1, (domain:=design):9223372036854775807], mode: sum):desc, rank:asc").into());
    json_res.clear();
    assert!(env.do_search_into(&mut req_params, &embedded_params, &mut json_res).ok());
    res_obj = parse(&json_res);
    assert_eq!("1", res_obj["hits"][0]["document"]["id"].s());
    assert_eq!("2", res_obj["hits"][1]["document"]["id"].s());

    env.drop_collection("eval_sum_overflow");
}

#[test]
fn EvalSumPreservesInt64MinScores() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "eval_sum_int64_min",
        "fields": [
            {"name": "signal", "type": "string"},
            {"name": "tie_breaker", "type": "int32"}
        ]
    }"#,
    );

    let mut coll = env.create_collection_json(schema.clone()).get();
    assert!(coll.add(r#"{"id":"0","signal":"minimum","tie_breaker":0}"#).ok());
    assert!(coll.add(r#"{"id":"1","signal":"next","tie_breaker":1}"#).ok());

    let mut req_params = params(&[
        (&*("collection"), &*("eval_sum_int64_min")),
        (&*("q"), &*("*")),
        (
            &*("sort_by"),
            &*("_eval([(signal:=minimum):-9223372036854775808, (signal:=next):-9223372036854775807], mode: sum):desc, tie_breaker:asc"),
        ),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut results = parse(&json_res);
    assert_eq!("1", results["hits"][0]["document"]["id"]);
    assert_eq!("0", results["hits"][1]["document"]["id"]);

    // Reversing the secondary sort makes a collapsed score produce the opposite, incorrect order.
    // Ascending eval sorting must also avoid trying to negate INT64_MIN.
    req_params.insert(("sort_by").to_string(), ("_eval([(signal:=minimum):-9223372036854775808, (signal:=next):-9223372036854775807], mode: sum):asc, tie_breaker:desc").into());
    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);
    assert_eq!("0", results["hits"][0]["document"]["id"]);
    assert_eq!("1", results["hits"][1]["document"]["id"]);

    env.drop_collection("eval_sum_int64_min");
}

#[test]
fn EvalSumOnReferencedCollection() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut locations_schema = parse(
        r#"{
        "name": "es_locations",
        "fields": [
            {"name": "location_id", "type": "string"},
            {"name": "fast", "type": "bool"},
            {"name": "discount", "type": "bool"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(locations_schema.clone()).ok());

    let mut stock_schema = parse(
        r#"{
        "name": "es_stock",
        "fields": [
            {"name": "stock_id", "type": "string"},
            {"name": "location_ids", "type": "string[]", "reference": "es_locations.location_id", "optional": true},
            {"name": "signal_a", "type": "bool"},
            {"name": "signal_b", "type": "bool"},
            {"name": "signal_c", "type": "bool"},
            {"name": "overflow", "type": "bool"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(stock_schema.clone()).ok());

    let mut products_schema = parse(
        r#"{
        "name": "es_products",
        "fields": [
            {"name": "product_id", "type": "string"},
            {"name": "stock_ids", "type": "string[]", "reference": "es_stock.stock_id", "optional": true},
            {"name": "rank", "type": "int32"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(products_schema.clone()).ok());

    let mut location_documents: Vec<Value> = vec![
        json!({"id": "0", "location_id": "l0", "fast": true, "discount": true}),
        json!({"id": "1", "location_id": "l1", "fast": true, "discount": false}),
        json!({"id": "2", "location_id": "l2", "fast": false, "discount": true}),
    ];
    for location in location_documents.iter() {
        assert!(env.get_collection("es_locations").unwrap().add(location.dump()).ok());
    }

    let mut stock_documents: Vec<Value> = vec![
        json!({"id": "0", "stock_id": "s0", "location_ids": ["l0"], "signal_a": true, "signal_b": true, "signal_c": false, "overflow": false}),
        json!({"id": "1", "stock_id": "s1", "signal_a": false, "signal_b": false, "signal_c": true, "overflow": false}),
        json!({"id": "2", "stock_id": "s2", "location_ids": ["l1"], "signal_a": true, "signal_b": true, "signal_c": true, "overflow": true}),
        json!({"id": "3", "stock_id": "s3", "location_ids": ["l2"], "signal_a": true, "signal_b": false, "signal_c": false, "overflow": false}),
        json!({"id": "4", "stock_id": "s4", "signal_a": true, "signal_b": true, "signal_c": false, "overflow": false}),
        json!({"id": "5", "stock_id": "s5", "signal_a": false, "signal_b": false, "signal_c": false, "overflow": false}),
    ];
    for stock in stock_documents.iter() {
        assert!(env.get_collection("es_stock").unwrap().add(stock.dump()).ok());
    }

    let mut product_stock_ids: Vec<Vec<String>> =
        vec![strs(&["s0", "s1"]), strs(&["s2"]), strs(&["s3", "s4"]), strs(&[]), strs(&["s5"])];
    for i in 0..product_stock_ids.size() {
        let mut product = json!({});
        product["id"] = json!((i).to_string());
        product["product_id"] = json!(format!("{}{}", "p", (i).to_string()));
        if !product_stock_ids[i].empty() {
            product["stock_ids"] = json!(product_stock_ids[i]);
        }
        product["rank"] = json!(i);
        assert!(env.get_collection("es_products").unwrap().add(product.dump()).ok());
    }

    let mut rules = ("[(signal_a:true):7, (signal_b:true):5, (signal_c:true):20]").to_string();

    let mut req_params = params(&[
        (&*("collection"), &*("es_products")),
        (&*("q"), &*("*")),
        (&*("sort_by"), &*(format!("{}{}{}", "$es_stock(_eval(", rules, ", mode: sum):desc), rank:asc"))),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    // Scores are calculated per referenced document and reduced with max for DESC:
    // p0=max(7+5,20)=20, p1=7+5+20=32, p2=max(7,7+5)=12, p3=0 (no refs),
    // and p4=0 (referenced document has no matching expression).
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut results = parse(&json_res);
    let mut desc_order: Vec<String> = strs(&["p1", "p0", "p2", "p3", "p4"]);
    assert_eq!(desc_order.size(), results["hits"].size());
    for i in 0..desc_order.size() {
        assert_eq!(desc_order[i], results["hits"][i]["document"]["product_id"]);
    }

    // Providing the join in filter_by uses the same scoring semantics.
    req_params.insert(("filter_by").to_string(), ("id:* || $es_stock(id:*)").into());
    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);
    for i in 0..desc_order.size() {
        assert_eq!(desc_order[i], results["hits"][i]["document"]["product_id"]);
    }

    // ASC selects the minimum referenced-document score and keeps a missing reference at zero:
    // p0=min(12,20)=12, p1=32, p2=min(7,12)=7, p3=0.
    req_params.erase("filter_by");
    req_params.insert(
        ("sort_by").to_string(),
        (format!("{}{}{}", "$es_stock(_eval(", rules, ", mode: sum):asc), rank:asc")).into(),
    );
    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);
    let mut asc_order: Vec<String> = strs(&["p3", "p4", "p2", "p0", "p1"]);
    for i in 0..asc_order.size() {
        assert_eq!(asc_order[i], results["hits"][i]["document"]["product_id"]);
    }

    // Negative expression scores participate in the same min reduction.
    req_params.insert(
        ("sort_by").to_string(),
        ("$es_stock(_eval([(signal_a:true):-10, (signal_b:true):3], mode: sum):asc), rank:asc").into(),
    );
    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);
    let mut negative_order: Vec<String> = strs(&["p2", "p0", "p1", "p3", "p4"]);
    for i in 0..negative_order.size() {
        assert_eq!(negative_order[i], results["hits"][i]["document"]["product_id"]);
    }

    // A referenced sum saturates instead of wrapping to a negative score.
    req_params.insert(("sort_by").to_string(), ("$es_stock(_eval([(overflow:true):9223372036854775806, (overflow:true):9223372036854775806], mode: sum):desc), rank:asc").into());
    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);
    assert_eq!("p1", results["hits"][0]["document"]["product_id"]);

    req_params.insert(
        ("sort_by").to_string(),
        ("$es_stock($es_locations(_eval([(fast:true):5, (discount:true):4], mode: sum):desc)), rank:asc").into(),
    );
    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);
    let mut nested_order: Vec<String> = strs(&["p0", "p1", "p2", "p3", "p4"]);
    for i in 0..nested_order.size() {
        assert_eq!(nested_order[i], results["hits"][i]["document"]["product_id"]);
    }

    env.drop_collection("es_products");
    env.drop_collection("es_stock");
    env.drop_collection("es_locations");
}

#[test]
fn ReferencedEvalSumIsOrderIndependentNearOverflow() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut refs_schema = parse(
        r#"{
        "name": "eval_order_refs",
        "fields": [
            {"name": "ref_id", "type": "string"},
            {"name": "max_signal", "type": "bool"},
            {"name": "plus_signal", "type": "bool"},
            {"name": "minus_signal", "type": "bool"},
            {"name": "ceiling_signal", "type": "bool"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(refs_schema.clone()).ok());

    let mut products_schema = parse(
        r#"{
        "name": "eval_order_products",
        "fields": [
            {"name": "product_id", "type": "string"},
            {"name": "ref_id", "type": "string", "reference": "eval_order_refs.ref_id"},
            {"name": "rank", "type": "int32"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(products_schema.clone()).ok());

    let mut ref_documents: Vec<Value> = vec![
        json!({"id": "0", "ref_id": "r0", "max_signal": true, "plus_signal": true, "minus_signal": true, "ceiling_signal": false}),
        json!({"id": "1", "ref_id": "r1", "max_signal": false, "plus_signal": false, "minus_signal": false, "ceiling_signal": true}),
    ];
    for ref_document in ref_documents.iter() {
        assert!(env.get_collection("eval_order_refs").unwrap().add(ref_document.dump()).ok());
    }

    let mut product_documents: Vec<Value> = vec![
        json!({"id": "0", "product_id": "p0", "ref_id": "r0", "rank": 0}),
        json!({"id": "1", "product_id": "p1", "ref_id": "r1", "rank": 1}),
    ];
    for product_document in product_documents.iter() {
        assert!(env.get_collection("eval_order_products").unwrap().add(product_document.dump()).ok());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("eval_order_products")),
        (&*("q"), &*("*")),
        (
            &*("sort_by"),
            &*("$eval_order_refs(_eval([(max_signal:true):9223372036854775807, (plus_signal:true):1, (minus_signal:true):-1, (ceiling_signal:true):9223372036854775807], mode: sum):desc), rank:asc"),
        ),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut results = parse(&json_res);
    let mut saturating_first_order: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        saturating_first_order.emplace_back(hit["document"]["product_id"].s());
    }

    req_params.insert(("sort_by").to_string(), ("$eval_order_refs(_eval([(max_signal:true):9223372036854775807, (minus_signal:true):-1, (plus_signal:true):1, (ceiling_signal:true):9223372036854775807], mode: sum):desc), rank:asc").into());
    json_res.clear();
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    results = parse(&json_res);
    let mut cancelling_first_order: Vec<String> = vec![];
    for hit in results["hits"].iter() {
        cancelling_first_order.emplace_back(hit["document"]["product_id"].s());
    }

    // Both r0 sums are mathematically INT64_MAX and should tie r1. rank:asc must therefore put p0 first.
    let mut expected_order: Vec<String> = strs(&["p0", "p1"]);
    assert_eq!(expected_order, saturating_first_order);
    assert_eq!(expected_order, cancelling_first_order);
    assert_eq!(saturating_first_order, cancelling_first_order);

    env.drop_collection("eval_order_products");
    env.drop_collection("eval_order_refs");
}

#[test]
fn EvalSumReferencedValidationFailureDoesNotLeak() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut products_schema = parse(
        r#"{
        "name": "es_products",
        "fields": [{"name": "product_id", "type": "string"}]
    }"#,
    );
    assert!(env.create_collection_json(products_schema.clone()).ok());

    let mut stock_schema = parse(
        r#"{
        "name": "es_stock",
        "fields": [
            {"name": "product_id", "type": "string", "reference": "es_products.product_id"},
            {"name": "in_stock", "type": "bool"}
        ]
    }"#,
    );
    assert!(env.create_collection_json(stock_schema.clone()).ok());

    let mut req_params = params(&[
        (&*("collection"), &*("es_products")),
        (&*("q"), &*("*")),
        (&*("sort_by"), &*("$es_stock(_eval([(in_stock:true):3, (missing:true):2], mode: sum):desc)")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    // The first expression allocates a filter tree before validation of the second expression
    // fails. Repetition makes this an ASan/LeakSanitizer regression for partial validation cleanup.
    for i in 0..10 {
        json_res.clear();
        let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
        assert!(!search_op.ok());
        assert_eq!(
            "Referenced collection `es_stock`: Error parsing eval expression in sort_by clause.",
            search_op.error()
        );
    }

    env.drop_collection("es_stock");
    env.drop_collection("es_products");
}
