//! v31 `test/collection_faceting_test.cpp`, ported (see `src/lib.rs`).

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
fn FacetCounts() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("name_facet", field_types::STRING, true),
        field!("age", field_types::INT32, true),
        field!("years", field_types::INT32_ARRAY, true),
        field!("rating", field_types::FLOAT, true),
        field!("timestamps", field_types::INT64_ARRAY, true),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("optional_facet", field_types::INT64_ARRAY, true, true),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC")];

    let coll_array_fields = env.create_collection("coll_array_fields", 4, &fields, "age").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut document = parse(&json_line);
        document["name_facet"] = json!(document["name"]);
        let mut patched_json_line = (document.dump()).to_string();
        coll_array_fields.add(&patched_json_line);
    }

    query_fields = strs(&["name"]);
    let mut facets: Vec<String> = strs(&["tags"]);

    // single facet with no filters
    let mut results =
        search!(coll_array_fields, "Jeremy", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(5 as usize, results["hits"].size());

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(4 as usize, results["facet_counts"][0].size());
    assert_eq!("tags", results["facet_counts"][0]["field_name"]);
    assert_eq!(false, results["facet_counts"][0]["sampled"].b());
    assert_eq!(4 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["stats"].size());
    assert_eq!(4, results["facet_counts"][0]["stats"]["total_values"].i());

    assert_eq!("gold", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(3, results["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("silver", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!(3, results["facet_counts"][0]["counts"][1]["count"]);

    assert_eq!("bronze", results["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!(2, results["facet_counts"][0]["counts"][2]["count"]);

    assert_eq!("FINE PLATINUM", results["facet_counts"][0]["counts"][3]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][3]["count"]);

    // facet with facet count limit
    results = search!(
        coll_array_fields,
        "Jeremy",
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
        2
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("gold", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(3, results["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("silver", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!(3, results["facet_counts"][0]["counts"][1]["count"]);

    // 2 facets, 1 text query with no filters
    facets.clear();
    facets.push_back("tags");
    facets.push_back("name_facet");
    results =
        search!(coll_array_fields, "Jeremy", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(2 as usize, results["facet_counts"].size());

    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!("name_facet", results["facet_counts"][1]["field_name"].s());

    // facet value must one that's stored, not indexed (i.e. no tokenization/standardization)
    assert_eq!("Jeremy Howard", results["facet_counts"][1]["counts"][0]["value"].s());
    assert_eq!(5, results["facet_counts"][1]["counts"][0]["count"]);

    // facet with filters
    facets.clear();
    facets.push_back("tags");
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age: >24",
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
    assert_eq!(1 as usize, results["facet_counts"].size());

    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][3]["count"]);

    assert_eq!("silver", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("gold", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("bronze", results["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!("FINE PLATINUM", results["facet_counts"][0]["counts"][3]["value"].s());

    // facet with wildcard query
    facets.clear();
    facets.push_back("tags");
    results =
        search!(coll_array_fields, "*", query_fields, "age: >24", facets, sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());

    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][3]["count"]);

    assert_eq!("silver", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("gold", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("bronze", results["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!("FINE PLATINUM", results["facet_counts"][0]["counts"][3]["value"].s());

    // facet with facet filter query (allows typo correction!)
    results = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        " tags : sliver"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!(3, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("silver", results["facet_counts"][0]["counts"][0]["value"].s());

    // facet with facet filter query matching 2 tokens
    results = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "tags: fxne platim"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("FINE PLATINUM", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>FINE</mark> <mark>PLATIN</mark>UM", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    // facet with facet filter query matching first token of an array
    results = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "tags: fine"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("FINE PLATINUM", results["facet_counts"][0]["counts"][0]["value"].s());

    // facet with facet filter query matching second token of an array
    results = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "tags: pltinum"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("FINE PLATINUM", results["facet_counts"][0]["counts"][0]["value"].s());

    // facet with wildcard
    results =
        search!(coll_array_fields, "Jeremy", query_fields, "", ["ag*"], sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("age", results["facet_counts"][0]["field_name"].s());

    // facet query on an integer field
    results = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["age"],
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
        "age: 2"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("age", results["facet_counts"][0]["field_name"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("24", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>2</mark>4", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("21", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("<mark>2</mark>1", results["facet_counts"][0]["counts"][1]["highlighted"].s());

    // facet on a float field without query to check on stats
    results = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["rating"],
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
        ""
    )
    .get();
    assert_eq!(5 as usize, results["facet_counts"][0]["stats"].size());
    assert_float_eq(4.880199885368347, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(0.0, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(9.99899959564209, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(24.400999426841736, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(5, results["facet_counts"][0]["stats"]["total_values"].i());

    // check for "0" case
    assert_eq!("0", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());

    // facet query on a float field
    results = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["rating"],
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
        "rating: 7"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("rating", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("7.812", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>7</mark>.812", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    assert_eq!(5 as usize, results["facet_counts"][0]["stats"].size());
    assert_float_eq(4.880199885368347, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(0.0, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(9.99899959564209, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(24.400999426841736, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(1, results["facet_counts"][0]["stats"]["total_values"].i());

    // facet query on an array integer field

    results = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["timestamps"],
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
        "timestamps: 142189002"
    )
    .get();
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("timestamps", results["facet_counts"][0]["field_name"].s());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("1421890022", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>142189002</mark>2", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    assert_eq!(5 as usize, results["facet_counts"][0]["stats"].size());
    assert_float_eq(1106321222i64, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(348974822, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(1453426022i64, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(13275854664i64, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(1, results["facet_counts"][0]["stats"]["total_values"].i());

    // facet query that does not match any indexed value
    results = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        [facets.clone()],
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
        " tags : notfound"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("tags", results["facet_counts"][0]["field_name"].s());
    assert_eq!(0 as usize, results["facet_counts"][0]["counts"].size());

    // empty facet query value should return all facets without any filtering of facets
    results = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "tags: "
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());

    results = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "tags:"
    )
    .get();

    assert_eq!(5 as usize, results["hits"].size());

    // Wildcard facet_by can have partial matches
    results = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["nam*"],
        sort_fields,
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
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("name_facet", results["facet_counts"][0]["field_name"].s());

    // Wildcard facet_by having no counts should not be returned
    results = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["optio*"],
        sort_fields,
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
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(0 as usize, results["facet_counts"].size());

    results = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["optional_facet"],
        sort_fields,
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
    assert_eq!(5 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("optional_facet", results["facet_counts"][0]["field_name"].s());

    // bad facet query syntax
    let mut res_op = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "foobar"
    );

    assert!(!res_op.ok());
    assert_eq!("Facet query must be in the `facet_field: value` format.", res_op.error());

    // unknown facet field
    res_op = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["foobar"],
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
        "foobar: baz"
    );

    assert!(!res_op.ok());
    assert_eq!("Could not find a facet field named `foobar` in the schema.", res_op.error());

    // only prefix matching is valid
    res_op = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["*_facet"],
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10
    );

    assert!(!res_op.ok());
    assert_eq!("Only prefix matching with a wildcard is allowed.", res_op.error());

    // unknown wildcard facet field
    res_op = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        ["foo*"],
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10
    );

    assert!(!res_op.ok());
    assert_eq!("Could not find a facet field for `foo*` in the schema.", res_op.error());

    // when facet query is given but no facet fields are specified, must return an error message
    res_op = search!(
        coll_array_fields,
        "*",
        query_fields,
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
        "tags: foo"
    );

    assert!(!res_op.ok());
    assert_eq!("The `facet_query` parameter is supplied without a `facet_by` parameter.", res_op.error());

    res_op = search!(
        coll_array_fields,
        "*",
        query_fields,
        "",
        [""],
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
        "tags: foo"
    );

    assert!(!res_op.ok());
    assert_eq!("Could not find a facet field named `` in the schema.", res_op.error());

    // given facet query field must be part of facet fields requested
    res_op = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "name_facet: jeremy"
    );

    assert!(!res_op.ok());
    assert_eq!(
        "Facet query refers to a facet field `name_facet` that is not part of `facet_by` parameter.",
        res_op.error()
    );

    // facet query with multiple colons should be fine (only first colon will be treate as separator)
    res_op = search!(
        coll_array_fields,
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
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "tags:foo:bar"
    );

    assert!(res_op.ok(), "{}", res_op.error());

    env.drop_collection("coll_array_fields");
}

#[test]
fn FacetCountsBool() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("points", field_types::INT32, false),
        field!("in_stock", field_types::BOOL, true),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("Ford Mustang");
    doc["points"] = json!(25);
    doc["in_stock"] = json!(true);

    coll1.add(doc.dump());

    doc["id"] = json!("101");
    doc["title"] = json!("Tesla Model S");
    doc["points"] = json!(40);
    doc["in_stock"] = json!(false);

    coll1.add(doc.dump());

    doc["id"] = json!("102");
    doc["title"] = json!("Chevrolet Beat");
    doc["points"] = json!(10);
    doc["in_stock"] = json!(true);

    coll1.add(doc.dump());

    let mut facets: Vec<String> = strs(&["in_stock"]);

    let mut results = search!(
        coll1,
        "*",
        ["title"],
        "in_stock:true",
        facets,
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
        "in_stock:true"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["stats"].size());
    assert_float_eq(1, results["facet_counts"][0]["stats"]["total_values"].i());

    assert_eq!("in_stock", results["facet_counts"][0]["field_name"].s());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("true", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>true</mark>", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    env.drop_collection("coll1");
}

#[test]
fn FacetCountsFloatPrecision() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::FLOAT, true)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("Ford Mustang");
    doc["points"] = json!(113.4);

    coll1.add(doc.dump());

    let mut facets: Vec<String> = strs(&["points"]);

    let mut results =
        search!(coll1, "*", ["title"], "", facets, sort_fields, [0], 10, 1, token_ordering::FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("points", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("113.4", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("113.4", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    env.drop_collection("coll1");
}

#[test]
fn FacetCountsHighlighting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("categories", field_types::STRING_ARRAY, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["categories"] = json!(json!(["Cell Phones", "Cell Phone Accessories", "Cell Phone Cases & Clips"]));
    doc["points"] = json!(25);

    coll1.add(doc.dump());

    let mut facets: Vec<String> = strs(&["categories"]);

    let mut results = search!(
        coll1,
        "phone",
        ["categories"],
        "",
        facets,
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
        "categories:cell"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(3 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("categories", results["facet_counts"][0]["field_name"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Cell Phones", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>Cell</mark> Phones", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("Cell Phone Accessories", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("<mark>Cell</mark> Phone Accessories", results["facet_counts"][0]["counts"][1]["highlighted"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][2]["count"].i());
    assert_eq!("Cell Phone Cases & Clips", results["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!("<mark>Cell</mark> Phone Cases & Clips", results["facet_counts"][0]["counts"][2]["highlighted"].s());

    coll1.remove("100");

    doc["categories"] = json!(json!(["Cell Phones", "Unlocked Cell Phones", "All Unlocked Cell Phones"]));
    coll1.add(doc.dump());

    results = search!(
        coll1,
        "phone",
        ["categories"],
        "",
        facets,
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
        "categories:cell"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("categories", results["facet_counts"][0]["field_name"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Cell Phones", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>Cell</mark> Phones", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("Unlocked Cell Phones", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("Unlocked <mark>Cell</mark> Phones", results["facet_counts"][0]["counts"][1]["highlighted"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("All Unlocked Cell Phones", results["facet_counts"][0]["counts"][2]["value"].s());
    assert_eq!("All Unlocked <mark>Cell</mark> Phones", results["facet_counts"][0]["counts"][2]["highlighted"].s());

    coll1.remove("100");
    doc["categories"] = json!(json!(["Cell Phones", "Cell Phone Accessories", "Cell Phone Cases & Clips"]));
    coll1.add(doc.dump());

    results = search!(
        coll1,
        "phone",
        ["categories"],
        "",
        facets,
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
        "categories:acces"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("categories", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Cell Phone Accessories", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("Cell Phone <mark>Acces</mark>sories", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    // ensure that query is NOT case sensitive

    results = search!(
        coll1,
        "phone",
        ["categories"],
        "",
        facets,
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
        "categories:ACCES"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("categories", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Cell Phone Accessories", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("Cell Phone <mark>Acces</mark>sories", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    // ensure that only the last token is treated as prefix search
    coll1.remove("100");
    doc["categories"] = json!(json!(["Cell Phones", "Cell Phone Accessories", "Cellophanes"]));
    coll1.add(doc.dump());

    results = search!(
        coll1,
        "phone",
        ["categories"],
        "",
        facets,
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
        "categories:cell ph"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("Cell Phones", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("Cell Phone Accessories", results["facet_counts"][0]["counts"][1]["value"].s());

    // facet query longer than a token is correctly matched with typo tolerance
    // also ensure that setting per_page = 0 works fine

    results = search!(
        coll1,
        "phone",
        ["categories"],
        "",
        facets,
        sort_fields,
        [0],
        0,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "categories:cellx"
    )
    .get();

    assert_eq!(0 as usize, results["hits"].size());
    assert_eq!(1, results["found"].i());

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(3 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("<mark>Cello</mark>phanes", results["facet_counts"][0]["counts"][0]["highlighted"].s());
    assert_eq!("<mark>Cell</mark> Phones", results["facet_counts"][0]["counts"][1]["highlighted"].s());
    assert_eq!("<mark>Cell</mark> Phone Accessories", results["facet_counts"][0]["counts"][2]["highlighted"].s());

    env.drop_collection("coll1");
}

#[test]
fn FacetStatOnFloatFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let infile = fixture_lines("test/float_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("score", field_types::FLOAT, false),
        field!("average", field_types::FLOAT, true),
    ];

    let mut sort_fields_desc: Vec<SortBy> = vec![sort_by("average", "DESC")];

    let coll_float_fields = env.create_collection("coll_float_fields", 4, &fields, "average").get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        coll_float_fields.add(&json_line);
    }

    query_fields = strs(&["title"]);
    let mut facets: Vec<String> = vec![];
    let mut res_op = search!(
        coll_float_fields,
        "Jeremy",
        query_fields,
        "",
        ["average"],
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );

    let mut results = res_op.get();

    assert_eq!(7 as usize, results["hits"].size());

    assert_eq!(5 as usize, results["facet_counts"][0]["stats"].size());
    assert_float_eq(-21.3799991607666, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(300, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(277.8160007725237, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(39.68800011036053, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(7, results["facet_counts"][0]["stats"]["total_values"].i());

    results = search!(
        coll_float_fields,
        "*",
        query_fields,
        "average:>100",
        ["average"],
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();

    assert_eq!(5 as usize, results["facet_counts"][0]["stats"].size());
    assert_float_eq(300, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(300, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(300, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(300, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(1, results["facet_counts"][0]["stats"]["total_values"].i());

    // facet filter, though should not be considered when calculating facet stats (except total facet values)

    results = search!(
        coll_float_fields,
        "*",
        query_fields,
        "",
        ["average"],
        sort_fields_desc,
        [0],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "average: 11"
    )
    .get();

    assert_eq!(5 as usize, results["facet_counts"][0]["stats"].size());
    assert_float_eq(39.68800011036053, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(-21.3799991607666, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(300, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(277.8160007725237, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(1, results["facet_counts"][0]["stats"]["total_values"].i());

    env.drop_collection("coll_float_fields");
}

#[test]
fn FacetStatsFloatLon() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![field!("lon", field_types::FLOAT, true)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["lon"] = json!(-99.184319);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "*", EMPTY, "", ["lon"], EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(5 as usize, results["facet_counts"][0]["stats"].size());

    assert_float_eq(-99.1843, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(-99.1843, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(-99.1843, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(-99.1843, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(1, results["facet_counts"][0]["stats"]["total_values"].i());
}

#[test]
fn FacetCountOnSimilarStrings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("categories", field_types::STRING_ARRAY, true), field!("points", field_types::INT32, true)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["categories"] = json!(json!(["England in India"]));
    doc["points"] = json!(25);

    coll1.add(doc.dump());

    doc["id"] = json!("101");
    doc["categories"] = json!(json!(["India in England"]));
    doc["points"] = json!(50);

    coll1.add(doc.dump());

    let mut facets: Vec<String> = strs(&["categories"]);

    let mut results = search!(
        coll1,
        "*",
        ["categories"],
        "points:[25, 50]",
        facets,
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

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("India in England", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("England in India", results["facet_counts"][0]["counts"][1]["value"].s());

    env.drop_collection("coll1");
}

#[test]
fn FacetQueryTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![field!("color", field_types::STRING, true)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();
    let mut colors: Vec<String> = strs(&[
        "apple red",
        "azure",
        "amazon green",
        "apricot orange",
        "blue",
        "barrel blue",
        "banana yellow",
        "ball green",
        "baikal",
    ]);

    for i in 0..100 {
        let mut doc = json!({});
        doc["color"] = json!(colors[i % colors.size()]);
        assert!(coll1.add(doc.dump()).ok());
    }

    // add colors that DON'T start with "b" to push these up the count list
    for i in 0..4 {
        let mut doc = json!({});
        doc["color"] = json!(colors[i]);
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
        EMPTY,
        [2],
        1,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        5,
        "color:b",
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
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        4294967295i64,
        "top_values"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    // Deviation: candidates of equal frequency in term order (v31: its trie walk's heap order), see the hand file.
    assert_eq!(5 as usize, results["facet_counts"][0]["counts"].size());

    // junk string should produce no facets

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
        EMPTY,
        [2],
        1,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        5,
        "color:xsda",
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
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        4294967295i64,
        "top_values"
    )
    .get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(0 as usize, results["facet_counts"][0]["counts"].size());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
        EMPTY,
        [2],
        1,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        5,
        "color:green a",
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
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        4294967295i64,
        "top_values"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("amazon green", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("<mark>a</mark>mazon <mark>green</mark>", results["facet_counts"][0]["counts"][0]["highlighted"]);
}

#[test]
fn FacetQueryOnStringWithColon() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let mut coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("100");
    doc["title"] = json!("foo:bar");
    doc["points"] = json!(25);

    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(
        coll1,
        "*",
        EMPTY,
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
        "title: foo:ba"
    );

    assert!(res_op.ok(), "{}", res_op.error());

    let mut results = res_op.get();

    assert_eq!("foo:bar", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("<mark>foo:ba</mark>r", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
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
        "title: "
    )
    .get();

    assert_eq!("foo:bar", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("foo:bar", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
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
        ""
    )
    .get();

    assert_eq!("foo:bar", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("foo:bar", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    env.drop_collection("coll1");
}

#[test]
fn FacetQueryOnStringArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("genres", field_types::STRING_ARRAY, true)];

    let coll1 = env.create_collection("coll1", 2, &fields, "").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("Song 1");
    doc1["genres"] = json!(json!(["Country Punk Rock", "Country", "Slow"]));

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("Song 2");
    doc2["genres"] = json!(json!(["Soft Rock", "Rock", "Electronic"]));

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["title"] = json!("Song 3");
    doc3["genres"] = json!(json!(["Rockabilly", "Metal"]));

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["title"] = json!("Song 4");
    doc4["genres"] = json!(json!(["Pop Rock", "Rock", "Fast"]));

    let mut doc5 = json!({});
    doc5["id"] = json!("4");
    doc5["title"] = json!("Song 5");
    doc5["genres"] = json!(json!(["Pop", "Rockabilly", "Fast"]));

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["genres"],
        sort_fields,
        [0],
        0,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "genres: roc"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(5 as usize, results["facet_counts"][0]["counts"].size());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["genres"],
        sort_fields,
        [0],
        0,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "genres: soft roc"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["genres"],
        sort_fields,
        [0],
        0,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "genres: punk roc"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(
        "Country <mark>Punk</mark> <mark>Roc</mark>k",
        results["facet_counts"][0]["counts"][0]["highlighted"].s()
    );

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["genres"],
        sort_fields,
        [0],
        0,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "genres: country roc"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(
        "<mark>Country</mark> Punk <mark>Roc</mark>k",
        results["facet_counts"][0]["counts"][0]["highlighted"].s()
    );

    // with facet query num typo parameter

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["genres"],
        sort_fields,
        [0],
        0,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "genres: eletronic",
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
        4,
        [off],
        32767,
        32767,
        1
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("<mark>Electroni</mark>c", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["genres"],
        sort_fields,
        [0],
        0,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "genres: eletronic",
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
        4,
        [off],
        32767,
        32767,
        0
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(0 as usize, results["facet_counts"][0]["counts"].size());

    env.drop_collection("coll1");
}

#[test]
fn FacetQueryReturnAllCandidates() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("points", field_types::INT32, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    let mut coll1 = env.create_collection("coll1", 4, &fields, "points").get();

    let mut titles: Vec<String> = strs(&["everest", "evergreen", "everlast", "estrange", "energy", "extra"]);

    for i in 0..titles.size() {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["points"] = json!(i);
        doc["title"] = json!(titles[i]);
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut res_op = search!(
        coll1,
        "*",
        EMPTY,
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
        "title:e",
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
        10,
        [off],
        32767,
        32767,
        2,
        false,
        false
    );

    assert!(res_op.ok(), "{}", res_op.error());

    let mut results = res_op.get();
    assert_eq!(6 as usize, results["facet_counts"][0]["counts"].size());
    env.drop_collection("coll1");
}

#[test]
fn FacetValuesShouldBeNormalized() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![field!("brand", field_types::STRING, true)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> = vec![strs(&["BUQU"]), strs(&["Buqu"]), strs(&["bu-qu"])];

    for i in 0..records.size() {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["brand"] = json!(records[i][0]);
        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "*", EMPTY, "", ["brand"], EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(3 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(3 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("Buqu", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("BUQU", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("bu-qu", results["facet_counts"][0]["counts"][2]["value"].s());

    env.drop_collection("coll1");
}

#[test]
fn FacetArrayValuesShouldBeNormalized() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![field!("brands", field_types::STRING_ARRAY, true)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut records: Vec<Vec<String>> = vec![strs(&["BUQU", "Buqu", "bu-qu"])];

    for i in 0..records.size() {
        let mut doc = json!({});
        doc["id"] = json!((i).to_string());
        doc["brands"] = json!(json!([]));

        for str in records[i].iter() {
            doc["brands"].push_back(str);
        }

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "*", EMPTY, "", ["brands"], EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(3 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("Buqu", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("BUQU", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!("bu-qu", results["facet_counts"][0]["counts"][2]["value"].s());

    env.drop_collection("coll1");
}

#[test]
fn FacetByNestedIntField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "details", "type": "object", "optional": false },
          {"name": "company.num_employees", "type": "int32", "optional": false, "facet": true },
          {"name": "companyRank", "type": "int32", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "details": {"count": 1000},
        "company": {"num_employees": 2000},
        "companyRank": 100
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "details": {"count": 2000},
        "company": {"num_employees": 2000},
        "companyRank": 101
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut sort_fields: Vec<SortBy> = vec![sort_by("details.count", "ASC")];

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["company.num_employees"],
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
        4
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("company.num_employees", results["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("2000", results["facet_counts"][0]["counts"][0]["value"].s());

    // Nested wildcard faceting
    let mut wildcard_facets: Vec<Facet> = vec![];
    coll1.parse_facet("company.*", &mut wildcard_facets);

    assert_eq!(1 as usize, wildcard_facets.size());
    assert_eq!("company.num_employees", wildcard_facets[0].field_name);

    wildcard_facets.clear();
    coll1.parse_facet("company*", &mut wildcard_facets);

    assert_eq!(2 as usize, wildcard_facets.size());
    assert_eq!("company.num_employees", wildcard_facets[0].field_name);
    assert_eq!("companyRank", wildcard_facets[1].field_name);
}

#[test]
fn FacetByNestedArrayField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "data", "type": "object", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "data": {"details": [{"name": "Foo"}, {"name": "Foo"}]}
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "data": {"details": [{"name": "Foo"}, {"name": "Foo"}]}
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["data.details.name"],
        EMPTY,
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
        4
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("data.details.name", results["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Foo", results["facet_counts"][0]["counts"][0]["value"].s());
}

#[test]
fn FacetByArrayField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "data", "type": "string[]", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "data": ["Foo", "Foo"]
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "data": ["Foo", "Foo", "Bazinga"]
    }"#,
    );

    assert!(coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
    assert!(coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["data"],
        EMPTY,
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
        4
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("data", results["facet_counts"][0]["field_name"]);
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Foo", results["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("Bazinga", results["facet_counts"][0]["counts"][1]["value"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["data"],
        EMPTY,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "data:baz",
        30,
        4
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("data", results["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Bazinga", results["facet_counts"][0]["counts"][0]["value"].s());
}

#[test]
fn FacetParseTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("score", field_types::INT32, true),
        field!("grade", field_types::INT32, true),
        field!("rank", field_types::INT32, true),
        field!("range", field_types::INT32, true),
        field!("review", field_types::FLOAT, true),
        field!("sortindex", field_types::INT32, true),
        field!("scale", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut range_facet_fields: Vec<String> =
        strs(&["score(fail:[0, 40], pass:[40, 100])", "grade(A:[80, 100], B:[60, 80], C:[40, 60])"]);
    let mut range_facets: Vec<Facet> = vec![];
    for facet_field in range_facet_fields.iter() {
        coll1.parse_facet(facet_field, &mut range_facets);
    }
    assert_eq!(2 as usize, range_facets.size());

    assert_eq!("score", range_facets[0].field_name);
    assert!(range_facets[0].is_range_query);
    assert!((range_facets[0].facet_range_map.size()) > (0));

    assert_eq!("grade", range_facets[1].field_name);
    assert!(range_facets[1].is_range_query);
    assert!((range_facets[1].facet_range_map.size()) > (0));

    let mut normal_facet_fields: Vec<String> = strs(&["score", "grade"]);
    let mut normal_facets: Vec<Facet> = vec![];
    for facet_field in normal_facet_fields.iter() {
        coll1.parse_facet(facet_field, &mut normal_facets);
    }
    assert_eq!(2 as usize, normal_facets.size());

    assert_eq!("score", normal_facets[0].field_name);
    assert_eq!("grade", normal_facets[1].field_name);

    let mut wildcard_facet_fields: Vec<String> = strs(&["ran*", "sc*"]);
    let mut wildcard_facets: Vec<Facet> = vec![];
    for facet_field in wildcard_facet_fields.iter() {
        coll1.parse_facet(facet_field, &mut wildcard_facets);
    }

    assert_eq!(3 as usize, wildcard_facets.size());

    let mut expected = set(&["range", "rank", "score"]);
    for i in 0..wildcard_facets.size() {
        assert!(expected.count(&wildcard_facets[i].field_name) == 1);
    }

    wildcard_facets.clear();
    coll1.parse_facet("*", &mut wildcard_facets);

    // Last field is not a facet.
    assert_eq!(fields.size() - 1, wildcard_facets.size());

    expected.clear();
    for i in 0..fields.size() - 1 {
        expected.insert(fields[i].name());
    }

    for i in 0..wildcard_facets.size() {
        assert!(expected.count(&wildcard_facets[i].field_name) == 1);
    }

    // should also allow zero or more spaces after ","
    let mut mixed_facet_fields: Vec<String> = strs(&["score", "grade(A:[80, 100], B:[60,  80], C:[40,60])", "ra*"]);

    let mut mixed_facets: Vec<Facet> = vec![];
    for facet_field in mixed_facet_fields.iter() {
        coll1.parse_facet(facet_field, &mut mixed_facets);
    }
    assert_eq!(4 as usize, mixed_facets.size());

    let mut mixed_facets_ptr: Vec<&Facet> = mixed_facets.iter().collect();
    mixed_facets_ptr.sort_by(|f1, f2| f1.field_name.cmp(&f2.field_name));

    assert_eq!("score", mixed_facets_ptr[3].field_name);

    assert_eq!("grade", mixed_facets_ptr[0].field_name);
    assert!(mixed_facets_ptr[0].is_range_query);
    assert!((mixed_facets_ptr[0].facet_range_map.size()) > (0));

    assert_eq!("rank", mixed_facets_ptr[2].field_name);
    assert_eq!("range", mixed_facets_ptr[1].field_name);

    let mut range_facet_float_fields: Vec<String> = strs(&["review(bad:[0, 2.5], good:[2.5, 5])"]);

    let mut float_facets: Vec<Facet> = vec![];
    for facet_field in range_facet_float_fields.iter() {
        let mut res = coll1.parse_facet(facet_field, &mut float_facets);

        if !res.error().empty() {
            FAIL();
        }
    }

    let mut range_facet_negative_range: Vec<String> = strs(&["review(bad:[-2.5, 2.5], good:[2.5, 5])"]);

    let mut negative_range: Vec<Facet> = vec![];
    for facet_field in range_facet_negative_range.iter() {
        let mut res = coll1.parse_facet(facet_field, &mut negative_range);

        if !res.error().empty() {
            FAIL();
        }
    }

    //facetfield containing sort keyword should parse successfully
    let mut range_facets_with_sort_as_field: Vec<Facet> = vec![];
    let mut facet_range = "sortindex(Top:[85, 100], Average:[60, 85])";

    coll1.parse_facet(facet_range, &mut range_facets_with_sort_as_field);
    assert_eq!(1 as usize, range_facets_with_sort_as_field.size());

    //range facet label with special chars
    let mut range_facet_special_chars: Vec<String> =
        strs(&["score(%0 - %19:[0, 20], %20 - %59:[20, 60], %60+:[60, ])", "range($$$:[0, 20])"]);

    let mut facet_speical_chars: Vec<Facet> = vec![];
    for facet_field in range_facet_special_chars.iter() {
        let mut res = coll1.parse_facet(facet_field, &mut facet_speical_chars);

        if !res.error().empty() {
            FAIL();
        }
    }

    //should not allow to pass only space chars
    facet_speical_chars.clear();
    let mut only_space_char = "review( :[0, 20])";

    let mut res = coll1.parse_facet(only_space_char, &mut facet_speical_chars);
    assert!(!res.error().empty());
    assert_eq!(400, res.code());
    assert_eq!("Facet range value is not valid.", res.error());

    fields = vec![
        field!("ref_score", field_types::INT32, true),
        field!("ref_grade", field_types::INT32, true),
        field!("ref_rank", field_types::INT32, true),
        field!("ref_range", field_types::INT32, true),
        field!("ref_scale", field_types::INT32, false),
    ];

    env.create_collection("ref_coll", 1, &fields, "").get();

    range_facet_fields =
        strs(&["$ref_coll(ref_score(fail:[0, 40], pass:[40, 100]), ref_grade(A:[80, 100], B:[60, 80], C:[40, 60]))"]);
    range_facets.clear();
    for facet_field in range_facet_fields.iter() {
        coll1.parse_facet(facet_field, &mut range_facets);
    }
    assert_eq!(2 as usize, range_facets.size());

    assert_eq!("ref_score", range_facets[0].field_name);
    assert!(range_facets[0].is_range_query);
    assert_eq!(2 as usize, range_facets[0].facet_range_map.size());
    assert_eq!("ref_coll", range_facets[0].reference_collection_name);

    assert_eq!("ref_grade", range_facets[1].field_name);
    assert!(range_facets[1].is_range_query);
    assert_eq!(3 as usize, range_facets[1].facet_range_map.size());
    assert_eq!("ref_coll", range_facets[1].reference_collection_name);

    normal_facet_fields = strs(&["$ref_coll(ref_score, ref_grade)"]);
    normal_facets.clear();
    for facet_field in normal_facet_fields.iter() {
        coll1.parse_facet(facet_field, &mut normal_facets);
    }
    assert_eq!(2 as usize, normal_facets.size());

    assert_eq!("ref_score", normal_facets[0].field_name);
    assert_eq!("ref_coll", normal_facets[0].reference_collection_name);
    assert_eq!("ref_grade", normal_facets[1].field_name);
    assert_eq!("ref_coll", normal_facets[1].reference_collection_name);

    wildcard_facet_fields = strs(&["$ref_coll(ref_ran*, ref_sc*)"]);
    wildcard_facets.clear();
    for facet_field in wildcard_facet_fields.iter() {
        coll1.parse_facet(facet_field, &mut wildcard_facets);
    }

    assert_eq!(3 as usize, wildcard_facets.size());

    expected = set(&["ref_range", "ref_rank", "ref_score"]);
    for i in 0..wildcard_facets.size() {
        assert!(expected.count(&wildcard_facets[i].field_name) == 1);
        assert_eq!("ref_coll", wildcard_facets[i].reference_collection_name);
    }

    wildcard_facets.clear();
    coll1.parse_facet("$ref_coll(*)", &mut wildcard_facets);

    // Last field is not a facet.
    assert_eq!(fields.size() - 1, wildcard_facets.size());

    expected.clear();
    for i in 0..fields.size() - 1 {
        expected.insert(fields[i].name());
    }

    for i in 0..wildcard_facets.size() {
        assert!(expected.count(&wildcard_facets[i].field_name) == 1);
        assert_eq!("ref_coll", wildcard_facets[i].reference_collection_name);
    }

    mixed_facet_fields = strs(&["$ref_coll(ref_score, ref_grade(A:[80, 100], B:[60,  80], C:[40,60]), ref_ra*)"]);

    mixed_facets.clear();
    for facet_field in mixed_facet_fields.iter() {
        coll1.parse_facet(facet_field, &mut mixed_facets);
    }
    assert_eq!(4 as usize, mixed_facets.size());

    let mut mixed_facets_ptr: Vec<&Facet> = mixed_facets.iter().collect();
    mixed_facets_ptr.sort_by(|f1, f2| f1.field_name.cmp(&f2.field_name));

    assert_eq!("ref_score", mixed_facets_ptr[3].field_name);
    assert_eq!("ref_coll", mixed_facets_ptr[3].reference_collection_name);

    assert_eq!("ref_grade", mixed_facets_ptr[0].field_name);
    assert!(mixed_facets_ptr[0].is_range_query);
    assert!((mixed_facets_ptr[0].facet_range_map.size()) > (0));
    assert_eq!("ref_coll", mixed_facets_ptr[0].reference_collection_name);

    assert_eq!("ref_rank", mixed_facets_ptr[2].field_name);
    assert_eq!("ref_coll", mixed_facets_ptr[2].reference_collection_name);
    assert_eq!("ref_range", mixed_facets_ptr[1].field_name);
    assert_eq!("ref_coll", mixed_facets_ptr[1].reference_collection_name);
}

#[test]
fn RangeFacetTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("place", field_types::STRING, false),
        field!("state", field_types::STRING, true),
        field!("visitors", field_types::INT32, true),
        field!("rating", field_types::FLOAT, true),
        field!("trackingFrom", field_types::INT32, true),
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();
    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["place"] = json!("Mysore Palace");
    doc1["state"] = json!("Karnataka");
    doc1["visitors"] = json!(235486);
    doc1["rating"] = json!(4.7);
    doc1["trackingFrom"] = json!(1900);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["place"] = json!("Hampi");
    doc2["state"] = json!("Karnataka");
    doc2["visitors"] = json!(187654);
    doc2["rating"] = json!(2.9);
    doc2["trackingFrom"] = json!(1900);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["place"] = json!("Mahabalipuram");
    doc3["state"] = json!("TamilNadu");
    doc3["visitors"] = json!(174684);
    doc3["rating"] = json!(3.8);
    doc3["trackingFrom"] = json!(1900);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["place"] = json!("Meenakshi Amman Temple");
    doc4["state"] = json!("TamilNadu");
    doc4["visitors"] = json!(246676);
    doc4["rating"] = json!(4.5);
    doc4["trackingFrom"] = json!(2000);

    let mut doc5 = json!({});
    doc5["id"] = json!("4");
    doc5["place"] = json!("Staue of Unity");
    doc5["state"] = json!("Gujarat");
    doc5["visitors"] = json!(345878);
    doc5["rating"] = json!(3.5);
    doc5["trackingFrom"] = json!(2000);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());

    let mut result = search!(
        coll1,
        "Karnataka",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000], VeryBusy:[200000, 500000])"],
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
    );
    if !result.ok() {}

    let mut results = result.get();

    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("Busy", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("VeryBusy", results["facet_counts"][0]["counts"][1]["value"].s());

    let mut results2 = search!(
        coll1,
        "Gujarat",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000], VeryBusy:[200000, 500000])"],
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
    assert_eq!(1 as usize, results2["facet_counts"][0]["counts"].size());
    assert_eq!(1, results2["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("VeryBusy", results2["facet_counts"][0]["counts"][0]["value"].s());
    assert!(results2["facet_counts"][0]["counts"][1]["value"].is_null());

    // ensure that unknown facet field are handled

    let mut results3 = search!(
        coll1,
        "Gujarat",
        ["state"],
        "",
        ["visitorsz(Busy:[0, 200000], VeryBusy:[200000, 500000])"],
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
    );
    assert!(!results3.ok());
    assert_eq!("Could not find a facet field named `visitorsz` in the schema.", results3.error());

    let mut results4 = search!(
        coll1,
        "*",
        ["state"],
        "",
        ["trackingFrom(Old:[0, 1910], New:[1910, 2100])"],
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

    assert_eq!(2 as usize, results4["facet_counts"][0]["counts"].size());
    assert_eq!(3, results4["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Old", results4["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(2, results4["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("New", results4["facet_counts"][0]["counts"][1]["value"].s());

    //range faceting on float fields
    results4 = search!(
        coll1,
        "*",
        ["state"],
        "",
        ["rating(Average:[0, 3], Good:[3, 4], Best:[4, 5])"],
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

    assert_eq!(3 as usize, results4["facet_counts"][0]["counts"].size());

    assert_eq!(2, results4["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("Good", results4["facet_counts"][0]["counts"][0]["value"].s());

    assert_eq!(2, results4["facet_counts"][0]["counts"][1]["count"].i());
    assert_eq!("Best", results4["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(1, results4["facet_counts"][0]["counts"][2]["count"].i());
    assert_eq!("Average", results4["facet_counts"][0]["counts"][2]["value"].s());

    //stats on float field
    assert_eq!(5 as usize, results4["facet_counts"][0]["stats"].size());
    assert_float_eq(3.8799999713897706, results4["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(2.9000000953674316, results4["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(4.699999809265137, results4["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(19.399999856948853, results4["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(3, results4["facet_counts"][0]["stats"]["total_values"].i());

    // ensure that only integer fields are allowed
    let mut rop = search!(
        coll1,
        "Karnataka",
        ["state"],
        "",
        ["state(Busy:[0, 200000], VeryBusy:[200000, 500000])"],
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
    );

    assert!(!rop.ok());
    assert_eq!("Range facet is restricted to only integer and float fields.", rop.error());

    // ensure that bad facet range values are handled
    rop = search!(
        coll1,
        "Karnataka",
        ["state"],
        "",
        ["visitors(Busy:[alpha, 200000], VeryBusy:[200000, beta])"],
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
    );

    assert!(!rop.ok());
    assert_eq!("Facet range value is not valid.", rop.error());

    env.drop_collection("coll1");
}

#[test]
fn RangeFacetContinuity() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("place", field_types::STRING, false),
        field!("state", field_types::STRING, false),
        field!("visitors", field_types::INT32, true),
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();
    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["place"] = json!("Mysore Palace");
    doc1["state"] = json!("Karnataka");
    doc1["visitors"] = json!(235486);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["place"] = json!("Hampi");
    doc2["state"] = json!("Karnataka");
    doc2["visitors"] = json!(187654);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["place"] = json!("Mahabalipuram");
    doc3["state"] = json!("TamilNadu");
    doc3["visitors"] = json!(174684);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["place"] = json!("Meenakshi Amman Temple");
    doc4["state"] = json!("TamilNadu");
    doc4["visitors"] = json!(246676);

    let mut doc5 = json!({});
    doc5["id"] = json!("4");
    doc5["place"] = json!("Staue of Unity");
    doc5["state"] = json!("Gujarat");
    doc5["visitors"] = json!(345878);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());

    let mut results = search!(
        coll1,
        "TamilNadu",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000], VeryBusy:[200001, 500000])"],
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
    );
    assert_eq!("Ranges in range facet syntax should be continous.", results.error());

    let mut results2 = search!(
        coll1,
        "TamilNadu",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000], VeryBusy:[199999, 500000])"],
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
    );
    assert_eq!("Ranges in range facet syntax should be continous.", results2.error());

    env.drop_collection("coll1");
}

#[test]
fn RangeFacetTypo() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("place", field_types::STRING, false),
        field!("state", field_types::STRING, false),
        field!("visitors", field_types::INT32, true),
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();
    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["place"] = json!("Mysore Palace");
    doc1["state"] = json!("Karnataka");
    doc1["visitors"] = json!(235486);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["place"] = json!("Hampi");
    doc2["state"] = json!("Karnataka");
    doc2["visitors"] = json!(187654);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["place"] = json!("Mahabalipuram");
    doc3["state"] = json!("TamilNadu");
    doc3["visitors"] = json!(174684);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["place"] = json!("Meenakshi Amman Temple");
    doc4["state"] = json!("TamilNadu");
    doc4["visitors"] = json!(246676);

    let mut doc5 = json!({});
    doc5["id"] = json!("4");
    doc5["place"] = json!("Staue of Unity");
    doc5["state"] = json!("Gujarat");
    doc5["visitors"] = json!(345878);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());

    let mut results = search!(
        coll1,
        "TamilNadu",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000], VeryBusy:[200000, 500000)"], //missing ']' at end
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
    );
    assert_eq!("Error splitting the facet range values.", results.error());

    let mut results2 = search!(
        coll1,
        "TamilNadu",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000], VeryBusy:200000, 500000])"], //missing '[' in second range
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
    );
    assert_eq!("Invalid facet param `VeryBusy`.", results2.error());

    let mut results3 = search!(
        coll1,
        "TamilNadu",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000] VeryBusy:[200000, 500000])"], //missing ',' between ranges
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
    );
    assert_eq!("Invalid facet format.", results3.error());

    let mut results4 = search!(
        coll1,
        "TamilNadu",
        ["state"],
        "",
        ["visitors(Busy:[0 200000], VeryBusy:[200000, 500000])"], //missing ',' between first ranges values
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
    );
    assert_eq!("Facet range value is not valid.", results4.error());

    let mut results5 = search!(
        coll1,
        "TamilNadu",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000 VeryBusy:200000, 500000])"], //missing '],' and '['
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
    );
    assert_eq!("Error splitting the facet range values.", results5.error());

    env.drop_collection("coll1");
}

#[test]
fn RangeFacetsFloatRange() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("inches", field_types::FLOAT, true)];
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["name"] = json!("TV 1");
    doc["inches"] = json!(32.4);

    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["name"] = json!("TV 2");
    doc["inches"] = json!(55);

    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["name"] = json!("TV 3");
    doc["inches"] = json!(55.6);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["inches(small:[0, 55.5])"],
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

    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("small", results["facet_counts"][0]["counts"][0]["value"]);

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["inches(big:[55, 55.6])"],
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
        true,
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
        "top_values"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("big", results["facet_counts"][0]["counts"][0]["value"]);
}

#[test]
fn RangeFacetsMinMaxRange() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("inches", field_types::FLOAT, true)];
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["name"] = json!("TV 1");
    doc["inches"] = json!(32.4);

    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["name"] = json!("TV 2");
    doc["inches"] = json!(55);

    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["name"] = json!("TV 3");
    doc["inches"] = json!(55.6);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["inches(small:[0, 55], large:[55, ])"],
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

    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("large", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("small", results["facet_counts"][0]["counts"][1]["value"]);

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["inches(small:[,55])"],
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

    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("small", results["facet_counts"][0]["counts"][0]["value"]);
}

#[test]
fn RangeFacetRangeLabelWithSpace() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("name", field_types::STRING, false), field!("inches", field_types::FLOAT, true)];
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["name"] = json!("TV 1");
    doc["inches"] = json!(32.4);

    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["name"] = json!("TV 2");
    doc["inches"] = json!(55);

    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["name"] = json!("TV 3");
    doc["inches"] = json!(55.6);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["inches(small tvs with display size:[0,55])"],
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

    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("small tvs with display size", results["facet_counts"][0]["counts"][0]["value"]);
}

#[test]
fn RangeFacetRangeNegativeRanges() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![field!("team", field_types::STRING, false), field!("nrr", field_types::FLOAT, true)];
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["team"] = json!("india");
    doc["nrr"] = json!(1.353);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["team"] = json!("australia");
    doc["nrr"] = json!(-0.193);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["team"] = json!("pakistan");
    doc["nrr"] = json!(-0.400);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("3");
    doc["team"] = json!("afghanistan");
    doc["nrr"] = json!(-0.969);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("4");
    doc["team"] = json!("srilanka");
    doc["nrr"] = json!(-1.048);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("5");
    doc["team"] = json!("england");
    doc["nrr"] = json!(-1.248);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("6");
    doc["team"] = json!("bangladesh");
    doc["nrr"] = json!(-1.253);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("7");
    doc["team"] = json!("new zealand");
    doc["nrr"] = json!(1.481);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["nrr(poor:[-1.5,-1], decent:[-1,0], good:[0,2])"],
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

    assert_eq!(3 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(3, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("poor", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(3, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("decent", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(2, results["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("good", results["facet_counts"][0]["counts"][2]["value"]);
}

#[test]
fn FacetWithPhraseSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("rating", field_types::FLOAT, false)];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("rating", "DESC")];

    let coll1 = env.create_collection("coll1", 4, &fields, "rating").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("The Shawshank Redemption");
    doc["rating"] = json!(9.3);

    coll1.add(doc.dump());

    doc["id"] = json!("1");
    doc["title"] = json!("The Godfather");
    doc["rating"] = json!(9.2);

    coll1.add(doc.dump());

    let mut facets: Vec<String> = strs(&["title"]);

    let mut results = search!(
        coll1,
        r#""shawshank""#,
        ["title"],
        "",
        facets,
        sort_fields,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        2,
        "",
        30,
        4,
        "",
        1,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        4294967295i64,
        true,
        false,
        true,
        "",
        false,
        6000000,
        4,
        7,
        fallback,
        4,
        [off],
        32767,
        32767,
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
        4294967295i64,
        "exhaustive"
    )
    .get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("The Shawshank Redemption", results["facet_counts"][0]["counts"][0]["value"]);
}

#[test]
fn SampleFacetCounts() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "color", "type": "string", "facet": true}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut r#gen = Mt19937::new(137723); // use constant seed to make sure that counts don't jump around
    let distr = UniformIntDistribution::new(1, 100); // 1 to 100 inclusive

    let mut count_blue = 0;
    let mut count_red = 0;

    for i in 0..1000 {
        let mut doc = json!({});
        if distr.sample(&mut r#gen) % 2 == 0 {
            doc["color"] = json!("blue");
            count_blue += 1;
        } else {
            doc["color"] = json!("red");
            count_red += 1;
        }

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut res = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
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
        false,
        "",
        true,
        0,
        max_score,
        10,
        100
    )
    .get();
    assert_eq!(1000, res["found"].i());
    assert_eq!(1 as usize, res["facet_counts"].size());
    assert_eq!(2 as usize, res["facet_counts"][0]["counts"].size());

    // verify approximate counts
    assert!((res["facet_counts"][0]["counts"][0]["count"].i()) >= (250));
    assert!((res["facet_counts"][0]["counts"][1]["count"].i()) >= (250));
    assert!(res["facet_counts"][0]["sampled"].b());

    // when sample threshold is high, don't estimate
    res = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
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
        false,
        "",
        true,
        0,
        max_score,
        10,
        10000
    )
    .get();

    assert_eq!(1000, res["found"].i());
    assert_eq!(1 as usize, res["facet_counts"].size());
    assert_eq!(2 as usize, res["facet_counts"][0]["counts"].size());

    for i in 0..res["facet_counts"][0]["counts"].size() {
        if res["facet_counts"][0]["counts"][i]["value"].s() == "red" {
            assert_eq!(count_red, res["facet_counts"][0]["counts"][i]["count"].i());
        } else {
            assert_eq!(count_blue, res["facet_counts"][0]["counts"][i]["count"].i());
        }
    }

    assert!(!res["facet_counts"][0]["sampled"].b());

    // facet sample percent zero is treated as not sampled
    res = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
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
        false,
        "",
        true,
        0,
        max_score,
        0,
        10
    )
    .get();

    assert_eq!(1000, res["found"].i());
    assert_eq!(1 as usize, res["facet_counts"].size());
    assert_eq!(2 as usize, res["facet_counts"][0]["counts"].size());
    assert!(!res["facet_counts"][0]["sampled"].b());

    //sample slope
    res = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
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
        false,
        "",
        true,
        0,
        max_score,
        0,
        10,
        30
    )
    .get();

    assert_eq!(1000, res["found"].i());
    assert_eq!(1 as usize, res["facet_counts"].size());
    assert_eq!(2 as usize, res["facet_counts"][0]["counts"].size());
    assert!(res["facet_counts"][0]["sampled"].b());

    assert!((res["facet_counts"][0]["counts"][0]["count"].i()) >= (700));
    assert!((res["facet_counts"][0]["counts"][1]["count"].i()) >= (700));
    assert!(res["facet_counts"][0]["sampled"].b());

    res = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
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
        false,
        "",
        true,
        0,
        max_score,
        0,
        10,
        50
    )
    .get();

    assert_eq!(1000, res["found"].i());
    assert_eq!(1 as usize, res["facet_counts"].size());
    assert_eq!(2 as usize, res["facet_counts"][0]["counts"].size());
    assert!(res["facet_counts"][0]["sampled"].b());

    assert!((res["facet_counts"][0]["counts"][0]["count"].i()) >= (500));
    assert!((res["facet_counts"][0]["counts"][1]["count"].i()) >= (400));
    assert!(res["facet_counts"][0]["sampled"].b());

    // test for sample percent > 100

    let mut res_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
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
        false,
        "",
        true,
        0,
        max_score,
        200,
        0
    );

    assert!(!res_op.ok());
    assert_eq!("Value of `facet_sample_percent` must be less than 100.", res_op.error());

    // test for sample slope > 100

    res_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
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
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        120
    );

    assert!(!res_op.ok());
    assert_eq!("Value of `facet_sample_slope` must be less than 100.", res_op.error());

    //test for zero sample threshold with slope

    res_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["color"],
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
        false,
        "",
        true,
        0,
        max_score,
        0,
        0,
        97
    );

    assert!(!res_op.ok());
    assert_eq!("Value of `facet_sample_threshold` must be greater than 0 with `facet_sample_slope`.", res_op.error());
}

#[test]
fn FacetOnArrayFieldWithSpecialChars() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("tags", field_types::STRING_ARRAY, true), field!("points", field_types::INT32, true)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["tags"] = json!(json!(["gamma"]));
    doc["points"] = json!(10);
    assert!(coll1.add(doc.dump()).ok());

    doc["tags"] = json!(json!(["alpha", "| . |", "beta", "gamma"]));
    doc["points"] = json!(10);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "*", EMPTY, "", ["tags"], EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(4 as usize, results["facet_counts"][0]["counts"].size());

    for i in 0..results["facet_counts"][0]["counts"].size() {
        let mut fvalue = results["facet_counts"][0]["counts"][i]["value"].s();
        if fvalue == "gamma" {
            assert_eq!(2, results["facet_counts"][0]["counts"][i]["count"].i());
        } else {
            assert_eq!(1, results["facet_counts"][0]["counts"][i]["count"].i());
        }
    }
}

#[test]
fn FloatFieldValueTruncation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("tags", field_types::STRING_ARRAY, true), field!("points", field_types::FLOAT, true)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["tags"] = json!(json!(["gamma"]));
    doc["points"] = json!(300);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "*", EMPTY, "", ["points"], EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());

    assert_eq!("300", results["facet_counts"][0]["counts"][0]["value"].s());
}

#[test]
fn FacetingReturnParent() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "value.color", "type": "string", "optional": false, "facet": true },
          {"name": "value.r", "type": "int32", "optional": false, "facet": true },
          {"name": "value.g", "type": "int32", "optional": false, "facet": true },
          {"name": "value.b", "type": "int32", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "value": {
            "color": "red",
            "r": 255,
            "g": 0,
            "b": 0
        }
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "value": {
            "color": "blue",
            "r": 0,
            "g": 0,
            "b": 255
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["value.color"],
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
        ["value.color"]
    );

    if !search_op.ok() {
        FAIL();
    }
    let mut results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(
        "{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}",
        results["facet_counts"][0]["counts"][0]["parent"].dump()
    );
    assert_eq!("red", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(
        "{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}",
        results["facet_counts"][0]["counts"][1]["parent"].dump()
    );
    assert_eq!("blue", results["facet_counts"][0]["counts"][1]["value"]);

    //not passing facet_fields in facet_return_parent list will only return facet value, not immediate parent for those field
    search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["value.color"],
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
        EMPTY
    );

    if !search_op.ok() {
        FAIL();
    }
    results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("red", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("blue", results["facet_counts"][0]["counts"][1]["value"]);

    search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["value.color", "value.r"],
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
        ["value.r"]
    );

    if !search_op.ok() {
        FAIL();
    }
    results = search_op.get();
    assert_eq!(2 as usize, results["facet_counts"].size());

    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("red", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("blue", results["facet_counts"][0]["counts"][1]["value"]);

    assert_eq!(2 as usize, results["facet_counts"][1]["counts"].size());
    assert_eq!(
        "{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}",
        results["facet_counts"][1]["counts"][0]["parent"].dump()
    );
    assert_eq!("0", results["facet_counts"][1]["counts"][0]["value"]);
    assert_eq!(
        "{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}",
        results["facet_counts"][1]["counts"][1]["parent"].dump()
    );
    assert_eq!("255", results["facet_counts"][1]["counts"][1]["value"]);

    //return parent for multiple facet fields
    search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["value.color", "value.r", "value.g", "value.b"],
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
        ["value.r", "value.g", "value.b"]
    );

    if !search_op.ok() {
        FAIL();
    }
    results = search_op.get();
    assert_eq!(4 as usize, results["facet_counts"].size());

    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("red", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("blue", results["facet_counts"][0]["counts"][1]["value"]);

    assert_eq!(2 as usize, results["facet_counts"][1]["counts"].size());
    assert_eq!(
        "{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}",
        results["facet_counts"][1]["counts"][0]["parent"].dump()
    );
    assert_eq!("0", results["facet_counts"][1]["counts"][0]["value"]);
    assert_eq!(
        "{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}",
        results["facet_counts"][1]["counts"][1]["parent"].dump()
    );
    assert_eq!("255", results["facet_counts"][1]["counts"][1]["value"]);

    assert_eq!(1 as usize, results["facet_counts"][2]["counts"].size());
    assert_eq!("0", results["facet_counts"][2]["counts"][0]["value"]);

    //same facet value appearing in multiple records can return any parent
    assert!(
        ("{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}" == results["facet_counts"][2]["counts"][0]["parent"].dump())
            || ("{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}"
                == results["facet_counts"][2]["counts"][0]["parent"].dump())
    );

    assert_eq!(2 as usize, results["facet_counts"][3]["counts"].size());
    assert_eq!(
        "{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}",
        results["facet_counts"][3]["counts"][0]["parent"].dump()
    );
    assert_eq!("0", results["facet_counts"][3]["counts"][0]["value"]);
    assert_eq!(
        "{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}",
        results["facet_counts"][3]["counts"][1]["parent"].dump()
    );
    assert_eq!("255", results["facet_counts"][3]["counts"][1]["value"]);

    //should support dynamic fields
    search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["value.color", "value.r"],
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
        ["value.*"]
    );

    if !search_op.ok() {
        FAIL();
    }
    results = search_op.get();
    assert_eq!(2 as usize, results["facet_counts"].size());

    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("red", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("blue", results["facet_counts"][0]["counts"][1]["value"]);

    assert_eq!(2 as usize, results["facet_counts"][1]["counts"].size());
    assert_eq!(
        "{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}",
        results["facet_counts"][1]["counts"][0]["parent"].dump()
    );
    assert_eq!("0", results["facet_counts"][1]["counts"][0]["value"]);
    assert_eq!(
        "{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}",
        results["facet_counts"][1]["counts"][1]["parent"].dump()
    );
    assert_eq!("255", results["facet_counts"][1]["counts"][1]["value"]);

    //pure wildcard
    search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["value.color", "value.r"],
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
        ["*"]
    );

    if !search_op.ok() {
        FAIL();
    }
    results = search_op.get();
    assert_eq!(2 as usize, results["facet_counts"].size());

    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("red", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("blue", results["facet_counts"][0]["counts"][1]["value"]);

    assert_eq!(2 as usize, results["facet_counts"][1]["counts"].size());
    assert_eq!(
        "{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}",
        results["facet_counts"][1]["counts"][0]["parent"].dump()
    );
    assert_eq!("0", results["facet_counts"][1]["counts"][0]["value"]);
    assert_eq!(
        "{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}",
        results["facet_counts"][1]["counts"][1]["parent"].dump()
    );
    assert_eq!("255", results["facet_counts"][1]["counts"][1]["value"]);
}

#[test]
fn FacetingReturnParentDeepNested() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "product.specification.detail.width", "type": "int32", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
       "product" : {
            "specification": {
                "detail" : {
                    "width": 25
                }
            }
        }
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "product" : {
            "specification": {
                "detail" : {
                    "width": 30
                }
            }
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["product.specification.detail.width"],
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
        ["product.specification.detail.width"]
    );

    if !search_op.ok() {
        FAIL();
    }
    let mut results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("{\"width\":30}", results["facet_counts"][0]["counts"][0]["parent"].dump());
    assert_eq!("30", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("{\"width\":25}", results["facet_counts"][0]["counts"][1]["parent"].dump());
    assert_eq!("25", results["facet_counts"][0]["counts"][1]["value"]);
}

#[test]
fn FacetingReturnParentObject() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "value", "type": "object", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "value": {
            "color": "red",
            "r": 255,
            "g": 0,
            "b": 0
        }
    }"#,
    );

    let mut doc2 = parse(
        r#"{
        "value": {
            "color": "blue",
            "r": 0,
            "g": 0,
            "b": 255
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    add_op = coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["value.color"],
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
        ["value.color"]
    );

    if !search_op.ok() {
        FAIL();
    }
    let mut results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(
        "{\"b\":0,\"color\":\"red\",\"g\":0,\"r\":255}",
        results["facet_counts"][0]["counts"][0]["parent"].dump()
    );
    assert_eq!("red", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(
        "{\"b\":255,\"color\":\"blue\",\"g\":0,\"r\":0}",
        results["facet_counts"][0]["counts"][1]["parent"].dump()
    );
    assert_eq!("blue", results["facet_counts"][0]["counts"][1]["value"]);
}

#[test]
fn FacetingReturnParentArrayFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "tags.id", "type": "string[]", "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "tags": [
            {
                "id": "tag-1",
                "name": "name for tag-1"
            },
            {
                "id": "tag-2",
                "name": "name for tag-2"
            }
        ]
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["tags.id"],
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
        ["tags.id"]
    );

    if !search_op.ok() {
        FAIL();
    }
    let mut results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(
        "{\"id\":\"tag-2\",\"name\":\"name for tag-2\"}",
        results["facet_counts"][0]["counts"][0]["parent"].dump()
    );
    assert_eq!("tag-2", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(
        "{\"id\":\"tag-1\",\"name\":\"name for tag-1\"}",
        results["facet_counts"][0]["counts"][1]["parent"].dump()
    );
    assert_eq!("tag-1", results["facet_counts"][0]["counts"][1]["value"]);
}

#[test]
fn FacetingReturnParentArrayFields2() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "nestedCategories", "type": "object"},
          {"name": "nestedCategories.categories.FullPath", "type": "string[]", "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "nestedCategories": {
            "categories": [
                {"FullPath": "foobar"}
            ]
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["nestedCategories.categories.FullPath"],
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
        ["nestedCategories.categories.FullPath"]
    );

    if !search_op.ok() {
        FAIL();
    }
    let mut results = search_op.get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(r#"{"FullPath":"foobar"}"#, results["facet_counts"][0]["counts"][0]["parent"].dump());
    assert_eq!("foobar", results["facet_counts"][0]["counts"][0]["value"]);
}

#[test]
fn FacetingReturnParentArrayFields3() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "nestedCategories", "type": "object"},
          {"name": "nestedCategories.categories", "type": "string[]", "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "nestedCategories": {
            "categories": [
                "hello", "world"
            ]
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["nestedCategories.categories"],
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
        ["nestedCategories.categories"]
    );

    if !search_op.ok() {
        FAIL();
    }
    let mut results = search_op.get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("{\"categories\":[\"hello\",\"world\"]}", results["facet_counts"][0]["counts"][0]["parent"].dump());
    assert_eq!("world", results["facet_counts"][0]["counts"][0]["value"]);

    assert_eq!("{\"categories\":[\"hello\",\"world\"]}", results["facet_counts"][0]["counts"][1]["parent"].dump());
    assert_eq!("hello", results["facet_counts"][0]["counts"][1]["value"]);
}

#[test]
fn FacetSortByAlpha() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "phone", "type": "string", "optional": false, "facet": true },
          {"name": "brand", "type": "string", "optional": false, "facet": true },
          {"name": "rating", "type": "float", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = json!({});

    doc["phone"] = json!("Oneplus 11R");
    doc["brand"] = json!("Oneplus");
    doc["rating"] = json!(4.6);
    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("Fusion Plus");
    doc["brand"] = json!("Moto");
    doc["rating"] = json!(4.2);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("S22 Ultra");
    doc["brand"] = json!("Samsung");
    doc["rating"] = json!(4.1);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("GT Master");
    doc["brand"] = json!("Realme");
    doc["rating"] = json!(4.4);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("T2");
    doc["brand"] = json!("Vivo");
    doc["rating"] = json!(4.0);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("Mi 6");
    doc["brand"] = json!("Xiaomi");
    doc["rating"] = json!(3.9);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("Z6 Lite");
    doc["brand"] = json!("Iqoo");
    doc["rating"] = json!(4.3);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    //sort facets by phone in asc order
    let mut search_op = search!(coll1, "*", EMPTY, "", ["phone(sort_by:_alpha:asc)"], EMPTY, [2]);

    if !search_op.ok() {
        FAIL();
    }

    let mut results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(7 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Fusion Plus", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("GT Master", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!("Mi 6", results["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!("Oneplus 11R", results["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!("S22 Ultra", results["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!("T2", results["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!("Z6 Lite", results["facet_counts"][0]["counts"][6]["value"]);

    //sort facets by brand in desc order
    search_op = search!(coll1, "*", EMPTY, "", ["brand(sort_by:_alpha:desc)"], EMPTY, [2]);

    if !search_op.ok() {
        FAIL();
    }

    results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(7 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Xiaomi", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("Vivo", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!("Samsung", results["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!("Realme", results["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!("Oneplus", results["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!("Moto", results["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!("Iqoo", results["facet_counts"][0]["counts"][6]["value"]);

    //sort facets by brand in desc order and phone by asc order
    search_op = search!(coll1, "*", EMPTY, "", ["brand(sort_by:_alpha:desc)", "phone(sort_by:_alpha:asc)"], EMPTY, [2]);

    if !search_op.ok() {
        FAIL();
    }

    results = search_op.get();
    assert_eq!(2 as usize, results["facet_counts"].size());

    assert_eq!(7 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Xiaomi", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("Vivo", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!("Samsung", results["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!("Realme", results["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!("Oneplus", results["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!("Moto", results["facet_counts"][0]["counts"][5]["value"]);
    assert_eq!("Iqoo", results["facet_counts"][0]["counts"][6]["value"]);

    assert_eq!(7 as usize, results["facet_counts"][1]["counts"].size());
    assert_eq!("Fusion Plus", results["facet_counts"][1]["counts"][0]["value"]);
    assert_eq!("GT Master", results["facet_counts"][1]["counts"][1]["value"]);
    assert_eq!("Mi 6", results["facet_counts"][1]["counts"][2]["value"]);
    assert_eq!("Oneplus 11R", results["facet_counts"][1]["counts"][3]["value"]);
    assert_eq!("S22 Ultra", results["facet_counts"][1]["counts"][4]["value"]);
    assert_eq!("T2", results["facet_counts"][1]["counts"][5]["value"]);
    assert_eq!("Z6 Lite", results["facet_counts"][1]["counts"][6]["value"]);
}

#[test]
fn FacetSortByOtherField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "receipe", "type": "object", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "receipe": {
            "name": "cheese pizza",
            "calories": 300,
            "origin": "america"
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc2 = parse(
        r#"{
          "receipe": {
            "name": "noodles",
            "calories": 250,
            "origin": "china"
        }
    }"#,
    );

    add_op = coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc3 = parse(
        r#"{
          "receipe": {
            "name": "hamburger",
            "calories": 350,
            "origin": "america"
        }
    }"#,
    );

    add_op = coll1.add_with(doc3.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc4 = parse(
        r#"{
          "receipe": {
            "name": "schezwan rice",
            "calories": 150,
            "origin": "china"
        }
    }"#,
    );

    add_op = coll1.add_with(doc4.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc5 = parse(
        r#"{
          "receipe": {
            "name": "butter chicken",
            "calories": 270,
            "origin": "india"
        }
    }"#,
    );

    add_op = coll1.add_with(doc5.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // use facet counts as tie-breaker
    let mut doc6 = parse(
        r#"{
          "receipe": {
            "name": "pasta",
            "calories": 270,
            "origin": "italy"
        }
    }"#,
    );

    add_op = coll1.add_with(doc6.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc7 = parse(
        r#"{
          "receipe": {
            "name": "butter chicken",
            "calories": 270,
            "origin": "india"
        }
    }"#,
    );

    add_op = coll1.add_with(doc7.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    //search by calories in asc order
    let mut search_op = search!(coll1, "*", EMPTY, "", ["receipe.name(sort_by:receipe.calories:asc)"], EMPTY, [2]);

    if !search_op.ok() {
        FAIL();
    }
    let mut results = search_op.get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(6 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("schezwan rice", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("noodles", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!("pasta", results["facet_counts"][0]["counts"][2]["value"]); //pasta and butter chicken both have same value `calories`
    assert_eq!("butter chicken", results["facet_counts"][0]["counts"][3]["value"]); // but will consider count of facets as tie breaker
    assert_eq!("cheese pizza", results["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!("hamburger", results["facet_counts"][0]["counts"][5]["value"]);

    //search by calories in desc order
    search_op = search!(coll1, "*", EMPTY, "", ["receipe.name(sort_by:receipe.calories:desc)"], EMPTY, [2]);

    if !search_op.ok() {
        FAIL();
    }
    results = search_op.get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(6 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("hamburger", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("cheese pizza", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!("butter chicken", results["facet_counts"][0]["counts"][2]["value"]); //pasta and butter chicken both have same value `calories`
    assert_eq!("pasta", results["facet_counts"][0]["counts"][3]["value"]); // but will consider count of facets as tie breaker
    assert_eq!("noodles", results["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!("schezwan rice", results["facet_counts"][0]["counts"][5]["value"]);
}

#[test]
fn FacetSortByOtherFloatField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "investment", "type": "object", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc1 = parse(
        r#"{
        "investment": {
            "name": "Term Deposits",
            "interest_rate": 7.1,
            "class": "fixed"
        }
    }"#,
    );

    let mut add_op = coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc2 = parse(
        r#"{
         "investment": {
            "name": "Gold",
            "interest_rate": 5.4,
            "class": "fixed"
        }
    }"#,
    );

    add_op = coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc3 = parse(
        r#"{
          "investment": {
            "name": "Mutual Funds",
            "interest_rate": 12,
            "class": "equity"
        }
    }"#,
    );

    add_op = coll1.add_with(doc3.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc4 = parse(
        r#"{
          "investment": {
            "name": "Land",
            "interest_rate": 9.1,
            "class": "real estate"
        }
    }"#,
    );

    add_op = coll1.add_with(doc4.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc5 = parse(
        r#"{
          "investment": {
            "name": "Bonds",
            "interest_rate": 7.24,
            "class": "g-sec"
        }
    }"#,
    );

    add_op = coll1.add_with(doc5.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc6 = parse(
        r#"{
          "investment": {
            "name": "Bitcoin",
            "interest_rate": 12,
            "class": "crypto"
        }
    }"#,
    );

    add_op = coll1.add_with(doc6.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut doc7 = parse(
        r#"{
          "investment": {
            "name": "Mutual Funds",
            "interest_rate": 12,
            "class": "eqity"
        }
    }"#,
    );

    add_op = coll1.add_with(doc7.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    //search by calories in asc order
    let mut search_op =
        search!(coll1, "*", EMPTY, "", ["investment.name(sort_by:investment.interest_rate:asc)"], EMPTY, [2]);

    if !search_op.ok() {
        FAIL();
    }
    let mut results = search_op.get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(6 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Gold", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("Term Deposits", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!("Bonds", results["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!("Land", results["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!("Bitcoin", results["facet_counts"][0]["counts"][4]["value"]); //Mutual Funds and Bitcoin have same val `interest_rate`
    assert_eq!("Mutual Funds", results["facet_counts"][0]["counts"][5]["value"]); // but will consider count of facets as tiebreaker

    //search by calories in desc order
    search_op = search!(coll1, "*", EMPTY, "", ["investment.name(sort_by:investment.interest_rate:desc)"], EMPTY, [2]);

    if !search_op.ok() {
        FAIL();
    }
    results = search_op.get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(6 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Mutual Funds", results["facet_counts"][0]["counts"][0]["value"]); //Mutual Funds and Bitcoin have same val `interest_rate`
    assert_eq!("Bitcoin", results["facet_counts"][0]["counts"][1]["value"]); // but will consider count of facets as tiebreaker
    assert_eq!("Land", results["facet_counts"][0]["counts"][2]["value"]);
    assert_eq!("Bonds", results["facet_counts"][0]["counts"][3]["value"]);
    assert_eq!("Term Deposits", results["facet_counts"][0]["counts"][4]["value"]);
    assert_eq!("Gold", results["facet_counts"][0]["counts"][5]["value"]);
}

#[test]
fn FacetSortValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "phone", "type": "string", "optional": false, "facet": true },
          {"name": "brand", "type": "string", "optional": false, "facet": true },
          {"name": "rating", "type": "float", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = json!({});

    doc["phone"] = json!("Oneplus 11R");
    doc["brand"] = json!("Oneplus");
    doc["rating"] = json!(4.6);
    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("Fusion Plus");
    doc["brand"] = json!("Moto");
    doc["rating"] = json!(4.2);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("S22 Ultra");
    doc["brand"] = json!("Samsung");
    doc["rating"] = json!(4.1);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    //try sort on non string field
    let mut search_op = search!(coll1, "*", EMPTY, "", ["rating(sort_by:_alpha:desc)"], EMPTY, [2]);

    assert_eq!(400, search_op.code());
    assert_eq!("Facet field should be string type to apply alpha sort.", search_op.error());

    //try sort by string field
    search_op = search!(coll1, "*", EMPTY, "", ["phone(sort_by:brand:desc)"], EMPTY, [2]);

    assert_eq!(400, search_op.code());
    assert_eq!("Sort field should be non string type to apply sort.", search_op.error());

    //incorrect syntax
    search_op = search!(coll1, "*", EMPTY, "", ["phone(sort_by:desc)"], EMPTY, [2]);

    assert_eq!(400, search_op.code());
    assert_eq!("Invalid sort format.", search_op.error());

    search_op = search!(coll1, "*", EMPTY, "", ["phone(sort:_alpha:desc)"], EMPTY, [2]);

    assert_eq!(400, search_op.code());
    assert_eq!("Invalid facet param `sort`.", search_op.error());

    //invalid param
    search_op = search!(coll1, "*", EMPTY, "", ["phone(sort_by:_alpha:foo)"], EMPTY, [2]);

    assert_eq!(400, search_op.code());
    assert_eq!("Invalid sort param.", search_op.error());

    //whitespace is allowed
    search_op = search!(coll1, "*", EMPTY, "", ["phone(  sort_by: _alpha : asc)"], EMPTY, [2]);

    if !search_op.ok() {
        FAIL();
    }

    let mut results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(3 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Fusion Plus", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!("Oneplus 11R", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!("S22 Ultra", results["facet_counts"][0]["counts"][2]["value"]);

    //facet sort with facet query should work
    search_op = search!(
        coll1,
        "*",
        query_fields,
        "",
        ["phone(sort_by:_alpha:desc)"],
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
        "phone: plus",
        30,
        4,
        "",
        1,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        4294967295i64,
        true,
        false,
        true,
        "",
        false,
        6000000,
        4,
        7,
        fallback,
        4,
        [off],
        32767,
        32767,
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
        4294967295i64,
        "exhaustive"
    );

    results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Fusion Plus", results["facet_counts"][0]["counts"][0]["value"]);
}

#[test]
fn FacetQueryWithDifferentLocale() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "phone", "type": "string", "optional": false, "facet": true },
          {"name": "brand", "type": "string", "optional": false, "facet": true },
          {"name": "rating", "type": "float", "optional": false, "facet": true }
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = json!({});
    doc["phone"] = json!("çapeta");
    doc["brand"] = json!("Samsung");
    doc["rating"] = json!(4.1);
    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["phone"] = json!("teléfono justo");
    doc["brand"] = json!("Oneplus");
    doc["rating"] = json!(4.6);
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(
        coll1,
        "*",
        query_fields,
        "",
        ["phone(sort_by:_alpha:desc)"],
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
        "phone: ç",
        30,
        4,
        "",
        1,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        4294967295i64,
        true,
        false,
        true,
        "",
        false,
        6000000,
        4,
        7,
        fallback,
        4,
        [off],
        32767,
        32767,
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
        4294967295i64,
        "exhaustive"
    );

    let mut results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("çapeta", results["facet_counts"][0]["counts"][0]["value"]);

    search_op = search!(
        coll1,
        "*",
        query_fields,
        "",
        ["phone(sort_by:_alpha:desc)"],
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
        "phone: telé",
        30,
        4,
        "",
        1,
        "",
        "",
        EMPTY,
        3,
        "<mark>",
        "</mark>",
        EMPTY,
        4294967295i64,
        true,
        false,
        true,
        "",
        false,
        6000000,
        4,
        7,
        fallback,
        4,
        [off],
        32767,
        32767,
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
        4294967295i64,
        "exhaustive"
    );

    results = search_op.get();
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("teléfono justo", results["facet_counts"][0]["counts"][0]["value"]);
}

#[test]
#[ignore = "n/a: v31 facet_index_t internals (fhash int64 map); see not_applicable.tsv"]
fn FhashInt64MapTest() {}

#[test]
fn RangeFacetTestWithGroupBy() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("place", field_types::STRING, false),
        field!("state", field_types::STRING, true),
        field!("visitors", field_types::INT32, true),
        field!("rating", field_types::FLOAT, true),
        field!("trackingFrom", field_types::INT32, true),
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();
    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["place"] = json!("Mysore Palace");
    doc1["state"] = json!("Karnataka");
    doc1["visitors"] = json!(235486);
    doc1["rating"] = json!(4.5);
    doc1["trackingFrom"] = json!(1900);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["place"] = json!("Hampi");
    doc2["state"] = json!("Karnataka");
    doc2["visitors"] = json!(201022);
    doc2["rating"] = json!(4.5);
    doc2["trackingFrom"] = json!(1900);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["place"] = json!("Mahabalipuram");
    doc3["state"] = json!("TamilNadu");
    doc3["visitors"] = json!(174684);
    doc3["rating"] = json!(3.8);
    doc3["trackingFrom"] = json!(1900);

    let mut doc4 = json!({});
    doc4["id"] = json!("3");
    doc4["place"] = json!("Meenakshi Amman Temple");
    doc4["state"] = json!("TamilNadu");
    doc4["visitors"] = json!(246676);
    doc4["rating"] = json!(4.5);
    doc4["trackingFrom"] = json!(2000);

    let mut doc5 = json!({});
    doc5["id"] = json!("4");
    doc5["place"] = json!("Staue of Unity");
    doc5["state"] = json!("Gujarat");
    doc5["visitors"] = json!(345878);
    doc5["rating"] = json!(3.8);
    doc5["trackingFrom"] = json!(2000);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());
    assert!(coll1.add(doc4.dump()).ok());
    assert!(coll1.add(doc5.dump()).ok());

    let mut result = search!(
        coll1,
        "Karnataka",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000], VeryBusy:[200000, 500000])"],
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
    );
    if !result.ok() {}

    let mut results = result.get();

    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("VeryBusy", results["facet_counts"][0]["counts"][0]["value"].s());

    //apply group_by
    result = search!(
        coll1,
        "*",
        ["state"],
        "",
        ["visitors(Busy:[0, 200000], VeryBusy:[200000, 500000])"],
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
        ["rating"],
        10,
        "<mark>",
        "</mark>",
        EMPTY,
        1000,
        true,
        false,
        true,
        "",
        true
    );

    if !result.ok() {}

    results = result.get();

    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("VeryBusy", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("Busy", results["facet_counts"][0]["counts"][1]["value"].s());

    assert_eq!(2 as usize, results["grouped_hits"].size());

    assert_eq!(2 as usize, results["grouped_hits"][0]["hits"].size());
    assert_eq!(3.8, results["grouped_hits"][0]["group_key"][0]);

    assert_eq!(3 as usize, results["grouped_hits"][1]["hits"].size());
    assert_eq!(4.5, results["grouped_hits"][1]["group_key"][0]);

    env.drop_collection("coll1");
}

#[test]
fn RangeFacetAlphanumericLabels() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> =
        vec![field!("monuments", field_types::STRING, false), field!("year", field_types::INT32, true)];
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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["monuments"] = json!("Statue Of Unity");
    doc["year"] = json!(2018);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["monuments"] = json!("Taj Mahal");
    doc["year"] = json!(1653);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["monuments"] = json!("Mysore Palace");
    doc["year"] = json!(1897);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("3");
    doc["monuments"] = json!("Chennakesava Temple");
    doc["year"] = json!(1117);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["year(10thAD:[1000,1500], 15thAD:[1500,2000], 20thAD:[2000, ])"],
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

    assert_eq!(3 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!(2, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("15thAD", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);
    assert_eq!("20thAD", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][2]["count"]);
    assert_eq!("10thAD", results["facet_counts"][0]["counts"][2]["value"]);
}

#[test]
fn RejectCoerciveTypeChangeForFaceting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![field!("years", field_types::INT64_ARRAY, true)];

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
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["years"] = json!(json!([2000, 2010, 2020]));
    assert!(coll1.add(doc.dump()).ok());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "years", "drop": true},
            {"name": "years", "type": "string[]", "facet": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Field `years` cannot be altered from `int64[]` to `string[]`: only widening or same-meaning type changes are allowed.",
        alter_op.error()
    );
}

#[test]
fn RangeFacetsWithSortDisabled() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false, false, true, "", 1),
        field!("brand", field_types::STRING, true, false, true, "", 0),
        field!("price", field_types::FLOAT, true, false, true, "", 0),
    ];

    let mut coll2 = env
        .create_collection_with(
            "coll2",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc = json!({});
    doc["name"] = json!("keyboard");
    doc["id"] = json!("pd-1");
    doc["brand"] = json!("Logitech");
    doc["price"] = json!(49.99);
    assert!(coll2.add(doc.dump()).ok());

    doc["name"] = json!("mouse");
    doc["id"] = json!("pd-2");
    doc["brand"] = json!("Logitech");
    doc["price"] = json!(29.99);
    assert!(coll2.add(doc.dump()).ok());

    let mut results = search!(
        coll2,
        "*",
        EMPTY,
        "brand:=Logitech",
        ["price(Low:[0, 30], Medium:[30, 75], High:[75, ])"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true]
    );

    //if no facet index is provided then it uses hash index
    //hash index requires sort enabled for field for range faceting

    assert!(!results.ok());
    assert_eq!("Range facets require sort enabled for the field.", results.error());
}

#[test]
fn FacetSearchIndexTypeValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("attribute.title", field_types::STRING, true),
        field!("attribute.category", field_types::STRING, true),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();
    let mut doc = json!({});
    doc["attribute.title"] = json!("Foobar");
    doc["attribute.category"] = json!("shoes");
    assert!(coll1.add(doc.dump()).ok());

    let mut res_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["attribute.*"],
        EMPTY,
        [2],
        1,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        5,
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
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        4294967295i64,
        "top_values"
    );

    assert!(res_op.ok(), "{}", res_op.error());

    res_op = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["attribute.*"],
        EMPTY,
        [2],
        1,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        5,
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
        false,
        "",
        true,
        0,
        max_score,
        100,
        0,
        0,
        4294967295i64,
        ""
    );

    assert!(res_op.ok(), "{}", res_op.error());
}

#[test]
fn TopKFaceting() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, true, false, true, "", 1),
        field!("price", field_types::FLOAT, true, false, true, "", 0),
    ];

    let mut coll2 = env
        .create_collection_with(
            "coll2",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    let mut doc = json!({});
    for i in 0..500 {
        doc["name"] = json!("jeans");
        doc["price"] = json!(49.99);
        assert!(coll2.add(doc.dump()).ok());

        doc["name"] = json!("narrow jeans");
        doc["price"] = json!(29.99);
        assert!(coll2.add(doc.dump()).ok());
    }

    //normal facet
    let mut results = search!(coll2, "jeans", ["name"], "", ["name"], EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("name", results["facet_counts"][0]["field_name"]);
    assert_eq!(2 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("jeans", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(500, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("narrow jeans", results["facet_counts"][0]["counts"][1]["value"]);
    assert_eq!(500, results["facet_counts"][0]["counts"][1]["count"]);

    //facet with top_k
    results = search!(coll2, "jeans", ["name"], "", ["name(top_k:true)"], EMPTY, [2], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("name", results["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("jeans", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(250, results["facet_counts"][0]["counts"][0]["count"]);

    //some are facets with top-K
    results =
        search!(coll2, "jeans", ["name"], "", ["name(top_k:true)", "price"], EMPTY, [2], 10, 1, FREQUENCY, [true])
            .get();

    assert_eq!(2 as usize, results["facet_counts"].size());

    assert_eq!("name", results["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("jeans", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(250, results["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("price", results["facet_counts"][1]["field_name"]);
    assert_eq!(2 as usize, results["facet_counts"][1]["counts"].size());
    assert_eq!("49.99", results["facet_counts"][1]["counts"][0]["value"]);
    assert_eq!(500, results["facet_counts"][1]["counts"][0]["count"]);
    assert_eq!("29.99", results["facet_counts"][1]["counts"][1]["value"]);
    assert_eq!(500, results["facet_counts"][1]["counts"][1]["count"]);
}

#[test]
fn TopKFacetValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, true, false, true, "", 1),
        field!("price", field_types::FLOAT, true, false, true, "", 1),
    ];

    let mut coll2 = env
        .create_collection_with(
            "coll2",
            1,
            &fields,
            "",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((EMPTY).clone()),
                Arg::from((EMPTY).clone()),
            ],
        )
        .get();

    //'=' separator instead of ":"
    let mut results = search!(coll2, "jeans", ["name"], "", ["name(top_k=true)"], EMPTY, [2], 10, 1, FREQUENCY, [true]);

    assert!(!results.ok());
    assert_eq!("Invalid facet format.", results.error());

    //typo in top_k
    results = search!(coll2, "jeans", ["name"], "", ["name(top-k:true)"], EMPTY, [2], 10, 1, FREQUENCY, [true]);
    assert!(!results.ok());
    assert_eq!("Invalid facet param `top-k`.", results.error());

    results = search!(coll2, "jeans", ["name"], "", ["name(topk:true)"], EMPTY, [2], 10, 1, FREQUENCY, [true]);
    assert!(!results.ok());
    assert_eq!("Invalid facet param `topk`.", results.error());

    //value should be boolean
    results = search!(coll2, "jeans", ["name"], "", ["name(top_k:10)"], EMPTY, [2], 10, 1, FREQUENCY, [true]);
    assert!(!results.ok());
    assert_eq!("top_k string format is invalid.", results.error());

    //correct val
    results = search!(coll2, "jeans", ["name"], "", ["name(top_k:false)"], EMPTY, [2], 10, 1, FREQUENCY, [true]);
    assert!(results.ok(), "{}", results.error());

    //with sort params
    results = search!(
        coll2,
        "jeans",
        ["name"],
        "",
        ["name(top_k:false, sort_by:_alpha:desc)"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true]
    );
    assert!(results.ok(), "{}", results.error());

    results = search!(
        coll2,
        "jeans",
        ["name"],
        "",
        ["name(top_k:false, sort_by:price:desc)"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true]
    );
    assert!(results.ok(), "{}", results.error());

    //with range facets
    results = search!(
        coll2,
        "jeans",
        ["name"],
        "",
        ["price(top_k:false, economic:[0, 30], Luxury:[30, 50])"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true]
    );
    assert!(results.ok(), "{}", results.error());

    results = search!(
        coll2,
        "jeans",
        ["name"],
        "",
        ["price(economic:[0, 30], top_k:true, Luxury:[30, 50])"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true]
    );
    assert!(results.ok(), "{}", results.error());

    results = search!(
        coll2,
        "jeans",
        ["name"],
        "",
        ["price(economic:[0, 30], Luxury:[30, 50], top_k:true)"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true]
    );
    assert!(results.ok(), "{}", results.error());

    //missing , seperator
    results = search!(
        coll2,
        "jeans",
        ["name"],
        "",
        ["price(economic:[0, 30], Luxury:[30, 50] top_k:true)"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true]
    );
    assert!(!results.ok());
    assert_eq!("Invalid facet format.", results.error());

    results = search!(
        coll2,
        "jeans",
        ["name"],
        "",
        ["name(top_k:false sort_by:_alpha:desc)"],
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true]
    );
    assert!(!results.ok());
    assert_eq!("top_k string format is invalid.", results.error());
}

#[test]
fn IgnoreMissingFacetByFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
                "name": "test",
                "enable_nested_fields": true,
                "fields": [
                    {
                        "name": "count-.*",
                        "type": "int64",
                        "facet": true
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
        "count-100": 123
    }"#,
        )
        .dump(),
    );

    assert!(add_op.ok(), "{}", add_op.error());

    let mut validate_field_names = true;

    let mut res_op = search!(
        coll,
        "*",
        EMPTY,
        "",
        ["count-200"],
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
    assert_eq!("Could not find a facet field named `count-200` in the schema.", res_op.error());

    validate_field_names = false.clone();

    res_op = search!(
        coll,
        "*",
        EMPTY,
        "",
        ["count-200"],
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
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(0 as usize, res["facet_counts"].size());
}

#[test]
fn FacetingWithNegativeInt() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
                "name": "test",
                "fields": [
                    {
                        "name": "points",
                        "type": "int32",
                        "facet": true
                    }
                ]
                }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());

    let mut coll = env.get_collection("test").unwrap();

    let mut doc = parse(
        r#"{
        "points": 20
    }"#,
    );
    coll.add(doc.dump());

    doc["points"] = json!(10);
    coll.add(doc.dump());

    doc["points"] = json!(-5);
    coll.add(doc.dump());

    let mut results =
        search!(coll, "*", EMPTY, "", ["points"], EMPTY, [0], 10, 1, FREQUENCY, [false], 10, EMPTY, EMPTY, 10).get();

    assert_float_eq(8.333333333333334, &results["facet_counts"][0]["stats"]["avg"]);
    assert_float_eq(20, &results["facet_counts"][0]["stats"]["max"]);
    assert_float_eq(-5, &results["facet_counts"][0]["stats"]["min"]);
    assert_float_eq(25, &results["facet_counts"][0]["stats"]["sum"]);
}

#[test]
fn FacetSearchWithFieldLevelSymbolsToIndex() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    // symbols_to_index defined at collection level
    let mut schema2 = parse(
        r#"{
        "name": "test3",
        "fields": [
            {
                "name": "name",
                "type": "string",
                "facet": true,
                "optional": false,
                "index": true,
                "sort": true,
                "infix": false,
                "locale": "",
                "stem": false,
                "stem_dictionary": "",
                "store": true
            }
        ],
        "default_sorting_field": "",
        "enable_nested_fields": false,
        "symbols_to_index": ["+"]
    }"#,
    );

    let mut collection_create_op2 = env.create_collection_json(schema2.clone());
    assert!(collection_create_op2.ok(), "{}", collection_create_op2.error());
    let mut coll2 = collection_create_op2.get();

    let mut doc = json!({});
    doc["name"] = json!("C++");
    let mut add_op2 = coll2.add(doc.dump());
    assert!(add_op2.ok(), "{}", add_op2.error());

    let mut search_op2 = search!(
        coll2,
        "*",
        EMPTY,
        "",
        ["name"],
        EMPTY,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "name:C++"
    );

    assert!(search_op2.ok(), "{}", search_op2.error());
    let mut results2 = search_op2.get();

    assert_eq!(1 as usize, results2["facet_counts"].size());
    assert_eq!("name", results2["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, results2["facet_counts"][0]["counts"].size());
    assert_eq!("C++", results2["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(1, results2["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("<mark>C++</mark>", results2["facet_counts"][0]["counts"][0]["highlighted"]);

    // Also test regular search to ensure the document is indexed correctly
    let mut regular_search2 =
        search!(coll2, "C++", ["name"], "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true]);
    assert!(regular_search2.ok(), "{}", regular_search2.error());
    let mut regular_results2 = regular_search2.get();
    assert_eq!(1 as usize, regular_results2["hits"].size());
    assert_eq!("C++", regular_results2["hits"][0]["document"]["name"]);

    env.drop_collection("test3");

    // symbols_to_index defined at field level but not at collection level
    let mut schema = parse(
        r#"{
        "name": "test2",
        "fields": [
            {
                "name": "name",
                "type": "string",
                "facet": true,
                "optional": false,
                "index": true,
                "sort": true,
                "infix": false,
                "locale": "",
                "stem": false,
                "stem_dictionary": "",
                "store": true,
                "symbols_to_index": ["+"]
            }
        ],
        "default_sorting_field": "",
        "enable_nested_fields": false,
        "symbols_to_index": []
    }"#,
    );

    let mut collection_create_op = env.create_collection_json(schema.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let mut coll = collection_create_op.get();

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut search_op = search!(
        coll,
        "*",
        EMPTY,
        "",
        ["name"],
        EMPTY,
        [0],
        10,
        1,
        token_ordering::FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "name:C++"
    );

    assert!(search_op.ok(), "{}", search_op.error());
    let mut results = search_op.get();

    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("name", results["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("C++", results["facet_counts"][0]["counts"][0]["value"]);
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);
    assert_eq!("<mark>C++</mark>", results["facet_counts"][0]["counts"][0]["highlighted"]);

    let mut regular_search =
        search!(coll, "C++", ["name"], "", EMPTY, EMPTY, [0], 10, 1, token_ordering::FREQUENCY, [true]);
    assert!(regular_search.ok(), "{}", regular_search.error());
    let mut regular_results = regular_search.get();
    assert_eq!(1 as usize, regular_results["hits"].size());
    assert_eq!("C++", regular_results["hits"][0]["document"]["name"]);

    env.drop_collection("test2");
}

#[test]
fn FacetByReferenceWithJoinFilter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut clients_schema = parse(
        r#"{
        "name": "clients",
        "fields": [
            {"name": "name", "type": "string", "facet": true}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(clients_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(
        create_op
            .get()
            .add(
                r#"{
        "id": "client_1",
        "name": "Acme Corp"
    }"#
            )
            .ok()
    );

    let mut reports_schema = parse(
        r#"{
        "name": "reports",
        "fields": [
            {"name": "organization_uid", "type": "string", "facet": true},
            {"name": "client_id", "type": "string", "reference": "clients.id"}
        ]
    }"#,
    );

    create_op = env.create_collection_json(reports_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(
        create_op
            .get()
            .add(
                r#"{
        "id": "report_1",
        "organization_uid": "org_1",
        "client_id": "client_1"
    }"#
            )
            .ok()
    );

    let mut versions_schema = parse(
        r#"{
        "name": "versions",
        "fields": [
            {"name": "report_id", "type": "string", "reference": "reports.id"},
            {"name": "is_latest", "type": "bool", "facet": true}
        ]
    }"#,
    );

    create_op = env.create_collection_json(versions_schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    assert!(
        create_op
            .get()
            .add(
                r#"{
        "id": "version_1",
        "report_id": "report_1",
        "is_latest": true
    }"#
            )
            .ok()
    );

    let mut req_params = params(&[
        (&*("collection"), &*("reports")),
        (&*("q"), &*("*")),
        (&*("filter_by"), &*("organization_uid:=org_1 && $versions(is_latest:=true)")),
        (&*("facet_by"), &*("$clients(name)")),
        (&*("max_facet_values"), &*("1000")),
        (&*("per_page"), &*("0")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut result = parse(&json_res);
    assert_eq!(1, result["found"]);
    assert_eq!(1 as usize, result["facet_counts"].size());
    assert_eq!("$clients(name)", result["facet_counts"][0]["field_name"].s());
    assert_eq!(1 as usize, result["facet_counts"][0]["counts"].size());
    assert_eq!("Acme Corp", result["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, result["facet_counts"][0]["counts"][0]["count"].i());

    env.drop_collection("versions");
    env.drop_collection("reports");
    env.drop_collection("clients");
}

#[test]
fn FacetMinOccurrenceRatioDynamicFacetBehavior() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "dynamic_facet_ratio_coll",
        "fields": [
            {"name": "name_facet", "type": "string", "facet": true},
            {"name": "optional_facet", "type": "string", "facet": true, "optional": true}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    assert!(coll.add(r#"{"id":"1","name_facet":"A","optional_facet":"rare"}"#).ok());
    assert!(coll.add(r#"{"id":"2","name_facet":"A"}"#).ok());
    assert!(coll.add(r#"{"id":"3","name_facet":"A"}"#).ok());
    assert!(coll.add(r#"{"id":"4","name_facet":"B"}"#).ok());
    assert!(coll.add(r#"{"id":"5","name_facet":"B"}"#).ok());

    let mut req_params = params(&[
        (&*("collection"), &*("dynamic_facet_ratio_coll")),
        (&*("q"), &*("*")),
        (&*("facet_by"), &*("*")),
        (&*("per_page"), &*("0")),
        (&*("max_facet_values"), &*("10")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    // Default ratio is 0.5. Only "name_facet:A" (3/5) should remain.
    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    let mut result = parse(&json_res);
    assert_eq!(5, result["found"].i());
    assert_eq!(1 as usize, result["facet_counts"].size());
    assert_eq!("name_facet", result["facet_counts"][0]["field_name"].s());
    assert_eq!(1 as usize, result["facet_counts"][0]["counts"].size());
    assert_eq!("A", result["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(3, result["facet_counts"][0]["counts"][0]["count"].i());

    // Ratio 0.0 should keep all dynamic facets and values.
    req_params.insert(("facet_min_occurrence_ratio").to_string(), ("0.0").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(2 as usize, result["facet_counts"].size());
    let mut facet_names = std::collections::BTreeSet::<String>::new();
    for facet_count in result["facet_counts"].iter() {
        facet_names.insert(facet_count["field_name"].s());
    }
    assert!(facet_names.count("name_facet") != 0);
    assert!(facet_names.count("optional_facet") != 0);

    // Ratio 0.9 should filter out all dynamic facets.
    req_params.insert(("facet_min_occurrence_ratio").to_string(), ("0.9").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(0 as usize, result["facet_counts"].size());

    // Prefix wildcard facets (e.g. optio*) are static and should not be filtered.
    req_params.insert(("facet_by").to_string(), ("optio*").into());
    req_params.insert(("facet_min_occurrence_ratio").to_string(), ("0.9").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(search_op.ok(), "{}", search_op.error());

    result = parse(&json_res);
    assert_eq!(1 as usize, result["facet_counts"].size());
    assert_eq!("optional_facet", result["facet_counts"][0]["field_name"].s());
    assert_eq!(1 as usize, result["facet_counts"][0]["counts"].size());
    assert_eq!("rare", result["facet_counts"][0]["counts"][0]["value"].s());

    env.drop_collection("dynamic_facet_ratio_coll");
}

#[test]
fn FacetMinOccurrenceRatioValidation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = Vec::new();
    let mut sort_fields: Vec<SortBy> = Vec::new();

    let mut schema = parse(
        r#"{
        "name": "dynamic_facet_ratio_validation_coll",
        "fields": [
            {"name": "name_facet", "type": "string", "facet": true}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();
    assert!(coll.add(r#"{"id":"1","name_facet":"A"}"#).ok());

    let mut req_params = params(&[
        (&*("collection"), &*("dynamic_facet_ratio_validation_coll")),
        (&*("q"), &*("*")),
        (&*("facet_by"), &*("*")),
        (&*("per_page"), &*("0")),
        (&*("max_facet_values"), &*("10")),
        (&*("facet_min_occurrence_ratio"), &*("1.1")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Parameter `facet_min_occurrence_ratio` must be between 0.0 and 1.0.", search_op.error());

    req_params.insert(("facet_min_occurrence_ratio").to_string(), ("-0.1").into());
    search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    assert!(!search_op.ok());
    assert_eq!("Parameter `facet_min_occurrence_ratio` must be between 0.0 and 1.0.", search_op.error());

    env.drop_collection("dynamic_facet_ratio_validation_coll");
}
