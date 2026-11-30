//! v31 `test/collection_grouping_test.cpp`, ported (see `src/lib.rs`).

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

/// `CollectionGroupingTest::setupCollection`: `coll_group` (title, brand facet optional, size int32 facet, colors
/// string[] facet, rating float facet; sorted by rating) with `test/group_documents.jsonl`.
fn setup(env: &Env) -> Coll<'_> {
    let fields = vec![
        field!("title", field_types::STRING, false),
        field!("brand", field_types::STRING, true, true),
        field!("size", field_types::INT32, true, false),
        field!("colors", field_types::STRING_ARRAY, true, false),
        field!("rating", field_types::FLOAT, true, false),
    ];
    let coll_group = env.create_collection("coll_group", 4, &fields, "rating").get();
    for line in fixture_lines("test/group_documents.jsonl") {
        let add_op = coll_group.add(&line);
        assert!(add_op.ok(), "{}", add_op.error());
    }
    coll_group
}
#[test]
fn GroupingBasics() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    // group by size (int32)
    let mut res = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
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
        ["size"],
        2
    )
    .get();

    assert_eq!(12, res["found_docs"].i());
    assert_eq!(3, res["found"].i());
    assert_eq!(3 as usize, res["grouped_hits"].size());
    assert_eq!(11, res["grouped_hits"][0]["group_key"][0].i());

    assert_eq!(2, res["grouped_hits"][0]["found"].i());
    assert_float_eq(4.8, res["grouped_hits"][0]["hits"][0]["document"]["rating"].f());
    assert_eq!(11, res["grouped_hits"][0]["hits"][0]["document"]["size"].i());
    assert_eq!("5", res["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.3, res["grouped_hits"][0]["hits"][1]["document"]["rating"].f());
    assert_eq!("1", res["grouped_hits"][0]["hits"][1]["document"]["id"].s());

    assert_eq!(7, res["grouped_hits"][1]["found"].i());
    assert_float_eq(4.8, res["grouped_hits"][1]["hits"][0]["document"]["rating"].f());
    assert_eq!("4", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.6, res["grouped_hits"][1]["hits"][1]["document"]["rating"].f());
    assert_eq!("3", res["grouped_hits"][1]["hits"][1]["document"]["id"].s());

    assert_eq!(3, res["grouped_hits"][2]["found"].i());
    assert_float_eq(4.6, res["grouped_hits"][2]["hits"][0]["document"]["rating"].f());
    assert_eq!("2", res["grouped_hits"][2]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.4, res["grouped_hits"][2]["hits"][1]["document"]["rating"].f());
    assert_eq!("8", res["grouped_hits"][2]["hits"][1]["document"]["id"].s());

    assert_eq!("brand", res["facet_counts"][0]["field_name"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Beta", res["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("Omega", res["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("Xorp", res["facet_counts"][0]["counts"][2]["value"].s());

    assert_eq!(1, res["facet_counts"][0]["counts"][3]["count"]);
    assert_eq!("Zeta", res["facet_counts"][0]["counts"][3]["value"].s());

    // group by rating (float) and sort by size
    let mut sort_size: Vec<SortBy> = vec![sort_by("size", "DESC")];
    res = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
        sort_size,
        [0],
        50,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "brand: omeg",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["rating"],
        2
    )
    .get();

    // 7 unique ratings
    assert_eq!(12, res["found_docs"].i());
    assert_eq!(7, res["found"].i());
    assert_eq!(7 as usize, res["grouped_hits"].size());
    assert_float_eq(4.4, res["grouped_hits"][0]["group_key"][0].f());

    assert_eq!(1, res["grouped_hits"][0]["found"].i());
    assert_eq!(12, res["grouped_hits"][0]["hits"][0]["document"]["size"].i());
    assert_eq!("8", res["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.4, res["grouped_hits"][0]["hits"][0]["document"]["rating"].f());

    assert_eq!(4, res["grouped_hits"][1]["found"].i());
    assert_eq!(12, res["grouped_hits"][1]["hits"][0]["document"]["size"].i());
    assert_eq!("6", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.3, res["grouped_hits"][1]["hits"][0]["document"]["rating"].f());

    assert_eq!(11, res["grouped_hits"][1]["hits"][1]["document"]["size"].i());
    assert_eq!("1", res["grouped_hits"][1]["hits"][1]["document"]["id"].s());
    assert_float_eq(4.3, res["grouped_hits"][1]["hits"][1]["document"]["rating"].f());

    assert_eq!(1, res["grouped_hits"][5]["found"].i());
    assert_eq!(10, res["grouped_hits"][5]["hits"][0]["document"]["size"].i());
    assert_eq!("9", res["grouped_hits"][5]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.1, res["grouped_hits"][5]["hits"][0]["document"]["rating"].f());

    assert_eq!(1, res["grouped_hits"][6]["found"].i());
    assert_eq!(10, res["grouped_hits"][6]["hits"][0]["document"]["size"].i());
    assert_eq!("0", res["grouped_hits"][6]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.5, res["grouped_hits"][6]["hits"][0]["document"]["rating"].f());

    assert_eq!("brand", res["facet_counts"][0]["field_name"].s());
    assert_eq!(3, res["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Omega", res["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>Omeg</mark>a", res["facet_counts"][0]["counts"][0]["highlighted"].s());

    // Wildcard group_by is not allowed
    let mut error = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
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
        ["foo*"],
        2
    )
    .error();
    assert_eq!("Pattern `foo*` is not allowed.", error);

    // typo_tokens_threshold should respect num_groups
    res = search!(
        coll_group,
        "beta",
        ["brand"],
        "",
        ["brand"],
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
        2,
        EMPTY,
        EMPTY,
        ["brand"],
        1
    )
    .get();

    assert_eq!(4, res["found_docs"].i());
    assert_eq!(2, res["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"].size());
    assert_eq!("Beta", res["grouped_hits"][0]["group_key"][0]);
    assert_eq!("Zeta", res["grouped_hits"][1]["group_key"][0]);

    res = search!(
        coll_group,
        "beta",
        ["brand"],
        "",
        ["brand"],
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
        EMPTY,
        EMPTY,
        ["brand"],
        1
    )
    .get();

    assert_eq!(3, res["found_docs"].i());
    assert_eq!(1, res["found"].i());
    assert_eq!(1 as usize, res["grouped_hits"].size());
    assert_eq!("Beta", res["grouped_hits"][0]["group_key"][0]);
}

#[test]
fn GroupingCompoundKey() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    // group by size+brand (int32, string)
    let mut res = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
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
        ["size", "brand"],
        2
    )
    .get();
    assert_eq!(12, res["found_docs"].i());
    assert_eq!(10, res["found"].i());
    assert_eq!(10 as usize, res["grouped_hits"].size());

    assert_eq!(1, res["grouped_hits"][0]["found"].i());
    assert_eq!(11, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!("Beta", res["grouped_hits"][0]["group_key"][1].s());

    // optional field should have no value in the group key component
    assert_eq!(1 as usize, res["grouped_hits"][5]["group_key"].size());
    assert_eq!("10", res["grouped_hits"][5]["hits"][0]["document"]["id"].s());
    assert_eq!("11", res["grouped_hits"][5]["hits"][1]["document"]["id"].s());

    assert_eq!(1 as usize, res["grouped_hits"][0]["hits"].size());
    assert_float_eq(4.8, res["grouped_hits"][0]["hits"][0]["document"]["rating"].f());
    assert_eq!("5", res["grouped_hits"][0]["hits"][0]["document"]["id"].s());

    assert_eq!(1, res["grouped_hits"][1]["found"].i());
    assert_eq!(1 as usize, res["grouped_hits"][1]["hits"].size());
    assert_float_eq(4.8, res["grouped_hits"][1]["hits"][0]["document"]["rating"].f());
    assert_eq!("4", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    assert_eq!(2, res["grouped_hits"][2]["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"][2]["hits"].size());
    assert_float_eq(4.6, res["grouped_hits"][2]["hits"][0]["document"]["rating"].f());
    assert_eq!("3", res["grouped_hits"][2]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.5, res["grouped_hits"][2]["hits"][1]["document"]["rating"].f());
    assert_eq!("0", res["grouped_hits"][2]["hits"][1]["document"]["id"].s());

    assert_eq!("brand", res["facet_counts"][0]["field_name"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Beta", res["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("Omega", res["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("Xorp", res["facet_counts"][0]["counts"][2]["value"].s());

    assert_eq!(1, res["facet_counts"][0]["counts"][3]["count"]);
    assert_eq!("Zeta", res["facet_counts"][0]["counts"][3]["value"].s());

    // pagination with page=2, per_page=2
    res = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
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
        "",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["size", "brand"],
        2
    )
    .get();

    // 3rd result from previous assertion will be in the first position
    assert_eq!(2 as usize, res["grouped_hits"][0]["hits"].size());
    assert_float_eq(4.6, res["grouped_hits"][0]["hits"][0]["document"]["rating"].f());
    assert_eq!("3", res["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.5, res["grouped_hits"][0]["hits"][1]["document"]["rating"].f());
    assert_eq!("0", res["grouped_hits"][0]["hits"][1]["document"]["id"].s());

    // total count and facet counts should be the same
    assert_eq!(12, res["found_docs"].i());
    assert_eq!(10, res["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"].size());
    assert_eq!(10, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!("Omega", res["grouped_hits"][0]["group_key"][1].s());

    assert_eq!("brand", res["facet_counts"][0]["field_name"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Beta", res["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("Omega", res["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("Xorp", res["facet_counts"][0]["counts"][2]["value"].s());

    assert_eq!(1, res["facet_counts"][0]["counts"][3]["count"]);
    assert_eq!("Zeta", res["facet_counts"][0]["counts"][3]["value"].s());

    // respect min and max grouping limit (greater than 0 and less than 99)
    let mut res_op = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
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
        "brand: omeg",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["rating"],
        100
    );

    assert!(!res_op.ok());
    assert_eq!(
        (format!(
            "{}{}{}",
            "Value of `group_limit` must be between 1 and ",
            (Config::get_instance().get_max_group_limit()).to_string(),
            "."
        )),
        res_op.error()
    );

    res_op = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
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
        "brand: omeg",
        30,
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["rating"],
        0
    );

    assert!(!res_op.ok());
    assert_eq!(
        (format!(
            "{}{}{}",
            "Value of `group_limit` must be between 1 and ",
            (Config::get_instance().get_max_group_limit()).to_string(),
            "."
        )),
        res_op.error()
    );
}

#[test]
fn UnresolvedReferenceStyleGroupByShouldReturnError() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut req_params = params(&[
        (&*("collection"), &*("coll_group")),
        (&*("q"), &*("*")),
        (&*("group_by"), &*("$foo")),
        (&*("group_limit"), &*("1")),
    ]);

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op: Op<bool> = Op::ok_with(false);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!(404, search_op.code());
    assert_eq!("Could not find a field named `$foo` in the schema.", search_op.error());
}

#[test]
fn SkipMissingReferenceStyleGroupFields() {
    let env = Env::new();
    let fields: Vec<F> = vec![
        field!("brand", field_types::STRING, true),
        field!("category", field_types::STRING, true),
        field!("title", field_types::STRING, false),
        field!("$facet", field_types::STRING, true),
    ];
    let create_op = env.create_collection("missing_group_fields", 1, &fields, "");
    assert!(create_op.ok(), "{}", create_op.error());
    let collection = create_op.get();
    for doc in [
        json!({"id": "0", "brand": "Omega", "category": "Shoes", "title": "First", "$facet": "A"}),
        json!({"id": "1", "brand": "Alpha", "category": "Electronics", "title": "Second", "$facet": "B"}),
        json!({"id": "2", "brand": "Omega", "category": "Accessories", "title": "Third", "$facet": "A"}),
    ] {
        assert!(collection.add(doc.dump()).ok());
    }

    let search = |group_by: &str, validation: &str, result: &mut Value| {
        let mut p = params(&[("collection", "missing_group_fields"), ("q", "*"), ("group_limit", "2")]);
        if !group_by.is_empty() {
            p.insert("group_by".into(), group_by.into());
        }
        if !validation.is_empty() {
            p.insert("validate_field_names".into(), validation.into());
        }
        let mut response = String::new();
        let op = env.do_search_into(&p, &json!({}), &mut response);
        if op.ok() {
            *result = parse(&response);
        }
        op
    };

    let mut result = json!({});
    for group_by in ["missing", "$foo", "$foo,missing", "missing,$foo", "$foo,$bar"] {
        let op = search(group_by, "false", &mut result);
        assert!(op.ok(), "{group_by}: {}", op.error());
        assert_eq!(0, result["found"], "{group_by}");
        assert_eq!(0, result["found_docs"], "{group_by}");
        assert!(result["grouped_hits"].empty(), "{group_by}");
    }

    for valid_fields in ["brand", "brand,category", "category,brand", "$facet"] {
        let mut baseline = json!({});
        assert!(search(valid_fields, "false", &mut baseline).ok(), "{valid_fields}");
        assert!(baseline["found"].i() > 1, "{valid_fields}");
        assert_eq!(3, baseline["found_docs"], "{valid_fields}");
        for group_by in [format!("$foo,{valid_fields}"), format!("{valid_fields},$foo")] {
            let op = search(&group_by, "false", &mut result);
            assert!(op.ok(), "{group_by}: {}", op.error());
            assert_eq!(baseline["found"], result["found"], "{group_by}");
            assert_eq!(baseline["found_docs"], result["found_docs"], "{group_by}");
            assert_eq!(baseline["grouped_hits"], result["grouped_hits"], "{group_by}");
        }
    }

    for validation in ["", "true"] {
        for group_by in ["$foo", "$foo,brand", "brand,$foo"] {
            let op = search(group_by, validation, &mut result);
            assert!(!op.ok(), "{group_by}");
            assert_eq!(404, op.code(), "{group_by}");
            assert_eq!("Could not find a field named `$foo` in the schema.", op.error(), "{group_by}");
        }
    }

    let mut compound_baseline = json!({});
    assert!(search("brand,category", "false", &mut compound_baseline).ok());
    assert!(search("brand,$foo,category", "false", &mut result).ok());
    assert_eq!(compound_baseline["grouped_hits"], result["grouped_hits"]);
    assert_eq!(compound_baseline["found"], result["found"]);
    assert_eq!(compound_baseline["found_docs"], result["found_docs"]);

    for (first, second) in [
        ("id", "Cannot use `id` as a group by field."),
        ("title", "Group by field `title` should be a facet field."),
        ("brand*", "Pattern `brand*` is not allowed."),
    ] {
        for group_by in [first.to_string(), format!("$foo,{first}"), format!("{first},$foo")] {
            let op = search(&group_by, "false", &mut result);
            assert!(!op.ok(), "{group_by}");
            assert_eq!(400, op.code(), "{group_by}");
            assert_eq!(second, op.error(), "{group_by}");
        }
    }

    assert!(search("", "false", &mut result).ok());
    assert_eq!(3, result["found"]);
    assert_eq!(3, result["hits"].size());
    assert!(!result.contains("grouped_hits"));
}

#[test]
fn GroupingWithMultiFieldRelevance() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("artist", field_types::STRING, false),
        field!("genre", field_types::STRING, true),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Train or Highway", "Gord Downie", "rock"]),
        strs(&["Down There by the Train", "Dustin Kensrue", "pop"]),
        strs(&["In the Train", "Dustin Kensrue", "pop"]),
        strs(&["State Trooper", "Dustin Kensrue", "country"]),
        strs(&["Down There Somewhere", "Dustin Kensrue", "pop"]),
        strs(&["Down There by the Train", "Gord Downie", "rock"]),
        strs(&["Down and Outside", "Gord Downie", "rock"]),
        strs(&["Let it be", "Downie Kensrue", "country"]),
        strs(&["There was a Train", "Gord Kensrue", "country"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["genre"] = json!(records[i][2]);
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
        [false],
        10,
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
        ["genre"],
        2
    )
    .get();

    assert_eq!(7, results["found_docs"].i());
    assert_eq!(3, results["found"].i());
    assert_eq!(3 as usize, results["grouped_hits"].size());

    assert_eq!(3, results["grouped_hits"][0]["found"].i());
    assert_eq!("pop", results["grouped_hits"][0]["group_key"][0].s());
    assert_eq!(2 as usize, results["grouped_hits"][0]["hits"].size());
    assert_eq!("1", results["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_eq!("4", results["grouped_hits"][0]["hits"][1]["document"]["id"].s());

    assert_eq!(2, results["grouped_hits"][1]["found"].i());
    assert_eq!("rock", results["grouped_hits"][1]["group_key"][0].s());
    assert_eq!(2 as usize, results["grouped_hits"][1]["hits"].size());
    assert_eq!("5", results["grouped_hits"][1]["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["grouped_hits"][1]["hits"][1]["document"]["id"].s());

    assert_eq!(2, results["grouped_hits"][2]["found"].i());
    assert_eq!("country", results["grouped_hits"][2]["group_key"][0].s());
    assert_eq!(2 as usize, results["grouped_hits"][2]["hits"].size());
    assert_eq!("8", results["grouped_hits"][2]["hits"][0]["document"]["id"].s());
    assert_eq!("3", results["grouped_hits"][2]["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn GroupingWithGropLimitOfOne() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut ov_manager = env.curation_manager();
    let mut res = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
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
        ["brand"],
        1
    )
    .get();

    assert_eq!(12, res["found_docs"].i());
    assert_eq!(5, res["found"].i());
    assert_eq!(5 as usize, res["grouped_hits"].size());

    // all hits array must be of size 1
    for i in 0..5 {
        assert_eq!(1 as usize, res["grouped_hits"][i]["hits"].size());
    }

    assert_eq!(3, res["grouped_hits"][0]["found"].i());
    assert_eq!("5", res["grouped_hits"][0]["hits"][0]["document"]["id"].s());

    assert_eq!(4, res["grouped_hits"][1]["found"].i());
    assert_eq!("3", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    assert_eq!(2, res["grouped_hits"][2]["found"].i());
    assert_eq!("8", res["grouped_hits"][2]["hits"][0]["document"]["id"].s());

    assert_eq!(2, res["grouped_hits"][3]["found"].i());
    assert_eq!("10", res["grouped_hits"][3]["hits"][0]["document"]["id"].s()); // unbranded

    assert_eq!(1, res["grouped_hits"][4]["found"].i());
    assert_eq!("9", res["grouped_hits"][4]["hits"][0]["document"]["id"].s());

    // facet counts should each be 1, including unbranded
    assert_eq!("brand", res["facet_counts"][0]["field_name"].s());

    for i in 0..4 {
        assert_eq!(1, res["facet_counts"][0]["counts"][i]["count"]);
    }
}

#[test]
fn GroupingWithArrayFieldAndOverride() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut ov_manager = env.curation_manager();
    ov_manager.init_store(store);

    let curation_index1 = env.curation_index("index");
    ov_manager.add_curation_index("index", curation_index1);
    coll_group.set_curation_sets(["index"]);

    let mut curation_json_include = json!({"id": "include-rule", "rule": {"query": "shirt", "match": curation_t::MATCH_EXACT}, "stop_processing": false});

    curation_json_include["includes"] = json!(json!([]));
    *cxx_at(&mut curation_json_include["includes"], 0) = json!({});
    cxx_at(&mut curation_json_include["includes"], 0)["id"] = json!("11");
    cxx_at(&mut curation_json_include["includes"], 0)["position"] = json!(1);

    *cxx_at(&mut curation_json_include["includes"], 1) = json!({});
    cxx_at(&mut curation_json_include["includes"], 1)["id"] = json!("10");
    cxx_at(&mut curation_json_include["includes"], 1)["position"] = json!(1);

    let mut curation_json_exclude = json!({"id": "exclude-rule", "rule": {"query": "shirt", "match": curation_t::MATCH_EXACT}, "stop_processing": false});
    curation_json_exclude["excludes"] = json!(json!([]));
    *cxx_at(&mut curation_json_exclude["excludes"], 0) = json!({});
    cxx_at(&mut curation_json_exclude["excludes"], 0)["id"] = json!("2");

    let mut curation1 = curation_t::default();
    let mut curation2 = curation_t::default();

    curation_t::parse(&curation_json_include, "", &mut curation1);
    curation_t::parse(&curation_json_exclude, "", &mut curation2);

    let mut ov1_op = ov_manager.upsert_curation_item("index", &curation_json_include);
    let mut ov2_op = ov_manager.upsert_curation_item("index", &curation_json_exclude);

    assert!(ov1_op.ok(), "{}", ov1_op.error());
    assert!(ov2_op.ok(), "{}", ov2_op.error());

    let mut res = search!(
        coll_group,
        "shirt",
        ["title"],
        "",
        ["brand"],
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
        ["colors"],
        2
    )
    .get();

    assert_eq!(9, res["found_docs"].i());
    assert_eq!(4, res["found"].i());
    assert_eq!(4 as usize, res["grouped_hits"].size());

    assert_eq!(1 as usize, res["grouped_hits"][0]["group_key"][0].size());
    assert_eq!("white", res["grouped_hits"][0]["group_key"][0][0].s());

    assert_eq!("11", res["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_eq!("10", res["grouped_hits"][0]["hits"][1]["document"]["id"].s());

    assert_eq!("5", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());
    assert_eq!("3", res["grouped_hits"][1]["hits"][1]["document"]["id"].s());

    assert_eq!("4", res["grouped_hits"][2]["hits"][0]["document"]["id"].s());
    assert_eq!("0", res["grouped_hits"][2]["hits"][1]["document"]["id"].s());

    assert_eq!(1 as usize, res["grouped_hits"][3]["hits"].size());
    assert_eq!("8", res["grouped_hits"][3]["hits"][0]["document"]["id"].s());

    // assert facet counts
    assert_eq!("brand", res["facet_counts"][0]["field_name"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Xorp", res["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("Beta", res["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("Omega", res["facet_counts"][0]["counts"][2]["value"].s());

    assert_eq!(1, res["facet_counts"][0]["counts"][3]["count"]);
    assert_eq!("Zeta", res["facet_counts"][0]["counts"][3]["value"].s());
}

#[test]
fn GroupOrderIndependence() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("group", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});

    for i in 0..256 {
        let mut points = 100 + i;
        doc["id"] = json!((i).to_string());
        doc["group"] = json!((i).to_string());
        doc["points"] = json!(points);

        assert!(coll1.add(doc.dump()).ok());
    }

    // doc id "255" will have points of 255
    // try to insert doc id "256" with group "256" but having lesser points than all records

    doc["id"] = json!("256");
    doc["group"] = json!("256");
    doc["points"] = json!(50);
    assert!(coll1.add(doc.dump()).ok());

    // insert doc id "257" of same group "256" with greatest point

    doc["id"] = json!("257");
    doc["group"] = json!("256");
    doc["points"] = json!(500);
    assert!(coll1.add(doc.dump()).ok());

    // when we search by grouping records, sorting descending on points, both records of group "256" should show up

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let mut res = search!(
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
        ["group"],
        10
    )
    .get();

    assert_eq!(1 as usize, res["grouped_hits"][0]["group_key"].size());
    assert_eq!("256", res["grouped_hits"][0]["group_key"][0].s());
    assert_eq!(2 as usize, res["grouped_hits"][0]["hits"].size());
}

#[test]
fn UseHighestValueInGroupForOrdering() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("group", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});

    for i in 0..250 {
        let mut points = 100 + i;
        doc["id"] = json!((i).to_string());
        doc["group"] = json!((i).to_string());
        doc["points"] = json!(points);

        assert!(coll1.add(doc.dump()).ok());
    }

    // points: 100 . 349

    // group with highest point is "249" with 349 points
    // insert another document for that group with 50 points
    doc["id"] = json!("250");
    doc["group"] = json!("249");
    doc["points"] = json!(50);
    assert!(coll1.add(doc.dump()).ok());

    // now insert another new group whose points is greater than 50
    doc["id"] = json!("251");
    doc["group"] = json!("1000");
    doc["points"] = json!(60);
    assert!(coll1.add(doc.dump()).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let mut res = search!(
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
        ["group"],
        10
    )
    .get();

    assert_eq!(1 as usize, res["grouped_hits"][0]["group_key"].size());
    assert_eq!("249", res["grouped_hits"][0]["group_key"][0].s());
    assert_eq!(2 as usize, res["grouped_hits"][0]["hits"].size());
}

#[test]
fn RepeatedFieldNameGroupHitCount() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("brand", field_types::STRING, true, true),
        field!("colors", field_types::STRING, true, false),
    ];

    let coll2 = env.create_collection("coll2", 1, &fields, "").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("foobar");
    doc["brand"] = json!("Omega");
    doc["colors"] = json!("foo");

    assert!(coll2.add(doc.dump()).ok());

    let mut res = search!(
        coll2,
        "f",
        ["title", "colors"],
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brand"],
        2
    )
    .get();

    assert_eq!(1 as usize, res["grouped_hits"].size());
    assert_eq!(1, res["grouped_hits"][0]["found"].i());
}

#[test]
fn ControlMissingValues() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> = vec![field!("brand", field_types::STRING, true, true)];

    let coll2 = env.create_collection("coll2", 1, &fields, "").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["brand"] = json!("Omega");
    assert!(coll2.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["brand"] = json!(Value::Null);
    assert!(coll2.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["brand"] = json!(Value::Null);
    assert!(coll2.add(doc.dump()).ok());

    doc["id"] = json!("3");
    doc["brand"] = json!("Omega");
    assert!(coll2.add(doc.dump()).ok());

    // disable null value aggregation

    let mut res = search!(
        coll2,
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brand"],
        2,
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
        true,
        false
    )
    .get();

    assert_eq!(3 as usize, res["grouped_hits"].size());
    assert_eq!("Omega", res["grouped_hits"][0]["group_key"][0].s());
    assert_eq!(2 as usize, res["grouped_hits"][0]["hits"].size());

    assert_eq!(0 as usize, res["grouped_hits"][1]["group_key"].size());
    assert_eq!(1 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("2", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    assert_eq!(0 as usize, res["grouped_hits"][2]["group_key"].size());
    assert_eq!(1 as usize, res["grouped_hits"][2]["hits"].size());
    assert_eq!("1", res["grouped_hits"][2]["hits"][0]["document"]["id"].s());

    // with null value aggregation (default)
    res = search!(
        coll2,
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brand"],
        2,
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
        true,
        true
    )
    .get();

    assert_eq!(2 as usize, res["grouped_hits"].size());

    assert_eq!("Omega", res["grouped_hits"][0]["group_key"][0].s());
    assert_eq!(2 as usize, res["grouped_hits"][0]["hits"].size());

    assert_eq!(0 as usize, res["grouped_hits"][1]["group_key"].size());
    assert_eq!(2 as usize, res["grouped_hits"][1]["hits"].size());
}

#[test]
fn SkipFieldValidation() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("brand", field_types::STRING, true, true), field!("category", field_types::STRING, true, true)];

    let coll2 = env.create_collection("coll2", 1, &fields, "").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["brand"] = json!("Omega");
    doc["category"] = json!("Shoes");
    assert!(coll2.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["brand"] = json!("Alpha");
    doc["category"] = json!("Electronics");
    assert!(coll2.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["brand"] = json!("Omega");
    doc["category"] = json!("Shoes");
    assert!(coll2.add(doc.dump()).ok());

    let mut validate_field_names = false;

    let mut res_op = search!(
        coll2,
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brandx"],
        2,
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
        10,
        false,
        validate_field_names
    );

    assert!(res_op.ok(), "{}", res_op.error());
    let mut res = res_op.get();
    assert_eq!(0, res["found_docs"].i());
    assert_eq!(0, res["found"].i());
    assert_eq!(0 as usize, res["grouped_hits"].size());

    // only one of the two group by fields are found
    res_op = search!(
        coll2,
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brandx", "category"],
        2,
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
        10,
        false,
        validate_field_names
    );

    assert!(res_op.ok(), "{}", res_op.error());
    res = res_op.get();

    assert_eq!(3, res["found_docs"].i());
    assert_eq!(2, res["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"].size());

    // with validate_field_names
    validate_field_names = true.clone();

    res_op = search!(
        coll2,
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brandx", "category"],
        2,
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
        10,
        false,
        validate_field_names
    );

    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `brandx` in the schema.", res_op.error());
}

#[test]
fn SortingOnGroupCount() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_group_found", "DESC")];

    let mut res = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
        sort_fields,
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
        ["size"],
        2
    )
    .get();

    assert_eq!(12, res["found_docs"].i());
    assert_eq!(3, res["found"].i());
    assert_eq!(3 as usize, res["grouped_hits"].size());

    assert_eq!(10, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(7, res["grouped_hits"][0]["found"].i());

    assert_eq!(12, res["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(3, res["grouped_hits"][1]["found"].i());

    assert_eq!(11, res["grouped_hits"][2]["group_key"][0].i());
    assert_eq!(2, res["grouped_hits"][2]["found"].i());

    //search in asc order

    let mut sort_fields2: Vec<SortBy> = vec![sort_by("_group_found", "ASC")];

    let mut res2 = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
        sort_fields2,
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
        ["size"],
        2
    )
    .get();

    assert_eq!(12, res2["found_docs"].i());
    assert_eq!(3, res2["found"].i());
    assert_eq!(3 as usize, res2["grouped_hits"].size());

    assert_eq!(11, res2["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(2, res2["grouped_hits"][0]["found"].i());

    assert_eq!(12, res2["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(3, res2["grouped_hits"][1]["found"].i());

    assert_eq!(10, res2["grouped_hits"][2]["group_key"][0].i());
    assert_eq!(7, res2["grouped_hits"][2]["found"].i());
}

#[test]
fn SortingMoreThanMaxTopsterSize() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("brand", field_types::STRING, true, true),
        field!("size", field_types::INT32, true, false),
        field!("colors", field_types::STRING, true, false),
        field!("rating", field_types::FLOAT, true, false),
    ];

    let coll3 = env.create_collection("coll3", 4, &fields, "rating").get();

    for i in 0..150 {
        let mut group_id = i;
        for j in 0..4 {
            let mut doc = json!({});
            doc["title"] = json!("Omega Casual Poplin Shirt");
            doc["brand"] = json!("Omega");
            doc["size"] = json!(group_id);
            doc["colors"] = json!("blue");
            doc["rating"] = json!(4.5);

            assert!(coll3.add(doc.dump()).ok());
        }
    }

    for i in 150..250 {
        let mut group_id = i;
        for j in 0..3 {
            let mut doc = json!({});
            doc["title"] = json!("Beta Casual Poplin Shirt");
            doc["brand"] = json!("Beta");
            doc["size"] = json!(group_id);
            doc["colors"] = json!("white");
            doc["rating"] = json!(4.3);

            assert!(coll3.add(doc.dump()).ok());
        }
    }

    for i in 250..300 {
        let mut group_id = i;
        for j in 0..2 {
            let mut doc = json!({});
            doc["title"] = json!("Zeta Casual Poplin Shirt");
            doc["brand"] = json!("Zeta");
            doc["size"] = json!(group_id);
            doc["colors"] = json!("red");
            doc["rating"] = json!(4.6);

            assert!(coll3.add(doc.dump()).ok());
        }
    }

    //first search in desc order
    let mut sort_fields: Vec<SortBy> = vec![sort_by("_group_found", "DESC")];

    let mut res = search!(
        coll3,
        "*",
        EMPTY,
        "",
        ["brand"],
        sort_fields,
        [0],
        100,
        2,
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
        ["size"],
        2
    )
    .get();

    assert_eq!(1000, res["found_docs"].i());
    assert_eq!(300, res["found"].i());
    assert_eq!(100 as usize, res["grouped_hits"].size());

    assert_eq!(4, res["grouped_hits"][4]["found"].i());

    assert_eq!(3, res["grouped_hits"][50]["found"].i());

    assert_eq!(3, res["grouped_hits"][99]["found"].i());

    res = search!(
        coll3,
        "*",
        EMPTY,
        "",
        ["brand"],
        sort_fields,
        [0],
        100,
        3,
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
        ["size"],
        2
    )
    .get();

    assert_eq!(1000, res["found_docs"].i());
    assert_eq!(300, res["found"].i());
    assert_eq!(100 as usize, res["grouped_hits"].size());

    assert_eq!(3, res["grouped_hits"][4]["found"].i());

    assert_eq!(3, res["grouped_hits"][4]["found"].i());

    assert_eq!(2, res["grouped_hits"][50]["found"].i());

    assert_eq!(2, res["grouped_hits"][99]["found"].i());

    //search in asc order

    let mut sort_fields2: Vec<SortBy> = vec![sort_by("_group_found", "ASC")];

    let mut res2 = search!(
        coll3,
        "*",
        EMPTY,
        "",
        ["brand"],
        sort_fields2,
        [0],
        100,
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
        ["size"],
        2
    )
    .get();

    assert_eq!(1000, res2["found_docs"].i());
    assert_eq!(300, res2["found"].i());
    assert_eq!(100 as usize, res2["grouped_hits"].size());

    assert_eq!(2, res2["grouped_hits"][0]["found"].i());

    assert_eq!(2, res2["grouped_hits"][1]["found"].i());

    assert_eq!(3, res2["grouped_hits"][50]["found"].i());

    assert_eq!(3, res2["grouped_hits"][99]["found"].i());

    res2 = search!(
        coll3,
        "*",
        EMPTY,
        "",
        ["brand"],
        sort_fields2,
        [0],
        100,
        2,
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
        ["size"],
        2
    )
    .get();

    assert_eq!(1000, res2["found_docs"].i());
    assert_eq!(300, res2["found"].i());
    assert_eq!(100 as usize, res2["grouped_hits"].size());

    assert_eq!(3, res2["grouped_hits"][0]["found"].i());

    assert_eq!(3, res2["grouped_hits"][1]["found"].i());

    assert_eq!(4, res2["grouped_hits"][50]["found"].i());

    assert_eq!(4, res2["grouped_hits"][99]["found"].i());
}

#[test]
fn GroupSortingWithoutGroupingFields() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut sort_fields: Vec<SortBy> = vec![sort_by("_group_found", "DESC")];

    let mut res = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand"],
        sort_fields,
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
        EMPTY
    );

    assert_eq!(res.ok(), false);
    assert_eq!(res.error(), "group_by parameters should not be empty when using sort_by group_found");
}

#[test]
fn SkipToReverseGroupBy() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> = vec![field!("brand", field_types::STRING, true, true)];

    let coll2 = env.create_collection("coll2", 1, &fields, "").get();

    let mut doc = json!({});

    doc["id"] = json!("0");
    doc["brand"] = json!(Value::Null);
    assert!(coll2.add(doc.dump()).ok());

    let mut res = search!(
        coll2,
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brand"],
        2,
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
        true,
        false
    )
    .get();

    assert_eq!(1 as usize, res["grouped_hits"].size());

    assert_eq!(0 as usize, res["grouped_hits"][0]["group_key"].size());
    assert_eq!(1 as usize, res["grouped_hits"][0]["hits"].size());
    assert_eq!("0", res["grouped_hits"][0]["hits"][0]["document"]["id"].s());

    doc["id"] = json!("1");
    doc["brand"] = json!("adidas");
    assert!(coll2.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["brand"] = json!("puma");
    assert!(coll2.add(doc.dump()).ok());

    doc["id"] = json!("3");
    doc["brand"] = json!(Value::Null);
    assert!(coll2.add(doc.dump()).ok());

    doc["id"] = json!("4");
    doc["brand"] = json!("nike");
    assert!(coll2.add(doc.dump()).ok());

    res = search!(
        coll2,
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brand"],
        2,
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
        true,
        false
    )
    .get();

    assert_eq!(5 as usize, res["grouped_hits"].size());

    assert_eq!("nike", res["grouped_hits"][0]["group_key"][0].s());
    assert_eq!(1 as usize, res["grouped_hits"][0]["hits"].size());

    assert_eq!(0 as usize, res["grouped_hits"][1]["group_key"].size());
    assert_eq!(1 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("3", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    assert_eq!("puma", res["grouped_hits"][2]["group_key"][0].s());
    assert_eq!(1 as usize, res["grouped_hits"][2]["hits"].size());

    assert_eq!("adidas", res["grouped_hits"][3]["group_key"][0].s());
    assert_eq!(1 as usize, res["grouped_hits"][3]["hits"].size());

    assert_eq!(0 as usize, res["grouped_hits"][4]["group_key"].size());
    assert_eq!(1 as usize, res["grouped_hits"][4]["hits"].size());
    assert_eq!("0", res["grouped_hits"][4]["hits"][0]["document"]["id"].s());

    res = search!(
        coll2,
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
        5,
        "",
        10,
        EMPTY,
        EMPTY,
        ["brand"],
        2,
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
        true,
        true
    )
    .get();

    assert_eq!(4 as usize, res["grouped_hits"].size());

    assert_eq!("nike", res["grouped_hits"][0]["group_key"][0].s());
    assert_eq!(1 as usize, res["grouped_hits"][0]["hits"].size());

    assert_eq!(0 as usize, res["grouped_hits"][1]["group_key"].size());
    assert_eq!(2 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("3", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());

    assert_eq!("puma", res["grouped_hits"][2]["group_key"][0].s());
    assert_eq!(1 as usize, res["grouped_hits"][2]["hits"].size());
}

#[test]
fn GroupByMultipleFacetFields() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut res = search!(
        coll_group,
        "*",
        EMPTY,
        "",
        ["brand", "colors"],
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
        ["size"],
        2
    )
    .get();

    assert_eq!(12, res["found_docs"].i());
    assert_eq!(3, res["found"].i());
    assert_eq!(3 as usize, res["grouped_hits"].size());
    assert_eq!(11, res["grouped_hits"][0]["group_key"][0].i());

    assert_eq!(2, res["grouped_hits"][0]["found"].i());
    assert_float_eq(4.8, res["grouped_hits"][0]["hits"][0]["document"]["rating"].f());
    assert_eq!(11, res["grouped_hits"][0]["hits"][0]["document"]["size"].i());
    assert_eq!("5", res["grouped_hits"][0]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.3, res["grouped_hits"][0]["hits"][1]["document"]["rating"].f());
    assert_eq!("1", res["grouped_hits"][0]["hits"][1]["document"]["id"].s());

    assert_eq!(7, res["grouped_hits"][1]["found"].i());
    assert_float_eq(4.8, res["grouped_hits"][1]["hits"][0]["document"]["rating"].f());
    assert_eq!("4", res["grouped_hits"][1]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.6, res["grouped_hits"][1]["hits"][1]["document"]["rating"].f());
    assert_eq!("3", res["grouped_hits"][1]["hits"][1]["document"]["id"].s());

    assert_eq!(3, res["grouped_hits"][2]["found"].i());
    assert_float_eq(4.6, res["grouped_hits"][2]["hits"][0]["document"]["rating"].f());
    assert_eq!("2", res["grouped_hits"][2]["hits"][0]["document"]["id"].s());
    assert_float_eq(4.4, res["grouped_hits"][2]["hits"][1]["document"]["rating"].f());
    assert_eq!("8", res["grouped_hits"][2]["hits"][1]["document"]["id"].s());

    assert_eq!("brand", res["facet_counts"][0]["field_name"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Beta", res["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("Omega", res["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("Xorp", res["facet_counts"][0]["counts"][2]["value"].s());

    assert_eq!(1, res["facet_counts"][0]["counts"][3]["count"]);
    assert_eq!("Zeta", res["facet_counts"][0]["counts"][3]["value"].s());

    assert_eq!("colors", res["facet_counts"][1]["field_name"].s());

    assert_eq!(3, res["facet_counts"][1]["counts"][0]["count"]);
    assert_eq!("blue", res["facet_counts"][1]["counts"][0]["value"].s());

    assert_eq!(3, res["facet_counts"][1]["counts"][1]["count"]);
    assert_eq!("white", res["facet_counts"][1]["counts"][1]["value"].s());

    assert_eq!(1, res["facet_counts"][1]["counts"][2]["count"]);
    assert_eq!("red", res["facet_counts"][1]["counts"][2]["value"].s());
}

#[test]
fn GroupByMultipleFacetFieldsWithFilter() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut res = search!(
        coll_group,
        "*",
        EMPTY,
        "size:>10",
        ["colors", "brand"],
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
        ["size"],
        2
    )
    .get();

    assert_eq!(5, res["found_docs"].i());
    assert_eq!(2, res["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"].size());

    assert_eq!(11, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(2, res["grouped_hits"][0]["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"][0]["hits"].size());
    assert_eq!("5", res["grouped_hits"][0]["hits"][0]["document"]["id"]);
    assert_float_eq(4.8, res["grouped_hits"][0]["hits"][0]["document"]["rating"].f());
    assert_eq!("1", res["grouped_hits"][0]["hits"][1]["document"]["id"]);
    assert_float_eq(4.3, res["grouped_hits"][0]["hits"][1]["document"]["rating"].f());

    assert_eq!(12, res["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(3, res["grouped_hits"][1]["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("2", res["grouped_hits"][1]["hits"][0]["document"]["id"]);
    assert_float_eq(4.6, res["grouped_hits"][1]["hits"][0]["document"]["rating"].f());
    assert_eq!("8", res["grouped_hits"][1]["hits"][1]["document"]["id"]);
    assert_float_eq(4.4, res["grouped_hits"][1]["hits"][1]["document"]["rating"].f());

    assert_eq!("colors", res["facet_counts"][0]["field_name"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("blue", res["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(2, res["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("white", res["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(1, res["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("red", res["facet_counts"][0]["counts"][2]["value"].s());

    assert_eq!("brand", res["facet_counts"][1]["field_name"].s());

    assert_eq!(2, res["facet_counts"][1]["counts"][0]["count"]);
    assert_eq!("Beta", res["facet_counts"][1]["counts"][0]["value"].s());

    assert_eq!(2, res["facet_counts"][1]["counts"][1]["count"]);
    assert_eq!("Omega", res["facet_counts"][1]["counts"][1]["value"].s());

    assert_eq!(1, res["facet_counts"][1]["counts"][2]["count"]);
    assert_eq!("Xorp", res["facet_counts"][1]["counts"][2]["value"].s());
}

#[test]
fn GroupByMultipleFacetFieldsWithPinning() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut res = search!(
        coll_group,
        "*",
        EMPTY,
        "size:>10",
        ["colors", "brand"],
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
        ["3:1,4:2"],
        EMPTY,
        ["size"],
        2
    )
    .get();

    assert_eq!(5, res["found_docs"].i());
    assert_eq!(3, res["found"].i());
    assert_eq!(3 as usize, res["grouped_hits"].size());

    assert_eq!(10, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(2 as usize, res["grouped_hits"][0]["hits"].size());
    assert_eq!("3", res["grouped_hits"][0]["hits"][0]["document"]["id"]);
    assert_float_eq(4.6, res["grouped_hits"][0]["hits"][0]["document"]["rating"].f());
    assert_eq!("4", res["grouped_hits"][0]["hits"][1]["document"]["id"]);
    assert_float_eq(4.8, res["grouped_hits"][0]["hits"][1]["document"]["rating"].f());

    assert_eq!(11, res["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(2 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("5", res["grouped_hits"][1]["hits"][0]["document"]["id"]);
    assert_float_eq(4.8, res["grouped_hits"][1]["hits"][0]["document"]["rating"].f());
    assert_eq!("1", res["grouped_hits"][1]["hits"][1]["document"]["id"]);
    assert_float_eq(4.3, res["grouped_hits"][1]["hits"][1]["document"]["rating"].f());

    assert_eq!(12, res["grouped_hits"][2]["group_key"][0].i());
    assert_eq!(3, res["grouped_hits"][2]["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"][2]["hits"].size());
    assert_eq!("2", res["grouped_hits"][2]["hits"][0]["document"]["id"]);
    assert_float_eq(4.6, res["grouped_hits"][2]["hits"][0]["document"]["rating"].f());
    assert_eq!("8", res["grouped_hits"][2]["hits"][1]["document"]["id"]);
    assert_float_eq(4.4, res["grouped_hits"][2]["hits"][1]["document"]["rating"].f());

    assert_eq!("colors", res["facet_counts"][0]["field_name"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("blue", res["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(3, res["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("white", res["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(1, res["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("red", res["facet_counts"][0]["counts"][2]["value"].s());

    assert_eq!("brand", res["facet_counts"][1]["field_name"].s());

    assert_eq!(3, res["facet_counts"][1]["counts"][0]["count"]);
    assert_eq!("Beta", res["facet_counts"][1]["counts"][0]["value"].s());

    assert_eq!(3, res["facet_counts"][1]["counts"][1]["count"]);
    assert_eq!("Omega", res["facet_counts"][1]["counts"][1]["value"].s());

    assert_eq!(1, res["facet_counts"][1]["counts"][2]["count"]);
    assert_eq!("Xorp", res["facet_counts"][1]["counts"][2]["value"].s());
}

#[test]
fn GroupByPinnedHitsOrder() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut res = search!(
        coll_group,
        "*",
        ["title"],
        "size:=[12,11]",
        EMPTY,
        EMPTY,
        [0],
        50,
        0,
        NOT_SET,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        1,
        ["6:1,1:2"],
        EMPTY,
        ["size"],
        1
    )
    .get();

    assert_eq!(4, res["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"].size());

    assert_eq!(12, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(1 as usize, res["grouped_hits"][0]["hits"].size());
    assert_eq!("6", res["grouped_hits"][0]["hits"][0]["document"]["id"]);

    assert_eq!(11, res["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(1 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("1", res["grouped_hits"][1]["hits"][0]["document"]["id"]);

    // with group limit 2
    res = search!(
        coll_group,
        "*",
        ["title"],
        "size:=[12,11]",
        EMPTY,
        EMPTY,
        [0],
        50,
        0,
        NOT_SET,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        1,
        ["6:1,1:2"],
        EMPTY,
        ["size"],
        2
    )
    .get();

    assert_eq!(4, res["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"].size());
    assert_eq!(12, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(2 as usize, res["grouped_hits"][0]["hits"].size());
    assert_eq!("6", res["grouped_hits"][0]["hits"][0]["document"]["id"]);
    assert_eq!("2", res["grouped_hits"][0]["hits"][1]["document"]["id"]);

    assert_eq!(11, res["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(2 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("1", res["grouped_hits"][1]["hits"][0]["document"]["id"]);
    assert_eq!("5", res["grouped_hits"][1]["hits"][1]["document"]["id"]);

    //try with pinned hits in other order
    res = search!(
        coll_group,
        "*",
        ["title"],
        "size:=[12,11]",
        EMPTY,
        EMPTY,
        [0],
        50,
        0,
        NOT_SET,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        1,
        ["5:1,8:2"],
        EMPTY,
        ["size"],
        1
    )
    .get();

    assert_eq!(4, res["found"].i());
    assert_eq!(2 as usize, res["grouped_hits"].size());

    assert_eq!(11, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(1 as usize, res["grouped_hits"][0]["hits"].size());
    assert_eq!("5", res["grouped_hits"][0]["hits"][0]["document"]["id"]);

    assert_eq!(12, res["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(1 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("8", res["grouped_hits"][1]["hits"][0]["document"]["id"]);

    //random order
    res = search!(
        coll_group,
        "*",
        ["title"],
        "size:=[12,11,10]",
        EMPTY,
        EMPTY,
        [0],
        50,
        0,
        NOT_SET,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        1,
        ["5:1,8:2,0:3"],
        EMPTY,
        ["size"],
        1
    )
    .get();

    assert_eq!(6, res["found"].i());
    assert_eq!(3 as usize, res["grouped_hits"].size());

    assert_eq!(11, res["grouped_hits"][0]["group_key"][0].i());
    assert_eq!(1 as usize, res["grouped_hits"][0]["hits"].size());
    assert_eq!("5", res["grouped_hits"][0]["hits"][0]["document"]["id"]);

    assert_eq!(12, res["grouped_hits"][1]["group_key"][0].i());
    assert_eq!(1 as usize, res["grouped_hits"][1]["hits"].size());
    assert_eq!("8", res["grouped_hits"][1]["hits"][0]["document"]["id"]);

    assert_eq!(10, res["grouped_hits"][2]["group_key"][0].i());
    assert_eq!(1 as usize, res["grouped_hits"][2]["hits"].size());
    assert_eq!("0", res["grouped_hits"][2]["hits"][0]["document"]["id"]);
}

#[test]
fn GroupByPerPage() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false, false), field!("id", field_types::STRING, true, true)];

    let fabric = env.create_collection("fabric", 1, &fields, "").get();

    let mut doc = json!({});

    doc["id"] = json!("1001");
    doc["name"] = json!("Cotton");
    assert!(fabric.add(doc.dump()).ok());

    doc["id"] = json!("1002");
    doc["name"] = json!("Nylon");
    assert!(fabric.add(doc.dump()).ok());

    doc["id"] = json!("1003");
    doc["name"] = json!("Polyester");
    assert!(fabric.add(doc.dump()).ok());

    doc["id"] = json!("1004");
    doc["name"] = json!("Linen");
    assert!(fabric.add(doc.dump()).ok());

    doc["id"] = json!("1005");
    doc["name"] = json!("Silk");
    assert!(fabric.add(doc.dump()).ok());

    fields = vec![
        field!("name", field_types::STRING, false, false),
        field!("fabric_id", field_types::STRING, true, false, true, "", -1, -1, false, 0, 0, cosine, "fabric.id"),
        field!("size", field_types::STRING, false, false),
    ];

    let garments = env.create_collection("garments", 1, &fields, "").get();

    let mut doc2 = json!({});

    doc2["name"] = json!("Tshirt");
    doc2["fabric_id"] = json!("1001");
    doc2["size"] = json!("Medium");
    assert!(garments.add(doc2.dump()).ok());

    doc2["name"] = json!("Tshirt");
    doc2["fabric_id"] = json!("1003");
    doc2["size"] = json!("Large");
    assert!(garments.add(doc2.dump()).ok());

    doc2["name"] = json!("Shirt");
    doc2["fabric_id"] = json!("1004");
    doc2["size"] = json!("Xtra Large");
    assert!(garments.add(doc2.dump()).ok());

    doc2["name"] = json!("Trouser");
    doc2["fabric_id"] = json!("1002");
    doc2["size"] = json!("Small");
    assert!(garments.add(doc2.dump()).ok());

    doc2["name"] = json!("Veshti");
    doc2["fabric_id"] = json!("1005");
    doc2["size"] = json!("Free");
    assert!(garments.add(doc2.dump()).ok());

    doc2["name"] = json!("Shorts");
    doc2["fabric_id"] = json!("1002");
    doc2["size"] = json!("Medium");
    assert!(garments.add(doc2.dump()).ok());

    doc2["name"] = json!("Shirt");
    doc2["fabric_id"] = json!("1005");
    doc2["size"] = json!("Large");
    assert!(garments.add(doc2.dump()).ok());

    //limit per page to 4
    let mut res = search!(
        garments,
        "*",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        4,
        1,
        NOT_SET,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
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
        ["fabric_id"],
        1
    )
    .get();

    assert_eq!(5, res["found"].i());
    assert_eq!(4 as usize, res["grouped_hits"].size());
    assert_eq!(7, res["found_docs"].i());

    assert_eq!("1005", res["grouped_hits"][0]["group_key"][0]);
    assert_eq!("1002", res["grouped_hits"][1]["group_key"][0]);
    assert_eq!("1004", res["grouped_hits"][2]["group_key"][0]);
    assert_eq!("1003", res["grouped_hits"][3]["group_key"][0]);

    //per page 10
    res = search!(
        garments,
        "*",
        ["name"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        NOT_SET,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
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
        ["fabric_id"],
        1
    )
    .get();

    assert_eq!(5, res["found"].i());
    assert_eq!(5 as usize, res["grouped_hits"].size());
    assert_eq!(7, res["found_docs"].i());

    assert_eq!("1005", res["grouped_hits"][0]["group_key"][0]);
    assert_eq!("1002", res["grouped_hits"][1]["group_key"][0]);
    assert_eq!("1004", res["grouped_hits"][2]["group_key"][0]);
    assert_eq!("1003", res["grouped_hits"][3]["group_key"][0]);
    assert_eq!("1001", res["grouped_hits"][4]["group_key"][0]);
}

#[test]
fn GroupByWithSplitJoinTokens() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false, false), field!("product_id", field_types::STRING, true, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});

    doc["product_id"] = json!("1001");
    doc["name"] = json!("Yes Correct");
    assert!(coll1.add(doc.dump()).ok());

    doc["product_id"] = json!("1002");
    doc["name"] = json!("Yes Correcting");
    assert!(coll1.add(doc.dump()).ok());

    doc["product_id"] = json!("1003");
    doc["name"] = json!("Yes Correcter");
    assert!(coll1.add(doc.dump()).ok());

    doc["product_id"] = json!("1004");
    doc["name"] = json!("No Correctible");
    assert!(coll1.add(doc.dump()).ok());

    doc["product_id"] = json!("1005");
    doc["name"] = json!("No Correction");
    assert!(coll1.add(doc.dump()).ok());

    let mut res = search!(
        coll1,
        "yescorrect",
        ["name"],
        "",
        ["product_id"],
        EMPTY,
        [2],
        10,
        1,
        NOT_SET,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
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
        ["product_id"],
        1
    )
    .get();

    assert_eq!(1, res["found"].i());
    assert_eq!(1 as usize, res["grouped_hits"].size());
    assert_eq!(1, res["found_docs"].i());
}

#[test]
fn GroupByWithEmptyValue() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("product_id", field_types::STRING, false, false),
        field!("categories", field_types::STRING_ARRAY, true, true),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});

    doc["product_id"] = json!("1001");
    doc["categories"] = json!(json!(["ALPHA1"]));
    assert!(coll1.add(doc.dump()).ok());

    doc["product_id"] = json!("1002");
    doc["categories"] = json!(json!(["ALPHA2", ""]));
    assert!(coll1.add(doc.dump()).ok());

    doc["product_id"] = json!("1003");
    doc["categories"] = json!(json!(["ALPHA3"]));
    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(
        coll1,
        "alpha",
        ["categories"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        NOT_SET,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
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
        ["categories"],
        1
    );
    assert!(res_op.ok(), "{}", res_op.error());
    let mut res = res_op.get();

    assert_eq!(3, res["found"].i());
    assert_eq!(3 as usize, res["grouped_hits"].size());
    assert_eq!(3, res["found_docs"].i());
}

#[test]
fn GroupByWithCommaValue() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut fields: Vec<F> = vec![
        field!("product_id", field_types::STRING, false, false),
        field!("categories", field_types::STRING_ARRAY, true, true),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});

    doc["product_id"] = json!("1000");
    doc["categories"] = json!(json!(["ABC-DEF::4d03f::12.9519282285608,77.6062222810736"]));
    assert!(coll1.add(doc.dump()).ok());

    doc["product_id"] = json!("1000");
    doc["categories"] = json!(json!(["DEF-GHI::4d03f::12.9519282285608,77.6062222810736"]));
    assert!(coll1.add(doc.dump()).ok());

    doc["product_id"] = json!("1000");
    doc["categories"] = json!(json!(["GHI-JKL::4d03f::12.9519282285608,77.6062222810736"]));
    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(
        coll1,
        "1000",
        ["product_id"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        NOT_SET,
        [true],
        Index::DROP_TOKENS_THRESHOLD,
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
        ["categories"],
        1
    );
    assert!(res_op.ok(), "{}", res_op.error());
    let mut res = res_op.get();

    assert_eq!(3, res["found"].i());
    assert_eq!(3 as usize, res["grouped_hits"].size());
    assert_eq!(3, res["found_docs"].i());
}

#[test]
fn SortByEval() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "collection",
                "fields": [
                    {"name": "deduplicator", "type": "string", "facet": true, "optional": true},
                    {"name": "offer", "type": "object", "optional": true},
                    {"name": "offer._id", "type": "string", "optional": true},
                    {"name": "offer.price", "type": "float", "sort": true, "facet": true, "optional": true},
                    {"name": "category", "type": "string", "facet": true, "optional": true},
                    {"name": "subCategory", "type": "string", "facet": true, "optional": true},
                    {"name": "department", "type": "string", "facet": true, "optional": true},
                    {"name": "product", "type": "object", "optional": true},
                    {"name": "product.brand", "type": "string", "facet": true, "optional": true},
                    {"name": "collections", "type": "object", "optional": true},
                    {"name": "collections.names", "type": "string[]", "facet": true, "optional": true},
                    {"name": "offer.seller", "type": "object", "optional": true},
                    {"name": "offer.seller._id", "type": "string", "sort": true, "facet": true, "optional": true}
                ],
                "enable_nested_fields": true
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "deduplicator": "r_0NRwMuoO",
                "offer": {
                    "_id": "offer_r_0NRwMuoO",
                    "seller": {
                        "_id": "r_0NRwMuoO"
                    },
                    "price": 100
                },
                "category": "Test Category",
                "subCategory": "Test SubCategory",
                "department": "Test Department",
                "product": {
                    "brand": "Test Brand"
                },
                "collections": {
                    "names": [
                        "top-200-produtos"
                    ]
                }
            }"#,
        ),
        parse(
            r#"{
                "deduplicator": "ebhDVjRA2-",
                "offer": {
                    "_id": "offer_ebhDVjRA2-",
                    "seller": {
                        "_id": "ebhDVjRA2-"
                    },
                    "price": 100
                },
                "category": "Test Category",
                "subCategory": "Test SubCategory",
                "department": "Test Department",
                "product": {
                    "brand": "Test Brand"
                },
                "collections": {
                    "names": [
                        "top-200-produtos"
                    ]
                }
            }"#,
        ),
        parse(
            r#"{
                "deduplicator": "OMDZGUlnMh",
                "offer": {
                    "_id": "offer_OMDZGUlnMh",
                    "seller": {
                        "_id": "OMDZGUlnMh"
                    },
                    "price": 100
                },
                "category": "Test Category",
                "subCategory": "Test SubCategory",
                "department": "Test Department",
                "product": {
                    "brand": "Test Brand"
                },
                "collections": {
                    "names": [
                        "top-200-produtos"
                    ]
                }
            }"#,
        ),
        parse(
            r#"{
                "deduplicator": "iWYhaXHLuV",
                "offer": {
                    "_id": "offer_iWYhaXHLuV",
                    "seller": {
                        "_id": "iWYhaXHLuV"
                    },
                    "price": 100
                },
                "category": "Test Category",
                "subCategory": "Test SubCategory",
                "department": "Test Department",
                "product": {
                    "brand": "Test Brand"
                },
                "collections": {
                    "names": [
                        "top-200-produtos"
                    ]
                }
            }"#,
        ),
        parse(
            r#"{
                "deduplicator": "GcVpUulgN-",
                "offer": {
                    "_id": "offer_GcVpUulgN-",
                    "seller": {
                        "_id": "GcVpUulgN-"
                    },
                    "price": 100
                },
                "category": "Test Category",
                "subCategory": "Test SubCategory",
                "department": "Test Department",
                "product": {
                    "brand": "Test Brand"
                },
                "collections": {
                    "names": [
                        "top-200-produtos"
                    ]
                }
            }"#,
        ),
    ];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());

    let mut coll = collection_create_op.get();
    for json in documents.iter() {
        let mut add_op = coll.add(json.dump());
        if !add_op.ok() {}
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("collection")),
        (&*("q"), &*("*")),
        (&*("group_by"), &*("deduplicator")),
        (&*("group_limit"), &*("1")),
        (
            &*("filter_by"),
            &*("offer.seller._id:[r_0NRwMuoO,ebhDVjRA2-,OMDZGUlnMh,iWYhaXHLuV,GcVpUulgN-,hLDQv6xYTq,5N1kxAEtEi,wzJkWEpMQl,fHr7liahKk,HH8zOmY4Qg,Du4B3eYe-m,ZN-bR62Tdt,LisFdBlIPd,EB6Qp7Rzl0,LoVjFroRNF,cfemmOea2l,fe9V0IPrGN,OXFnytzfC1,ZsvMOt1kF_,jVelifFXKT,TGc8CRZyvv,XCS3jRwrH5,Dc337159LV,qfEi-OeU8A,7e6J3qkQjM,GailP9H-2y,WFjAhbf4gb,wEqE3L1vft,QcJF9-KXbp,-anlIuFtY-] && collections.names:=top-200-produtos"),
        ),
        (&*("facet_by"), &*("offer.seller._id,category,subCategory,department,product.brand,collections.names")),
        (
            &*("sort_by"),
            &*("_text_match:desc,_eval([(offer.seller._id:r_0NRwMuoO):30,(offer.seller._id:ebhDVjRA2-):30,(offer.seller._id:OMDZGUlnMh):30,(offer.seller._id:iWYhaXHLuV):30,(offer.seller._id:GcVpUulgN-):30,(offer.seller._id:hLDQv6xYTq):30,(offer.seller._id:5N1kxAEtEi):30,(offer.seller._id:wzJkWEpMQl):30,(offer.seller._id:fHr7liahKk):30,(offer.seller._id:HH8zOmY4Qg):30,(offer.seller._id:Du4B3eYe-m):30,(offer.seller._id:ZN-bR62Tdt):30,(offer.seller._id:LisFdBlIPd):30,(offer.seller._id:EB6Qp7Rzl0):30,(offer.seller._id:LoVjFroRNF):30,(offer.seller._id:cfemmOea2l):30,(offer.seller._id:fe9V0IPrGN):30,(offer.seller._id:OXFnytzfC1):30,(offer.seller._id:ZsvMOt1kF_):30,(offer.seller._id:jVelifFXKT):30,(offer.seller._id:TGc8CRZyvv):30,(offer.seller._id:XCS3jRwrH5):30,(offer.seller._id:Dc337159LV):30,(offer.seller._id:qfEi-OeU8A):30,(offer.seller._id:7e6J3qkQjM):30,(offer.seller._id:GailP9H-2y):30,(offer.seller._id:WFjAhbf4gb):30,(offer.seller._id:wEqE3L1vft):30,(offer.seller._id:QcJF9-KXbp):30,(offer.seller._id:-anlIuFtY-):30]):desc,offer.price:asc"),
        ),
    ]);

    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    // Validate top-level keys
    assert_eq!(5, res_obj["found"].i());
    assert_eq!(5, res_obj["found_docs"].i());
    assert_eq!(5, res_obj["out_of"].i());

    // Validate facet_counts
    assert!(res_obj["facet_counts"].is_array());
    assert_eq!(6 as usize, res_obj["facet_counts"].size());

    // Validate offer.seller._id facet
    assert_eq!("offer.seller._id", res_obj["facet_counts"][0]["field_name"]);
    assert_eq!(5 as usize, res_obj["facet_counts"][0]["counts"].size());
    assert_eq!(1, res_obj["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("r_0NRwMuoO", res_obj["facet_counts"][0]["counts"][0]["value"]);

    // Validate category facet
    assert_eq!("category", res_obj["facet_counts"][1]["field_name"]);
    assert_eq!(1 as usize, res_obj["facet_counts"][1]["counts"].size());
    assert_eq!(5, res_obj["facet_counts"][1]["counts"][0]["count"]);
    assert_eq!("Test Category", res_obj["facet_counts"][1]["counts"][0]["value"]);

    // Validate subCategory facet
    assert_eq!("subCategory", res_obj["facet_counts"][2]["field_name"]);
    assert_eq!(1 as usize, res_obj["facet_counts"][2]["counts"].size());
    assert_eq!(5, res_obj["facet_counts"][2]["counts"][0]["count"]);
    assert_eq!("Test SubCategory", res_obj["facet_counts"][2]["counts"][0]["value"]);

    // Validate department facet
    assert_eq!("department", res_obj["facet_counts"][3]["field_name"]);
    assert_eq!(1 as usize, res_obj["facet_counts"][3]["counts"].size());
    assert_eq!(5, res_obj["facet_counts"][3]["counts"][0]["count"]);
    assert_eq!("Test Department", res_obj["facet_counts"][3]["counts"][0]["value"]);

    // Validate product.brand facet
    assert_eq!("product.brand", res_obj["facet_counts"][4]["field_name"]);
    assert_eq!(1 as usize, res_obj["facet_counts"][4]["counts"].size());
    assert_eq!(5, res_obj["facet_counts"][4]["counts"][0]["count"]);
    assert_eq!("Test Brand", res_obj["facet_counts"][4]["counts"][0]["value"]);

    // Validate collections.names facet
    assert_eq!("collections.names", res_obj["facet_counts"][5]["field_name"]);
    assert_eq!(1 as usize, res_obj["facet_counts"][5]["counts"].size());
    assert_eq!(5, res_obj["facet_counts"][5]["counts"][0]["count"]);
    assert_eq!("top-200-produtos", res_obj["facet_counts"][5]["counts"][0]["value"]);

    // Validate grouped_hits
    assert_eq!(5 as usize, res_obj["grouped_hits"].size());

    for i in 0..res_obj["grouped_hits"].size() {
        let mut hit_group = res_obj["grouped_hits"][i].clone();
        assert_eq!(1, hit_group["found"].i());
        assert_eq!(1 as usize, hit_group["hits"].size());

        let mut document = hit_group["hits"][0]["document"].clone();
        assert_eq!("Test Category", document["category"].s());
        assert_eq!("Test SubCategory", document["subCategory"].s());
        assert_eq!("Test Department", document["department"].s());
        assert_eq!("Test Brand", document["product"]["brand"].s());
        assert_eq!("top-200-produtos", document["collections"]["names"][0].s());

        // Validate offer
        let mut offer = document["offer"].clone();
        assert_eq!(100, offer["price"].i());
        assert_eq!(document["deduplicator"].s(), offer["seller"]["_id"].s());
    }
}

#[test]
fn HighCardinalityField() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "coll",
                "fields": [
                    {"name": "facet_field", "type": "string", "facet": true}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for i in 0..400 {
        let mut doc = json!({});
        if i % 100 == 0 {
            doc["facet_field"] = json!("repeated_value");
        } else {
            doc["facet_field"] = json!((i).to_string());
        }
        let mut add_op = collection_create_op.get().add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("coll")),
        (&*("q"), &*("*")),
        (&*("group_by"), &*("facet_field")),
        (&*("group_limit"), &*("1")),
        (&*("page"), &*("7")),
        (&*("per_page"), &*("50")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(397, res_obj["found"]);
    assert_eq!(50 as usize, res_obj["grouped_hits"].size());

    req_params.insert(("page").to_string(), ("8").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(397, res_obj["found"]);
    assert_eq!(47 as usize, res_obj["grouped_hits"].size());

    req_params.insert(("page").to_string(), ("9").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(397, res_obj["found"]);
    assert_eq!(0 as usize, res_obj["grouped_hits"].size());
}

#[test]
fn InfixSearch() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "coll",
                "fields": [
                    {"name":"event_ticker","facet":true,"type":"string","infix":true},
                    {"name":"series_ticker","facet":true,"type":"string","infix":true},
                    {"name":"market_tickers","facet":false,"type":"string[]"}]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "event_ticker": "KXSECPRESSMENTION-25DEC13",
                "series_ticker": "KXSECPRESSMENTION",
                "market_tickers": ["KXSECPRESSMENTION-25DEC13-TX","KXSECPRESSMENTION-25DEC13-TA","KXSECPRESSMENTION-25DEC13-ENRG","KXSECPRESSMENTION-25DEC13-PUT","KXSECPRESSMENTION-25DEC13-GAZA","KXSECPRESSMENTION-25DEC13-CEN","KXSECPRESSMENTION-25DEC13-GA","KXSECPRESSMENTION-25DEC13-BR","KXSECPRESSMENTION-25DEC13-POW","KXSECPRESSMENTION-25DEC13-DEM","KXSECPRESSMENTION-25DEC13-JOB","KXSECPRESSMENTION-25DEC13-BID","KXSECPRESSMENTION-25DEC13-TAR","KXSECPRESSMENTION-25DEC13-AK","KXSECPRESSMENTION-25DEC13-DC","KXSECPRESSMENTION-25DEC13-AUT","KXSECPRESSMENTION-25DEC13-GET","KXSECPRESSMENTION-25DEC13-FED","KXSECPRESSMENTION-25DEC13-LABOR","KXSECPRESSMENTION-25DEC13-EP"]
            }"#,
        ),
        parse(
            r#"{
                "event_ticker": "KXSECPRESSMENTION-25OCT24",
                "series_ticker": "KXSECPRESSMENTION",
                "market_tickers": ["KXSECPRESSMENTION-25OCT24-GAZA","KXSECPRESSMENTION-25OCT24-TAR","KXSECPRESSMENTION-25OCT24-UKR","KXSECPRESSMENTION-25OCT24-CHINA","KXSECPRESSMENTION-25OCT24-ISRA","KXSECPRESSMENTION-25OCT24-IRAN","KXSECPRESSMENTION-25OCT24-FUNE","KXSECPRESSMENTION-25OCT24-DRUG","KXSECPRESSMENTION-25OCT24-STU","KXSECPRESSMENTION-25OCT24-FD"]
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
        (&*("collection"), &*("coll")),
        (&*("q"), &*("kxsecpress")),
        (&*("query_by"), &*("event_ticker,series_ticker,market_tickers")),
        (&*("infix"), &*("always,always,off")),
        (&*("group_by"), &*("series_ticker")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    assert_eq!(1, res_obj["found"]);
    assert_eq!(2, res_obj["found_docs"]);

    assert_eq!(1 as usize, res_obj["grouped_hits"].size());
    assert_eq!(2, res_obj["grouped_hits"][0]["found"]);
    assert_eq!(1 as usize, res_obj["grouped_hits"][0]["group_key"].size());
    assert_eq!("KXSECPRESSMENTION", res_obj["grouped_hits"][0]["group_key"][0]);
    assert_eq!(2 as usize, res_obj["grouped_hits"][0]["hits"].size());

    assert_eq!("1", res_obj["grouped_hits"][0]["hits"][0]["document"]["id"]);
    assert_eq!("0", res_obj["grouped_hits"][0]["hits"][1]["document"]["id"]);
}

#[test]
fn GroupMaxCandidates() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "coll",
                "fields": [
                    {"name": "facet_field", "type": "string", "facet": true}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for i in 0..1000 {
        let mut doc = json!({});
        if i % 100 == 0 {
            doc["facet_field"] = json!("repeated_value");
        } else {
            doc["facet_field"] = json!((i).to_string());
        }
        let mut add_op = collection_create_op.get().add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("coll")),
        (&*("q"), &*("*")),
        (&*("group_by"), &*("facet_field")),
        (&*("group_limit"), &*("1")),
        (&*("per_page"), &*("50")),
        (&*("page"), &*("1")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut res_obj = parse(&json_res);
    // Deviation: v31 estimates 986 groups here (LogLog-Beta); the count is exact.
    assert_eq!(991, res_obj["found"]);

    req_params.insert(("page").to_string(), ("19").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    // Deviation: v31 estimates 986 groups here (LogLog-Beta); the count is exact.
    assert_eq!(991, res_obj["found"]);
    assert_eq!(50 as usize, res_obj["grouped_hits"].size());

    req_params.insert(("page").to_string(), ("20").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    // Actual `found` count is returned when we get to the last page.
    assert_eq!(991, res_obj["found"]);
    assert_eq!(41 as usize, res_obj["grouped_hits"].size());

    req_params = params(&[
        (&*("collection"), &*("coll")),
        (&*("q"), &*("*")),
        (&*("group_by"), &*("facet_field")),
        (&*("group_limit"), &*("1")),
        (&*("group_max_candidates"), &*("1000")),
        (&*("per_page"), &*("50")),
        (&*("page"), &*("1")),
    ]);
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    res_obj = parse(&json_res);
    assert_eq!(991, res_obj["found"]);
}

#[test]
fn GroupByWithFilterBy() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "coll",
                "fields": [
                    {"name":"field1","facet":true,"type":"string"},
                    {"name":"field2","facet":true,"type":"string", "optional": true}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![parse(r#"{"field1": "A"}"#), parse(r#"{"field1": "B"}"#)];

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for json in documents.iter() {
        let mut add_op = collection_create_op.get().add(json.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut req_params = params(&[
        (&*("collection"), &*("coll")),
        (&*("q"), &*("*")),
        (&*("group_by"), &*("field1,field2")),
        (&*("group_limit"), &*("1")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
}

#[test]
fn CompositeGroupSecondPassUsesExactGroupKeys() {
    let env = Env::new();
    let mut coll_group = setup(&env);
    let store = ();

    let mut schema_json = parse(
        r#"{
                "name": "composite_group_allowlist",
                "fields": [
                    {"name": "text", "type": "string"},
                    {"name": "company", "type": "string", "facet": true},
                    {"name": "title", "type": "string", "facet": true},
                    {"name": "status", "type": "string", "facet": true},
                    {"name": "bucket", "type": "string", "facet": true}
                ]
            }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut collection = collection_create_op.get();

    // This ordering makes the top 250 groups contain every company and title value independently. A second-pass
    // filter that loses the (company, title) pairing therefore expands to all 1024 groups.
    for group_index in 0..1024 {
        let mut company = group_index % 32;
        let mut title = ((group_index / 32) + company) % 32;
        for document_index in 0..2 {
            let mut document = json!({"text": "match", "company": format!("{}{}", "company_", (company).to_string()), "title": format!("{}{}", "title_", (title).to_string()), "status": "published", "bucket": "all"});
            assert!(collection.add(document.dump()).ok());
        }
    }

    let mut req_params = params(&[
        (&*("collection"), &*("composite_group_allowlist")),
        (&*("q"), &*("match")),
        (&*("query_by"), &*("text")),
        (&*("filter_by"), &*("status:=published")),
        (&*("group_by"), &*("company,title")),
        (&*("group_limit"), &*("2")),
        (&*("facet_by"), &*("bucket")),
        (&*("per_page"), &*("20")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    let mut result = parse(&json_res);

    assert_eq!(20 as usize, result["grouped_hits"].size());
    assert_eq!("company_31", result["grouped_hits"][0]["group_key"][0]);
    assert_eq!("title_30", result["grouped_hits"][0]["group_key"][1]);
    assert_eq!(2 as usize, result["grouped_hits"][0]["hits"].size());
    assert_eq!("2047", result["grouped_hits"][0]["hits"][0]["document"]["id"]);
    assert_eq!("2046", result["grouped_hits"][0]["hits"][1]["document"]["id"]);

    assert_eq!(1 as usize, result["facet_counts"].size());
    assert_eq!("bucket", result["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, result["facet_counts"][0]["counts"].size());
    assert_eq!("all", result["facet_counts"][0]["counts"][0]["value"]);
    // Deviation: v31 facets only the top 250 groups; every matching group (1024) counts.
    assert_eq!(1024, result["facet_counts"][0]["counts"][0]["count"]);

    // The wildcard facet path has a separate all-documents optimization. It must still facet only the groups selected
    // by the first pass when an exact group-key allowlist is active.
    req_params.insert(("q").to_string(), ("*").into());
    req_params.erase("filter_by");
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());
    result = parse(&json_res);
    assert_eq!(20 as usize, result["grouped_hits"].size());
    // Deviation: v31 facets only the top 250 groups; every matching group (1024) counts.
    assert_eq!(1024, result["facet_counts"][0]["counts"][0]["count"]);
}
