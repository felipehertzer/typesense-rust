//! v31 `test/collection_infix_search_test.cpp`, ported (see `src/lib.rs`).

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
fn InfixBasics() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
        field!("non_infix", field_types::STRING, true),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("GH100037IN8900X");
    doc["points"] = json!(100);
    doc["non_infix"] = json!("foobar");
    assert!(coll1.add(doc.dump()).ok());

    let mut response = search!(
        coll1,
        "bar",
        ["non_infix"],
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
        [always]
    );
    assert!(!response.ok());
    assert_eq!(
        "Could not find `non_infix` in the infix index. Make sure to enable infix search by specifying `infix: true` in the schema.",
        response.error()
    );

    let mut results = search!(
        coll1,
        "100037",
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
        [always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("title", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("<mark>GH100037IN8900X</mark>", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("<mark>GH100037IN8900X</mark>", results["hits"][0]["highlights"][0]["value"].s());

    // verify off behavior

    results = search!(
        coll1,
        "100037",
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
        [off]
    )
    .get();

    assert_eq!(0, results["found"].i());
    assert_eq!(0 as usize, results["hits"].size());

    // when fallback is used, only the prefix result is returned

    doc["id"] = json!("1");
    doc["title"] = json!("100037SG7120X");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    results = search!(
        coll1,
        "100037",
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
        [fallback]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // always behavior: both prefix and infix matches are returned but ranked below prefix match

    results = search!(
        coll1,
        "100037",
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
        [always]
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    assert!(results["hits"][0]["text_match"].i() > results["hits"][1]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn InfixOnArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("model_numbers", field_types::STRING_ARRAY, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["model_numbers"] = json!(json!(["GH100037IN8900X", "GH100047IN8900X", "GH100057IN8900X"]));
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "47in",
        ["model_numbers"],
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
        "model_numbers",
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
        [always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("model_numbers", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("<mark>GH100047IN8900X</mark>", results["hits"][0]["highlights"][0]["snippets"][0].s());
    assert_eq!("<mark>GH100047IN8900X</mark>", results["hits"][0]["highlights"][0]["values"][0].s());

    env.drop_collection("coll1");
}

#[test]
fn InfixNoMatchButRegularHighlight() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("White Bread");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "brown bread",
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
        "model_numbers",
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
        [always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("White <mark>Bread</mark>", results["hits"][0]["highlight"]["title"]["snippet"].s());
    env.drop_collection("coll1");
}

#[test]
fn InfixWithFiltering() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("GH100037IN8900X");
    doc1["points"] = json!(100);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["title"] = json!("XH100037IN8900X");
    doc2["points"] = json!(200);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut results = search!(
        coll1,
        "37in8",
        ["title"],
        "points: 200",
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
        "title",
        20,
        "",
        "",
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
        [always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // filtering + exclusion via curation
    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["title"] = json!("RH100037IN8900X");
    doc3["points"] = json!(300);
    assert!(coll1.add(doc3.dump()).ok());

    results = search!(
        coll1,
        "37IN8",
        ["title"],
        "points:>= 200",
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
        "title",
        20,
        "",
        "2",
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
        [always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    let mut schema_json = parse(
        r#"{
                "name": "Foods",
                "fields": [
                    {"name": "title", "type": "string", "infix": true},
                    {"name": "summary", "type": "string", "infix": true},
                    {"name": "rating", "type": "int32"}
                ]
            }"#,
    );
    let mut documents: Vec<Value> = vec![
        parse(
            r#"{
                "title": "Spicy Chicken Tacos",
                "summary": "These are tacos made with spicy chicken fillings.",
                "rating": 2
            }"#,
        ),
        parse(
            r#"{
                "title": "Salad With Taco Toppings",
                "summary": "Healthy salad with taco seasoning topping.",
                "rating": 3
            }"#,
        ),
        parse(
            r#"{
                "title": "Beef Street Tacos",
                "summary": "Just like eating in Mexico!",
                "rating": 1
            }"#,
        ),
        parse(
            r#"{
                "title": "Bean Burritos",
                "summary": "Home made beans wrapped in a tortilla.",
                "rating": 3
            }"#,
        ),
        parse(
            r#"{
                "title": "Cheese Enchiladas",
                "summary": "Fresh cheese tortilla wrapped and baked.",
                "rating": 2
            }"#,
        ),
        parse(
            r#"{
                "title": "Green Sauce Tacoquitos",
                "summary": "Deep fried tacos covered in green sauce.",
                "rating": 5
            }"#,
        ),
        parse(
            r#"{
                "title": "Susan's SuperTacosSupereme",
                "summary": "The famous chef Susan Pancakey's taco supreme.",
                "rating": 1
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
        (&*("collection"), &*("Foods")),
        (&*("q"), &*("taco")),
        (&*("query_by"), &*("title,summary")),
        (&*("infix"), &*("always,always")),
        (&*("filter_by"), &*("rating:>=2 && rating:<=4")),
    ]);
    let mut embedded_params = json!({});
    let mut json_res = String::new();

    let mut search_op = env.do_search_into(&mut req_params, &embedded_params, &mut json_res);
    let mut result = parse(&json_res);

    assert_eq!(2, result["found"].i());
    assert_eq!(2 as usize, result["hits"].size());
    assert_eq!("1", result["hits"][0]["document"]["id"].s());
    assert_eq!(3, result["hits"][0]["document"]["rating"].i());
    assert_eq!("Salad With Taco Toppings", result["hits"][0]["document"]["title"].s());
    assert_eq!("0", result["hits"][1]["document"]["id"].s());
    assert_eq!(2, result["hits"][1]["document"]["rating"].i());
    assert_eq!("Spicy Chicken Tacos", result["hits"][1]["document"]["title"].s());

    env.drop_collection("coll1");
}

#[test]
fn RespectPrefixAndSuffixLimits() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("GH100037IN8900X");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("X100037SG89007120X");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    // check extra prefixes

    let mut results = search!(
        coll1,
        "100037",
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
        [always],
        1
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "100037",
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
        [always],
        2
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    // check extra suffixes
    results = search!(
        coll1,
        "8900",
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
        [always],
        INT16_MAX,
        2
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "8900",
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
        [always],
        INT16_MAX,
        5
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn InfixSpecificField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("description", field_types::STRING, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("GH100037IN8900X");
    doc["description"] = json!("foobar");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("foobar");
    doc["description"] = json!("GH100037IN8900X");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "100037",
        ["title", "description"],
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
        [always, off]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "100037",
        ["title", "description"],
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
        [off, always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // highlight infix match only on infix-searched field
    doc["id"] = json!("2");
    doc["title"] = json!("fuzzbuzz HYU16736GY6372");
    doc["description"] = json!("HYU16736GY6372");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    results = search!(
        coll1,
        "16736",
        ["title", "description"],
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
        [off, always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("description", results["hits"][0]["highlights"][0]["field"].s());
    assert_eq!("<mark>HYU16736GY6372</mark>", results["hits"][0]["highlights"][0]["snippet"].s());
    assert!(!results["hits"][0]["highlights"][0].contains("value"));

    env.drop_collection("coll1");
}

#[test]
fn InfixOneOfManyFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "content", "type": "object"},
            {"name": "data.title", "type": "string"},
            {"name": "data.idClient", "type": "string"},
            {"name": "data.jobNumber", "type": "string", "infix": true}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = parse(
        r#"
        {
            "data": {
                "idFS": "xx",
                "jobNumber": "XX_XX-EG00907",
                "idClient": "862323",
                "title": "my title"
            },
            "content": {
                "task": "my task",
                "description": "my description",
                "status": "my status"
            }
    }"#,
    );
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "EG00907",
        ["data.title", "content", "data.idClient", "data.jobNumber"],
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
        [off, off, off, always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
}

#[test]
fn InfixDeleteAndUpdate() {
    let env = Env::new();
    let fields = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
    ];
    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    let mut doc = json!({"id": "0", "title": "GH100037IN8900X", "points": 100});
    assert!(coll1.add(doc.dump()).ok());

    let search = |q: &str| {
        search!(
            coll1,
            q,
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
            [always]
        )
        .get()
    };
    let mut results = search("100037");
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    coll1.remove("0");
    // (v31: every infix set of `title` is empty)
    assert_eq!(0, coll1._get_index().num_terms("title"));

    results = search("100037");
    assert_eq!(0, results["found"].i());
    assert_eq!(0 as usize, results["hits"].size());

    // add the document again and then update it
    assert!(coll1.add(doc.dump()).ok());
    results = search("100037");
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    doc["title"] = json!("YHD3342D78912");
    assert!(coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    results = search("342D78");
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search("100037");
    assert_eq!(0, results["found"].i());
    assert_eq!(0 as usize, results["hits"].size());

    // (v31: one set holds `yhd3342d78912`, the others are empty)
    assert_eq!(1, coll1._get_index().num_terms("title"));
    assert_eq!(1, coll1.get_token_leaf("title", "yhd3342d78912").unwrap().num_ids());

    env.drop_collection("coll1");
}

#[test]
fn MultiFieldInfixSearch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("mpn", field_types::STRING, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("100037 Shoe");
    doc["mpn"] = json!("HYDGHSGAH");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("Running Shoe");
    doc["mpn"] = json!("GHX100037IN");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "100037",
        ["title", "mpn"],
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
        [always]
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn DeleteDocWithInfixIndex() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", -1, 1),
        field!("mpn", field_types::STRING, false, false, true, "", -1, 1),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Running Shoe");
    doc["mpn"] = json!("HYDGHSGAH");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("Running Band");
    doc["mpn"] = json!("GHX100037IN");
    doc["points"] = json!(100);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "nni",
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
        [always]
    )
    .get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    // drop one document

    coll1.remove("0");

    // search again

    results = search!(
        coll1,
        "nni",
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
        [always]
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}
