//! v31 `test/collection_all_fields_test.cpp`, ported (see `src/lib.rs`).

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
fn IndexDocsWithoutSchema() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/multi_field_documents.jsonl");
    let mut fields: Vec<F> = vec![];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("points", "DESC")];

    // try to create collection with random fallback field type
    let mut bad_coll_op = env.create_collection_with(
        "coll_bad",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from(("blah").clone())],
    );
    assert!(!bad_coll_op.ok());
    assert_eq!("Field `.*` has an invalid type.", bad_coll_op.error());

    let mut coll_op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    let coll1 = coll_op.get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut document = parse(&json_line);
        let mut add_op = coll1.add(document.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    query_fields = strs(&["starring"]);
    let mut facets: Vec<String> = vec![];

    // check default no specific dirty values option is sent for a collection that has schema detection enabled
    let mut dirty_values = String::new();
    assert_eq!(DIRTY_VALUES::COERCE_OR_REJECT, coll1.parse_dirty_values_option(dirty_values));

    dirty_values = "coerce_or_reject".to_string();
    assert_eq!(DIRTY_VALUES::COERCE_OR_REJECT, coll1.parse_dirty_values_option(dirty_values));

    dirty_values = "COERCE_OR_DROP".to_string();
    assert_eq!(DIRTY_VALUES::COERCE_OR_DROP, coll1.parse_dirty_values_option(dirty_values));

    dirty_values = "reject".to_string();
    assert_eq!(DIRTY_VALUES::REJECT, coll1.parse_dirty_values_option(dirty_values));

    dirty_values = "DROP".to_string();
    assert_eq!(DIRTY_VALUES::DROP, coll1.parse_dirty_values_option(dirty_values));

    // same should succeed when verbatim filter is made
    let mut results =
        search!(coll1, "will", query_fields, "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!(2, results["found"].i());

    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    results = search!(coll1, "chris", ["cast"], "", facets, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(4 as usize, results["hits"].size());
    assert_eq!(4, results["found"].i());

    assert_eq!("6", results["hits"][0]["document"]["id"].s());
    assert_eq!("8", results["hits"][1]["document"]["id"].s());
    assert_eq!("1", results["hits"][2]["document"]["id"].s());
    assert_eq!("7", results["hits"][3]["document"]["id"].s());

    // reject field with a different type than already inferred type
    // default for `index_all_fields` is `DIRTY_FIELD_COERCE_IGNORE`

    // unable to coerce
    let mut doc_json = r#"{"cast":"William Barnes","points":63,"starring":"Will Ferrell",
                        "starring_facet":"Will Ferrell","title":"Anchorman 2: The Legend Continues"}"#;

    let mut add_op = coll1.add(&doc_json);
    assert!(!add_op.ok());
    assert_eq!("Field `cast` must be an array.", add_op.error());

    // coerce integer to string
    doc_json = r#"{"cast": ["William Barnes"],"points": 63, "starring":"Will Ferrell",
                        "starring_facet":"Will Ferrell","title": 300}"#;

    add_op = coll1.add(&doc_json);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "300", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("300", results["hits"][0]["document"]["title"].s());

    // with dirty values set to `COERCE_OR_DROP`
    // `cast` field should not be indexed into store
    doc_json = r#"{"cast":"William Barnes","points":63,"starring":"Will Ferrell",
                    "starring_facet":"Will Ferrell","title":"With bad cast field."}"#;

    add_op = coll1.add_with(&doc_json, CREATE, "", DIRTY_VALUES::COERCE_OR_DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    results =
        search!(coll1, "With bad cast field", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("With bad cast field.", results["hits"][0]["document"]["title"].s());
    assert_eq!(0, results["hits"][0]["document"].count("cast"));

    // with dirty values set to `DROP`
    // no coercion should happen, `title` field will just be dropped, but record indexed
    doc_json = r#"{"cast": ["Jeremy Livingston"],"points":63,"starring":"Will Ferrell",
                    "starring_facet":"Will Ferrell","title": 1200 }"#;

    add_op = coll1.add_with(&doc_json, CREATE, "", DIRTY_VALUES::DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "1200", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(0 as usize, results["hits"].size());

    results =
        search!(coll1, "Jeremy Livingston", ["cast"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(0, results["hits"][0]["document"].count("title"));

    // with dirty values set to `REJECT`
    doc_json = r#"{"cast": ["Jeremy Livingston"],"points":63,"starring":"Will Ferrell",
                    "starring_facet":"Will Ferrell","title": 1200 }"#;

    add_op = coll1.add_with(&doc_json, CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `title` must be a string.", add_op.error());

    // try querying using an non-existing sort field
    sort_fields = vec![sort_by("not-found", "DESC")];
    let mut res_op = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `not-found` in the schema for sorting.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn CoerceDynamicStringField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true), field!(".*_name", "string", true, true)];

    let coll1 = env
        .create_collection_with("coll1", 1, &fields, "", vec![Arg::from((0).clone()), Arg::from(("").clone())])
        .get();

    let mut dirty_values = String::new();
    assert_eq!(DIRTY_VALUES::COERCE_OR_REJECT, coll1.parse_dirty_values_option(dirty_values));

    env.drop_collection("coll1");
}

#[test]
fn HandleArrayTypes() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &EMPTY,
            "",
            vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
        )
        .get();

    let mut doc = json!({});
    doc["title"] = json!("FIRST");
    doc["int_values"] = json!(json!([1, 2]));

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // coercion of string . int

    doc["int_values"] = json!(json!(["3"]));

    add_op = coll1.add_with(doc.dump(), UPDATE, "0", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // bad array type value should be dropped when stored

    doc["title"] = json!("SECOND");
    doc["int_values"] = json!(json!([[3]]));
    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "second", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    // check that the "bad" value does not exists in the stored document
    assert_eq!(1, results["hits"][0]["document"].count("int_values"));
    assert_eq!(0 as usize, results["hits"][0]["document"]["int_values"].size());

    // bad array type should follow coercion rules
    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `int_values` must be an array of int64.", add_op.error());

    // non array field should be handled as per coercion rule
    doc["title"] = json!("THIRD");
    doc["int_values"] = json!(3);
    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `int_values` must be an array.", add_op.error());

    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_DROP);
    assert!(add_op.ok(), "{}", add_op.error());
    results = search!(coll1, "third", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(0, results["hits"][0]["document"].count("int_values"));

    env.drop_collection("coll1");
}

#[test]
fn NonOptionalFieldShouldNotBeDropped() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("points", field_types::INT32, false, false)];

    let coll1 = env.create_collection_with("coll1", 1, &fields, "", vec![Arg::from((0).clone())]).get();

    let mut doc = json!({});
    doc["title"] = json!("FIRST");
    doc["points"] = json!(json!([100]));

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", DIRTY_VALUES::DROP);
    assert!(!add_op.ok());
    assert_eq!("Field `points` must be an int32.", add_op.error());

    add_op = coll1.add_with(doc.dump(), CREATE, "0", DIRTY_VALUES::COERCE_OR_DROP);
    assert!(!add_op.ok());
    assert_eq!("Field `points` must be an int32.", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn ShouldBeAbleToUpdateSchemaDetectedDocs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![];

    let coll1 = env
        .create_collection_with(
            "coll1",
            4,
            &fields,
            "",
            vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
        )
        .get();

    let mut doc = json!({});
    doc["title"] = json!("FIRST");
    doc["scores"] = json!(json!([100, 200, 300]));

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", DIRTY_VALUES::REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // now update both values and reinsert
    doc["title"] = json!("SECOND");
    doc["scores"] = json!(json!([100, 250, "300", 400]));

    add_op = coll1.add_with(doc.dump(), UPDATE, "0", DIRTY_VALUES::COERCE_OR_DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results = search!(coll1, "second", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("SECOND", results["hits"][0]["document"]["title"].s());
    assert_eq!(4 as usize, results["hits"][0]["document"]["scores"].size());

    assert_eq!(100, results["hits"][0]["document"]["scores"][0].i());
    assert_eq!(250, results["hits"][0]["document"]["scores"][1].i());
    assert_eq!(300, results["hits"][0]["document"]["scores"][2].i());
    assert_eq!(400, results["hits"][0]["document"]["scores"][3].i());

    // insert multiple docs at the same time
    let mut NUM_DOCS = 20;
    let mut json_lines: Vec<String> = vec![];

    for i in 0..NUM_DOCS {
        let mut i_str = ((i).to_string()).to_string();
        doc["title"] = json!(format!("upserted {}", hash_wy(&i_str)));
        doc["scores"] = json!(json!([i]));
        doc["max"] = json!(i);
        doc["id"] = json!((i + 10).to_string());

        json_lines.push_back(doc.dump());
    }

    let mut insert_doc = json!({});
    let mut res = coll1.add_many(&mut json_lines, &mut insert_doc, vec![Arg::from((UPSERT).clone())]);
    assert!(res["success"].b());

    // now we will replace all `max` values with the same value and assert that
    json_lines.clear();
    insert_doc.clear();

    for i in 0..NUM_DOCS {
        let mut i_str = ((i).to_string()).to_string();
        doc.clear();
        doc["title"] = json!(format!("updated {}", hash_wy(&i_str)));
        doc["scores"] = json!(json!([1000, 2000]));
        doc["max"] = json!(2000);
        doc["id"] = json!((i + 10).to_string());

        json_lines.push_back(doc.dump());
    }

    res = coll1.add_many(&mut json_lines, &mut insert_doc, vec![Arg::from((UPDATE).clone())]);
    assert!(res["success"].b());

    results = search!(coll1, "updated", ["title"], "", EMPTY, EMPTY, [0], 50, 1, FREQUENCY, [false]).get();
    assert_eq!(20 as usize, results["hits"].size());

    for hit in results["hits"].iter() {
        assert_eq!(2000, hit["document"]["max"].i());
        assert_eq!(2 as usize, hit["document"]["scores"].size());
        assert_eq!(1000, hit["document"]["scores"][0].i());
        assert_eq!(2000, hit["document"]["scores"][1].i());
    }

    env.drop_collection("coll1");
}

#[test]
fn StringifyAllValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let coll1 = env
        .create_collection_with("coll1", 1, &EMPTY, "", vec![Arg::from((0).clone()), Arg::from(("string*").clone())])
        .get();

    let mut doc = json!({});
    doc["title"] = json!("FIRST");
    doc["int_values"] = json!(json!([1, 2]));

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut added_doc = add_op.get();

    let mut schema = coll1.get_fields();

    assert_eq!("int_values", schema[0].name);
    assert_eq!(field_types::STRING_ARRAY, schema[0].type_);

    assert_eq!("title", schema[1].name);
    assert_eq!(field_types::STRING, schema[1].type_);

    assert_eq!("1", added_doc["int_values"][0].s());
    assert_eq!("2", added_doc["int_values"][1].s());

    let mut results = search!(coll1, "first", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("FIRST", results["hits"][0]["document"]["title"].s());

    assert_eq!(1, results["hits"][0]["document"].count("int_values"));
    assert_eq!(2 as usize, results["hits"][0]["document"]["int_values"].size());
    assert_eq!("1", results["hits"][0]["document"]["int_values"][0].s());
    assert_eq!("2", results["hits"][0]["document"]["int_values"][1].s());

    // try with DROP
    doc["title"] = json!("SECOND");
    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "second", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("SECOND", results["hits"][0]["document"]["title"].s());
    assert_eq!(1, results["hits"][0]["document"].count("int_values"));
    assert_eq!(0 as usize, results["hits"][0]["document"]["int_values"].size()); // since both array values are dropped

    // try with REJECT
    doc["title"] = json!("THIRD");
    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `int_values` must be an array of string.", add_op.error());

    // singular field coercion
    doc["int_values"] = json!(json!(["100"]));
    doc["single_int"] = json!(100);
    doc["title"] = json!("FOURTH");

    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `single_int` must be a string.", add_op.error());

    // try with empty array
    doc["title"] = json!("FIFTH");
    doc["int_values"] = json!(json!(["100"]));
    doc["int_values_2"] = json!(json!([]));
    doc["single_int"] = json!("200");

    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn IntegerAllValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let coll1 = env
        .create_collection_with("coll1", 1, &EMPTY, "", vec![Arg::from((0).clone()), Arg::from(("int32").clone())])
        .get();

    let mut doc = json!({});
    doc["age"] = json!(100);
    doc["year"] = json!(2000);

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());
    let mut added_doc = add_op.get();

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    // try with DROP
    doc["age"] = json!("SECOND");
    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    results = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(2 as usize, results["hits"].size());

    // try with REJECT
    doc["age"] = json!("THIRD");
    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `age` must be an int32.", add_op.error());

    // try with coerce_or_reject
    add_op = coll1.add_with(doc.dump(), CREATE, "", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `age` must be an int32.", add_op.error());

    // try with coerce_or_drop
    doc["age"] = json!("FOURTH");
    add_op = coll1.add_with(doc.dump(), CREATE, "66", DIRTY_VALUES::COERCE_OR_DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn SearchStringifiedField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, true),
        field!("department", "string*", true, true),
        field!(".*_name", "string*", true, true),
    ];

    let coll_op =
        env.create_collection_with("coll1", 1, &fields, "", vec![Arg::from((0).clone()), Arg::from(("").clone())]);
    assert!(coll_op.ok(), "{}", coll_op.error());
    let coll1 = coll_op.get();

    let mut doc = json!({});
    doc["title"] = json!("FIRST");
    doc["department"] = json!("ENGINEERING");
    doc["company_name"] = json!("Stark Inc.");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // department field's type must be "solidified" to an actual type

    let mut schema = coll1.get_fields();
    // DEV typesense#2653: the declared `auto`/`string*` field is replaced by its resolved one (v31 lists both).
    assert_eq!(4 as usize, schema.size());
    assert_eq!("department", schema[3].name);
    assert_eq!(field_types::STRING, schema[3].type_);

    let mut results_op =
        search!(coll1, "stark", ["company_name"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(results_op.ok(), "{}", results_op.error());
    assert_eq!(1 as usize, results_op.get()["hits"].size());

    results_op = search!(coll1, "engineering", ["department"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(results_op.ok(), "{}", results_op.error());
    assert_eq!(1 as usize, results_op.get()["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn StringSingularAllValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let coll1 = env
        .create_collection_with("coll1", 1, &EMPTY, "", vec![Arg::from((0).clone()), Arg::from(("string").clone())])
        .get();

    let mut doc = json!({});
    doc["title"] = json!("FIRST");
    doc["int_values"] = json!(json!([1, 2]));

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `int_values` must be a string.", add_op.error());

    doc["int_values"] = json!(123);

    add_op = coll1.add_with(doc.dump(), CREATE, "0", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut added_doc = add_op.get();

    assert_eq!("FIRST", added_doc["title"].s());
    assert_eq!("123", added_doc["int_values"].s());

    let mut results = search!(coll1, "first", ["title"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("FIRST", results["hits"][0]["document"]["title"].s());
    assert_eq!("123", results["hits"][0]["document"]["int_values"].s());

    env.drop_collection("coll1");
}

#[test]
fn UpdateOfDocumentsInAutoMode() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &EMPTY,
            "",
            vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
        )
        .get();

    let mut doc = json!({});
    doc["title"] = json!("FIRST");
    doc["single_float"] = json!(50.50);

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // try updating a value
    let mut update_doc = json!({});
    update_doc["single_float"] = json!("123");

    add_op = coll1.add_with(update_doc.dump(), UPDATE, "0", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn NormalFieldWithAutoType() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("city", field_types::AUTO, true, true), field!("publication_year", field_types::AUTO, true, true)];

    let mut coll_op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(coll_op.ok(), "{}", coll_op.error());
    let coll1 = coll_op.get();

    let mut doc = json!({});
    doc["title"] = json!("FIRST");
    doc["city"] = json!("Austin");
    doc["publication_year"] = json!(2010);

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut res_op = search!(
        coll1,
        "austin",
        ["city"],
        "publication_year: 2010",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(res_op.ok(), "{}", res_op.error());
    let mut results = res_op.get();
    assert_eq!(1 as usize, results["hits"].size());

    let mut schema = coll1.get_fields();
    // DEV typesense#2653: the declared `auto`/`string*` field is replaced by its resolved one (v31 lists both).
    assert_eq!(3 as usize, schema.size());
    assert_eq!("city", schema[0].name);
    assert_eq!(field_types::STRING, schema[0].type_);

    assert_eq!("publication_year", schema[1].name);
    assert_eq!(field_types::INT64, schema[1].type_);
    assert_eq!("title", schema[2].name);
    assert_eq!(field_types::STRING, schema[2].type_);

    env.drop_collection("coll1");
}

#[test]
fn JsonFieldsToFieldsConversion() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields_json = json!([]);
    let mut all_field = json!({});
    all_field[fields::name] = json!(".*");
    all_field[fields::r#type] = json!("string*");
    fields_json.emplace_back(all_field.clone());

    let mut fallback_field_type = String::new();
    let mut fields: Vec<ts_schema::Field> = vec![];

    let mut parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);

    assert!(parse_op.ok(), "{}", parse_op.error());
    assert_eq!(1 as usize, fields.size());
    assert_eq!("string*", fallback_field_type);
    assert_eq!(true, fields[0].optional);
    assert_eq!(false, fields[0].facet);
    assert_eq!(".*", fields[0].name);
    assert_eq!("string*", fields[0].type_);
    assert!(!fields[0].track_missing_values);

    cxx_at(&mut fields_json, 0)[fields::track_missing_values] = json!(true);
    fields.clear();
    parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);

    assert!(parse_op.ok(), "{}", parse_op.error());
    assert!(fields[0].track_missing_values);

    // non-wildcard string* field should be treated as optional by default
    fields_json = json!([]);
    let mut string_star_field = json!({});
    string_star_field[fields::name] = json!("title");
    string_star_field[fields::r#type] = json!("string*");
    fields_json.emplace_back(string_star_field);
    fields.clear();

    parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);
    assert!(parse_op.ok(), "{}", parse_op.error());
    assert_eq!(true, fields[0].optional);

    fields_json = json!([]);
    fields_json.emplace_back(all_field.clone());

    // reject when you try to set optional to false or facet to true
    cxx_at(&mut fields_json, 0)[fields::optional] = json!(false);
    parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);

    assert!(!parse_op.ok());
    assert_eq!("Field `.*` must be an optional field.", parse_op.error());

    cxx_at(&mut fields_json, 0)[fields::optional] = json!(true);
    cxx_at(&mut fields_json, 0)[fields::facet] = json!(true);
    parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);

    assert!(!parse_op.ok());
    assert_eq!("Field `.*` cannot be a facet field.", parse_op.error());

    cxx_at(&mut fields_json, 0)[fields::facet] = json!(false);

    // can have only one ".*" field
    fields_json.emplace_back(all_field.clone());

    parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);

    assert!(!parse_op.ok());
    assert_eq!("There can be only one field named `.*`.", parse_op.error());

    // try with the `auto` type
    fields_json.clear();
    fields.clear();
    all_field[fields::r#type] = json!("auto");
    fields_json.emplace_back(all_field.clone());

    parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);
    assert!(parse_op.ok(), "{}", parse_op.error());
    assert_eq!("auto", fields[0].type_);

    // try with locale on a regular field
    fields_json.clear();
    fields.clear();
    all_field[fields::r#type] = json!("string");
    all_field[fields::name] = json!("title");
    all_field[fields::locale] = json!("ja");
    fields_json.emplace_back(all_field.clone());

    parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);
    assert!(parse_op.ok(), "{}", parse_op.error());
    assert_eq!("ja", fields[0].locale);

    // try with locale on fallback field
    fields_json.clear();
    fields.clear();
    all_field[fields::r#type] = json!("string");
    all_field[fields::name] = json!(".*");
    all_field[fields::locale] = json!("ko");
    fields_json.emplace_back(all_field.clone());

    parse_op = env.json_fields_to_fields(false, &mut fields_json, &mut fallback_field_type, &mut fields);
    assert!(parse_op.ok(), "{}", parse_op.error());
    assert_eq!("ko", fields[0].locale);
}

#[test]
fn WildcardFacetFieldsOnAutoSchema() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!(".*_name", field_types::STRING, true, true)];

    let coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
        )
        .get();

    let mut doc = json!({});
    doc["title"] = json!("Org");
    doc["org_name"] = json!("Amazon");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["title"] = json!("Org");
    doc["org_name"] = json!("Walmart");

    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "org", ["title"], "", ["org_name"], sort_fields, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("Walmart", results["hits"][0]["document"]["org_name"].s());
    assert_eq!("Amazon", results["hits"][1]["document"]["org_name"].s());

    assert_eq!("Amazon", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("Walmart", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);

    // add another type of .*_name field

    doc.clear();
    doc["title"] = json!("Company");
    doc["company_name"] = json!("Stark");

    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results =
        search!(coll1, "*", ["title"], "", ["company_name", "org_name"], sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("company_name", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Stark", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("org_name", results["facet_counts"][1]["field_name"].s());
    assert_eq!(2 as usize, results["facet_counts"][1]["counts"].size());
    assert_eq!("Amazon", results["facet_counts"][1]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][1]["counts"][0]["count"]);

    assert_eq!("Walmart", results["facet_counts"][1]["counts"][1]["value"].s());
    assert_eq!(1, results["facet_counts"][1]["counts"][1]["count"]);

    env.drop_collection("coll1");
}

#[test]
fn WildcardFacetFieldsWithAuoFacetFieldType() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!(".*_name", field_types::AUTO, true, true)];

    let coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
        )
        .get();

    let mut doc = json!({});
    doc["title"] = json!("Org");
    doc["org_name"] = json!("Amazon");
    doc["year_name"] = json!(1990);

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["title"] = json!("Org");
    doc["org_name"] = json!("Walmart");

    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "org", ["title"], "", ["org_name"], sort_fields, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("Walmart", results["hits"][0]["document"]["org_name"].s());
    assert_eq!("Amazon", results["hits"][1]["document"]["org_name"].s());

    assert_eq!("Amazon", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("Walmart", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);

    env.drop_collection("coll1");
}

#[test]
fn WildcardFacetFieldsWithoutAutoSchema() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!(".*_name", field_types::STRING, true, true)];

    let coll1 = env.create_collection_with("coll1", 1, &fields, "", vec![Arg::from((0).clone())]).get();

    let mut doc = json!({});
    doc["title"] = json!("Org");
    doc["org_name"] = json!("Amazon");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["title"] = json!("Org");
    doc["org_name"] = json!("Walmart");

    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "org", ["title"], "", ["org_name"], sort_fields, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("Walmart", results["hits"][0]["document"]["org_name"].s());
    assert_eq!("Amazon", results["hits"][1]["document"]["org_name"].s());

    assert_eq!("Amazon", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("Walmart", results["facet_counts"][0]["counts"][1]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][1]["count"]);

    // add another type of .*_name field

    doc.clear();
    doc["title"] = json!("Company");
    doc["company_name"] = json!("Stark");

    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    results =
        search!(coll1, "*", ["title"], "", ["company_name", "org_name"], sort_fields, [0], 10, 1, FREQUENCY, [false])
            .get();
    assert_eq!(3 as usize, results["hits"].size());

    assert_eq!("company_name", results["facet_counts"][0]["field_name"].s());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("Stark", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);

    assert_eq!("org_name", results["facet_counts"][1]["field_name"].s());
    assert_eq!(2 as usize, results["facet_counts"][1]["counts"].size());
    assert_eq!("Amazon", results["facet_counts"][1]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][1]["counts"][0]["count"]);

    assert_eq!("Walmart", results["facet_counts"][1]["counts"][1]["value"].s());
    assert_eq!(1, results["facet_counts"][1]["counts"][1]["count"]);

    // Don't allow auto detection of schema when AUTO mode is not chosen
    doc["description"] = json!("Stark company.");
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut res_op = search!(coll1, "*", ["description"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `description` in the schema.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn RegexpExplicitFieldTypeCoercion() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, true),
        field!("i.*", field_types::INT32, false, true),
        field!("s.*", field_types::STRING, false, true),
        field!("a.*", field_types::STRING_ARRAY, false, true),
        field!("nullsa.*", field_types::STRING_ARRAY, false, true),
        field!("num.*", "string*", false, true),
    ];

    let coll1 = env.create_collection_with("coll1", 1, &fields, "", vec![Arg::from((0).clone())]).get();

    let mut doc = json!({});
    doc["title"] = json!("Rand Building");
    doc["i_age"] = json!("28");
    doc["s_name"] = json!(Value::Null);
    doc["a_name"] = json!(Value::Null);
    doc["nullsa"] = json!(Value::Null);
    doc["num_employees"] = json!(28);

    // should coerce while retaining expected type

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut schema = coll1.get_fields();

    assert_eq!("a_name", schema[6].name);
    assert_eq!(field_types::STRING_ARRAY, schema[6].type_);

    assert_eq!("i_age", schema[7].name);
    assert_eq!(field_types::INT32, schema[7].type_);

    assert_eq!("nullsa", schema[8].name);
    assert_eq!(field_types::STRING_ARRAY, schema[8].type_);

    // num_employees field's type must be "solidified" to an actual type
    assert_eq!("num_employees", schema[9].name);
    assert_eq!(field_types::STRING, schema[9].type_);

    assert_eq!("s_name", schema[10].name);
    assert_eq!(field_types::STRING, schema[10].type_);

    let mut results =
        search!(coll1, "rand", ["title"], "i_age: 28", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFieldsMustOnlyBeOptional() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut bad_fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!(".*_name", field_types::STRING, true, false)];

    let mut op = env.create_collection_with("coll1", 1, &bad_fields, "", vec![Arg::from((0).clone())]);
    assert!(!op.ok());
    assert_eq!("Field `.*_name` must be an optional field.", op.error());

    // string* fields should only be optional
    let mut bad_fields2: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!("name", "string*", true, false)];

    op = env.create_collection_with("coll1", 1, &bad_fields2, "", vec![Arg::from((0).clone())]);
    assert!(!op.ok());
    assert_eq!("Field `name` must be an optional field.", op.error());

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, true), field!(".*_name", field_types::STRING, true, true)];

    op = env.create_collection_with("coll1", 1, &fields, "", vec![Arg::from((0).clone())]);
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    assert!(coll1.get_dynamic_fields()[".*_name"].optional);

    env.drop_collection("coll1");
}

#[test]
fn AutoAndStringStarFieldsShouldAcceptNullValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("foo", "string*", true, true),
        field!("buzz", "auto", true, true),
        field!("bar.*", "string*", true, true),
        field!("baz.*", "auto", true, true),
    ];

    let mut coll_op = env.create_collection_with("coll1", 1, &fields, "", vec![Arg::from((0).clone())]);
    assert!(coll_op.ok(), "{}", coll_op.error());
    let coll1 = coll_op.get();

    let mut doc = json!({});
    doc["foo"] = json!(Value::Null);
    doc["buzz"] = json!(Value::Null);
    doc["bar_one"] = json!(Value::Null);
    doc["baz_one"] = json!(Value::Null);

    // should allow indexing of null values since all are optional
    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut res = search!(coll1, "*", EMPTY, "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!(1 as usize, res["hits"][0]["document"].size());

    let mut schema = coll1.get_fields();
    assert_eq!(4 as usize, schema.size());

    doc["foo"] = json!(json!(["hello", "world"]));
    doc["buzz"] = json!(123);
    doc["bar_one"] = json!("hello");
    doc["baz_one"] = json!(true);

    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    schema = coll1.get_fields();
    // DEV typesense#2653: the declared `auto`/`string*` field is replaced by its resolved one (v31 lists both).
    assert_eq!(6 as usize, schema.size());

    assert_eq!("bar_one", schema[2].name);
    assert_eq!(field_types::STRING, schema[2].type_);

    assert_eq!("baz_one", schema[3].name);
    assert_eq!(field_types::BOOL, schema[3].type_);

    assert_eq!("buzz", schema[4].name);
    assert_eq!(field_types::INT64, schema[4].type_);

    assert_eq!("foo", schema[5].name);
    assert_eq!(field_types::STRING_ARRAY, schema[5].type_);

    env.drop_collection("coll1");
}

#[test]
fn BothFallbackAndDynamicFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, true),
        field!(".*_name", field_types::STRING, false, true),
        field!(".*_year", field_types::INT32, true, true),
        field!(".*", field_types::AUTO, false, true),
    ];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    assert_eq!(4 as usize, coll1.get_fields().size());
    assert_eq!(2 as usize, coll1.get_dynamic_fields().size());

    assert!(coll1.get_dynamic_fields().count(".*_name") != 0);
    assert!(coll1.get_dynamic_fields()[".*_name"].optional);
    assert!(!coll1.get_dynamic_fields()[".*_name"].facet);

    assert!(coll1.get_dynamic_fields().count(".*_year") != 0);
    assert!(coll1.get_dynamic_fields()[".*_year"].optional);
    assert!(coll1.get_dynamic_fields()[".*_year"].facet);

    let mut doc = json!({});
    doc["title"] = json!("Amazon Inc.");
    doc["org_name"] = json!("Amazon");
    doc["org_year"] = json!(1994);
    doc["rand_int"] = json!(42);
    doc["rand_str"] = json!("fizzbuzz");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // org_year should be of type int32
    let mut schema = coll1.get_fields();
    assert_eq!("org_year", schema[5].name);
    assert_eq!(field_types::INT32, schema[5].type_);

    let mut res_op =
        search!(coll1, "Amazon", ["org_name"], "", ["org_name"], sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(!res_op.ok());
    assert_eq!("Could not find a facet field named `org_name` in the schema.", res_op.error());

    let mut results =
        search!(coll1, "Amazon", ["org_name"], "", ["org_year"], sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    res_op = search!(coll1, "fizzbuzz", ["rand_str"], "", ["rand_str"], sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert_eq!("Could not find a facet field named `rand_str` in the schema.", res_op.error());

    results =
        search!(coll1, "fizzbuzz", ["rand_str"], "", ["org_year"], sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn WildcardFieldAndDictionaryField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!(".*", field_types::AUTO, false, true)];

    let mut op = env.create_collection_with(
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
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["year"] = json!(2000);
    doc["kinds"] = json!(json!({}));
    doc["kinds"]["CGXX"] = json!(13);
    doc["kinds"]["ZBXX"] = json!(24);

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    let mut results =
        search!(coll1, "*", EMPTY, "year: 2000", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    let mut schema = coll1.get_fields();
    assert_eq!(5 as usize, schema.size());
    assert_eq!(".*", schema[0].name);
    assert_eq!("kinds", schema[1].name);
    assert_eq!("year", schema[2].name);
    assert_eq!("kinds.ZBXX", schema[3].name);
    assert_eq!("kinds.CGXX", schema[4].name);

    // filter on object key
    results = search!(coll1, "*", EMPTY, "kinds.CGXX: 13", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn DynamicFieldAndDictionaryField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("k.*", field_types::STRING, false, true), field!(".*", field_types::AUTO, false, true)];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["kinds"] = json!(json!({}));
    doc["kinds"]["CGXX"] = json!(13);
    doc["kinds"]["ZBXX"] = json!(24);

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `kinds` must be a string.", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn RegexpIntFieldWithFallbackStringType() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, true),
        field!("n.*", field_types::INT32, false, true),
        field!("s.*", "string*", false, true),
        field!(".*", field_types::STRING, false, true),
    ];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::STRING).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["title"] = json!("Amazon Inc.");
    doc["n_age"] = json!(32);
    doc["s_tags"] = json!(json!(["shopping"]));
    doc["rand_str"] = json!("fizzbuzz");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // n_age should be of type int32
    let mut schema = coll1.get_fields();

    assert_eq!("n_age", schema[4].name);
    assert_eq!(field_types::INT32, schema[4].type_);

    assert_eq!("rand_str", schema[5].name);
    assert_eq!(field_types::STRING, schema[5].type_);

    assert_eq!("s_tags", schema[6].name);
    assert_eq!(field_types::STRING_ARRAY, schema[6].type_);

    env.drop_collection("coll1");
}

#[test]
fn ContainingWildcardOnlyField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("company_name", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
        field!(".*", field_types::BOOL, true, true),
    ];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::BOOL).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["company_name"] = json!("Amazon Inc.");
    doc["num_employees"] = json!(2000);
    doc["country"] = json!("USA");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `country` must be a bool.", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn DoNotIndexFieldMarkedAsNonIndex() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("company_name", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
        field!("post", field_types::STRING, false, true, false),
        field!(".*_txt", field_types::STRING, false, true, false),
        field!(".*", field_types::AUTO, false, true),
    ];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["company_name"] = json!("Amazon Inc.");
    doc["num_employees"] = json!(2000);
    doc["post"] = json!("Some post.");
    doc["description_txt"] = json!("Rome was not built in a day.");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert_eq!(0, coll1._get_index()._get_search_index().count("post"));

    let mut res_op =
        search!(coll1, "Amazon", ["description_txt"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `description_txt` in the schema.", res_op.error());

    res_op = search!(coll1, "Amazon", ["post"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(!res_op.ok());
    assert_eq!("Field `post` is marked as a non-indexed field in the schema.", res_op.error());

    // wildcard pattern should exclude non-indexed field while searching,
    res_op = search!(coll1, "Amazon", ["*"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1 as usize, res_op.get()["hits"].size());

    // try updating a document with non-indexable field
    doc["post"] = json!("Some post updated.");
    let mut update_op = coll1.add_with(doc.dump(), UPDATE, "0", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert_eq!(0, coll1._get_index()._get_search_index().count("post"));

    let mut res =
        search!(coll1, "Amazon", ["company_name"], "", EMPTY, sort_fields, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!("Some post updated.", res["hits"][0]["document"]["post"].s());

    // try to delete doc with non-indexable field
    let mut del_op = coll1.remove("0");
    assert!(del_op.ok(), "{}", del_op.error());

    // facet search should also be disabled
    let mut fs_op = search!(
        coll1,
        "Amazon",
        ["company_name"],
        "",
        ["description_txt"],
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    );
    assert!(!fs_op.ok());
    assert_eq!("Could not find a facet field named `description_txt` in the schema.", fs_op.error());

    fields = vec![
        field!("company_name", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
        field!("post", field_types::STRING, false, false, false),
        field!(".*_txt", field_types::STRING, true, true, false),
        field!(".*", field_types::AUTO, false, true),
    ];

    let mut op = env.create_collection_with(
        "coll2",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(!op.ok());
    assert_eq!("Field `.*_txt` cannot be a facet since it's marked as non-indexable.", op.error());

    fields = vec![
        field!("company_name", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
        field!("post", field_types::STRING, false, true, false),
        field!(".*_txt", field_types::STRING, true, false, false),
        field!(".*", field_types::AUTO, false, true),
    ];

    op = env.create_collection_with(
        "coll2",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(!op.ok());
    assert_eq!("Field `.*_txt` must be an optional field.", op.error());

    // don't allow catch all field to be non-indexable

    fields = vec![
        field!("company_name", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
        field!(".*_txt", field_types::STRING, false, true, false),
        field!(".*", field_types::AUTO, false, true, false),
    ];

    op = env.create_collection_with(
        "coll2",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(!op.ok());
    assert_eq!("Field `.*` cannot be marked as non-indexable.", op.error());

    // allow auto field to be non-indexable

    fields = vec![
        field!("company_name", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
        field!("noidx_.*", field_types::AUTO, false, true, false),
    ];

    op = env.create_collection_with(
        "coll3",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(op.ok(), "{}", op.error());

    // don't allow facet to be true when index is false
    fields = vec![
        field!("company_name", field_types::STRING, false),
        field!("num_employees", field_types::INT32, false),
        field!("facet_noindex", field_types::STRING, true, true, false),
    ];

    op = env.create_collection_with(
        "coll4",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(!op.ok());
    assert_eq!("Field `facet_noindex` cannot be a facet since it's marked as non-indexable.", op.error());

    env.drop_collection("coll1");
    env.drop_collection("coll2");
    env.drop_collection("coll3");
    env.drop_collection("coll4");
}

#[test]
fn NullValueUpdate() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, true),
        field!(".*_name", field_types::STRING, true, true),
        field!("unindexed", field_types::STRING, false, true, false),
        field!(".*", field_types::STRING, false, true),
    ];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::STRING).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Running Shoes");
    doc["company_name"] = json!("Nike");
    doc["country"] = json!("USA");
    doc["unindexed"] = json!("Hello");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["title"] = json!(Value::Null);
    doc["company_name"] = json!(Value::Null);
    doc["country"] = json!(Value::Null);

    add_op = coll1.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // try updating the doc with null value again
    add_op = coll1.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // ensure that the fields are removed from the document
    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"].size());
    assert_eq!("Hello", results["hits"][0]["document"]["unindexed"].s());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn NullValueArrayUpdate() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("titles", field_types::STRING_ARRAY, false, true),
        field!(".*_names", field_types::STRING_ARRAY, true, true),
        field!("unindexed", field_types::STRING, false, true, false),
        field!(".*", field_types::STRING_ARRAY, false, true),
    ];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::STRING_ARRAY).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["titles"] = json!(json!(["Running Shoes"]));
    doc["company_names"] = json!(json!(["Nike"]));
    doc["countries"] = json!(json!(["USA", null]));
    doc["unindexed"] = json!("Hello");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `countries` must be an array of string.", add_op.error());

    doc["countries"] = json!(json!([null]));
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `countries` must be an array of string.", add_op.error());

    doc["countries"] = json!(json!(["USA"]));
    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert_eq!(1, coll1.get_num_documents());
    assert_eq!(1, coll1._get_index().num_seq_ids());

    doc["titles"] = json!(Value::Null);
    doc["company_names"] = json!(Value::Null);
    doc["countries"] = json!(Value::Null);

    add_op = coll1.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // try updating the doc with null value again
    add_op = coll1.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert_eq!(1, coll1.get_num_documents());

    // ensure that the fields are removed from the document
    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(2 as usize, results["hits"][0]["document"].size());
    assert_eq!("Hello", results["hits"][0]["document"]["unindexed"].s());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // update with null values inside array
    doc["countries"] = json!(json!([null]));
    add_op = coll1.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `countries` must be an array of string.", add_op.error());

    doc["countries"] = json!(json!(["USA", null]));
    add_op = coll1.add_with(doc.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());
    assert_eq!("Field `countries` must be an array of string.", add_op.error());

    assert_eq!(1, coll1.get_num_documents());

    env.drop_collection("coll1");
}

#[test]
fn EmptyArrayShouldBeAcceptedAsFirstValueOfAutoField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!(".*", field_types::AUTO, false, true)];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    let mut doc = json!({});
    doc["company_name"] = json!("Amazon Inc.");
    doc["tags"] = json!(json!([]));
    doc["country"] = json!("USA");

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    env.drop_collection("coll1");
}

#[test]
fn DISABLED_SchemaUpdateShouldBeAtomicForAllFields() {
    // Disabled in v31, which fails it: a rejected document leaves its new keys in the schema. The Rust server keeps
    // them out (deviation, engine test `a_rejected_document_adds_no_field_to_the_schema`). The test's counts leave
    // out the `int_2` its own first document adds; the counts below include it.
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // when a given field in a document is "bad", other fields should not be partially added to schema

    let mut fields: Vec<F> = vec![field!(".*", field_types::AUTO, false, true)];

    let mut op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "",
        vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
    );
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();

    // insert a document with bad data for that key, but surrounded by "good" keys
    // this should NOT end up creating schema changes
    let mut doc = json!({});
    doc["int_2"] = json!(200);

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    doc["int_1"] = json!(100);
    doc["int_2"] = json!(json!([]));
    doc["int_2"].push_back(json!({}));
    doc["int_3"] = json!(300);

    add_op = coll1.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(!add_op.ok());

    let mut f = coll1.get_fields();

    // `.*` and the first document's `int_2`; nothing from the rejected one.
    assert_eq!(2 as usize, coll1.get_fields().size());
    assert_eq!(1 as usize, coll1.get_sort_fields().size());
    assert_eq!(0 as usize, coll1._get_index()._get_search_index().size());
    assert_eq!(1 as usize, coll1._get_index()._get_numerical_index().size());

    // now insert document with just "int_1" key
    let mut doc2 = json!({});
    doc2["int_1"] = json!(200);
    add_op = coll1.add_with(doc2.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    assert_eq!(3 as usize, coll1.get_fields().size());
    assert_eq!(2 as usize, coll1.get_sort_fields().size());
    assert_eq!(0 as usize, coll1._get_index()._get_search_index().size());
    assert_eq!(2 as usize, coll1._get_index()._get_numerical_index().size());

    env.drop_collection("coll1");
}

#[test]
fn FieldNameMatchingRegexpShouldNotBeIndexed() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!(".*", field_types::AUTO, false, true),
        field!("title", field_types::STRING, false),
        field!("name.*", field_types::STRING, true, true),
    ];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("One Two Three");
    doc1["name.*"] = json!("Rowling");
    doc1["name.*barbaz"] = json!("JK");
    doc1[".*"] = json!("foo");

    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back(doc1.dump());

    coll1.add_many(&mut json_lines, &mut doc1, vec![Arg::from((UPSERT).clone())]);
    json_lines[0] = doc1.dump();
    coll1.add_many(&mut json_lines, &mut doc1, vec![Arg::from((UPSERT).clone())]);

    assert_eq!(1 as usize, coll1._get_index()._get_search_index().size());
    assert_eq!(3 as usize, coll1.get_fields().size());

    let mut results = search!(
        coll1,
        "one",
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

    assert_eq!(1 as usize, results["hits"].size());
}

#[test]
fn AutoFieldValueCoercionRemoval() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "store", "type": "auto", "optional": true}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["store"]["id"] = json!(123);

    coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    // string value will be coerced to integer
    doc1["id"] = json!("1");
    doc1["store"]["id"] = json!("124");
    coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);

    // removal should work correctly
    coll1.remove("1");

    let mut results = search!(
        coll1,
        "*",
        EMPTY,
        "store.id: 124",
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

    assert_eq!(0, results["found"].i());
}

#[test]
fn FieldNameMatchingRegexpShouldNotBeIndexedInNonAutoSchema() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("name.*", field_types::STRING, true, true)];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "",
            vec![Arg::from((0).clone()), Arg::from((field_types::AUTO).clone())],
        )
        .get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["title"] = json!("One Two Three");
    doc1["name.*"] = json!("Rowling");
    doc1["name.*barbaz"] = json!("JK");
    doc1[".*"] = json!("foo");

    let mut json_lines: Vec<String> = vec![];
    json_lines.push_back(doc1.dump());

    coll1.add_many(&mut json_lines, &mut doc1, vec![Arg::from((UPSERT).clone())]);
    json_lines[0] = doc1.dump();
    coll1.add_many(&mut json_lines, &mut doc1, vec![Arg::from((UPSERT).clone())]);

    assert_eq!(1 as usize, coll1._get_index()._get_search_index().size());
    assert_eq!(2 as usize, coll1.get_fields().size());

    let mut results = search!(
        coll1,
        "one",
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

    assert_eq!(1 as usize, results["hits"].size());
}

#[test]
fn EmbedFromFieldJSONInvalidField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    env.set_model_dir(test_models_dir());
    let mut field_json = json!({});
    field_json["name"] = json!("embedding");
    field_json["type"] = json!("float[]");
    field_json["embed"] = json!(json!({}));
    field_json["embed"]["from"] = json!(json!(["name"]));
    field_json["embed"]["model_config"] = json!(json!({}));
    field_json["embed"]["model_config"]["model_name"] = json!("ts/e5-small");

    let mut fields: Vec<ts_schema::Field> = vec![];
    let mut fallback_field_type = String::new();
    let mut arr = json!([]);
    arr.push_back(field_json);

    let mut field_op = env.json_fields_to_fields(false, &mut arr, &mut fallback_field_type, &mut fields);

    assert!(!field_op.ok());
    assert_eq!(
        "Property `embed.from` can only refer to string, string array or image (for supported models) fields.",
        field_op.error()
    );
}

#[test]
fn EmbedFromNotArray() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    env.set_model_dir(test_models_dir());
    let mut field_json = json!({});
    field_json["name"] = json!("embedding");
    field_json["type"] = json!("float[]");
    field_json["embed"] = json!(json!({}));
    field_json["embed"]["from"] = json!("name");
    field_json["embed"]["model_config"] = json!(json!({}));
    field_json["embed"]["model_config"]["model_name"] = json!("ts/e5-small");

    let mut fields: Vec<ts_schema::Field> = vec![];
    let mut fallback_field_type = String::new();
    let mut arr = json!([]);
    arr.push_back(field_json);

    let mut field_op = env.json_fields_to_fields(false, &mut arr, &mut fallback_field_type, &mut fields);

    assert!(!field_op.ok());
    assert_eq!("Property `embed.from` must be an array.", field_op.error());
}

#[test]
fn ModelParametersWithoutEmbedFrom() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    env.set_model_dir(test_models_dir());
    let mut field_json = json!({});
    field_json["name"] = json!("embedding");
    field_json["type"] = json!("float[]");
    field_json["embed"]["model_config"] = json!(json!({}));
    field_json["embed"]["model_config"]["model_name"] = json!("ts/e5-small");

    let mut fields: Vec<ts_schema::Field> = vec![];
    let mut fallback_field_type = String::new();
    let mut arr = json!([]);
    arr.push_back(field_json);

    let mut field_op = env.json_fields_to_fields(false, &mut arr, &mut fallback_field_type, &mut fields);
    assert!(!field_op.ok());
    assert_eq!("Property `embed` must contain a `from` property.", field_op.error());
}

#[test]
fn EmbedFromBasicValid() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    env.set_model_dir(test_models_dir());
    let mut schema = parse(
        r#"{
        "name": "obj_coll",
        "fields": [
            {"name": "name", "type": "string"},
            {"name": "embedding", "type":"float[]", "embed":{"from": ["name"],
                "model_config": {"model_name": "ts/e5-small"}}}
        ]
    }"#,
    );

    let mut obj_coll_op = env.create_collection_json(schema.clone());

    assert!(obj_coll_op.ok(), "{}", obj_coll_op.error());
    let mut obj_coll = obj_coll_op.get();

    let mut doc1 = json!({});
    doc1["name"] = json!("One Two Three");

    let mut add_res = obj_coll.add(doc1.dump());

    assert!(add_res.ok(), "{}", add_res.error());
    assert!(add_res.get()["name"].is_string());
    assert!(add_res.get()["embedding"].is_array());
    assert_eq!(384 as usize, add_res.get()["embedding"].size());
}

#[test]
fn WrongDataTypeForEmbedFrom() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "obj_coll",
        "fields": [
            {"name": "age", "type": "int32"},
            {"name": "embedding", "type":"float[]", "embed":{"from": ["age"],
                "model_config": {"model_name": "ts/e5-small"}}}
        ]
    }"#,
    );

    let mut obj_coll_op = env.create_collection_json(schema.clone());

    assert!(!obj_coll_op.ok());
    assert_eq!(
        "Property `embed.from` can only refer to string, string array or image (for supported models) fields.",
        obj_coll_op.error()
    );
}

#[test]
fn StoreInvalidInput() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "obj_coll",
        "fields": [
            {"name": "age", "type": "int32", "store": "qwerty"}
        ]
    }"#,
    );

    let mut obj_coll_op = env.create_collection_json(schema.clone());

    assert!(!obj_coll_op.ok());
    assert_eq!("The `store` property of the field `age` should be a boolean.", obj_coll_op.error());
}

#[test]
fn InvalidstemValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "test",
        "fields": [
            {"name": "name", "type": "string", "stem": "qwerty"}
        ]
    }"#,
    );

    let mut obj_coll_op = env.create_collection_json(schema.clone());
    assert!(!obj_coll_op.ok());
    assert_eq!("The `stem` property of the field `name` should be a boolean.", obj_coll_op.error());

    schema = parse(
        r#"{
        "name": "test",
        "fields": [
            {"name": "name", "type": "int32", "stem": true}
        ]
    }"#,
    );

    obj_coll_op = env.create_collection_json(schema.clone());
    assert!(!obj_coll_op.ok());
    assert_eq!("The `stem` property is only allowed for string and string[] fields.", obj_coll_op.error());
}

#[test]
fn GeopointSortValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "test",
        "fields": [
            {"name": "geo", "type": "geopoint", "sort": false}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(!create_op.ok());
    assert_eq!(
        "The `sort` property of the field `geo` having `geopoint` type cannot be `false`. The sort index is used during GeoSearch.",
        create_op.error()
    );

    schema = parse(
        r#"{
        "name": "test",
        "fields": [
            {"name": "geo_array", "type": "geopoint[]", "sort": false}
        ]
    }"#,
    );

    create_op = env.create_collection_json(schema.clone());
    assert!(!create_op.ok());
    assert_eq!(
        "The `sort` property of the field `geo_array` having `geopoint[]` type cannot be `false`. The sort index is used during GeoSearch.",
        create_op.error()
    );
}

#[test]
fn FieldTokenSeparators() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "TokenSymbols",
        "fields": [
            {"name": "product", "type": "string", "token_separators":["-"], "symbols_to_index":["_"]}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut coll = create_op.get();
    let mut fields = coll.get_fields();

    assert_eq!(1 as usize, fields.size());
    assert_eq!(1 as usize, fields[0].token_separators.size());
    assert_eq!('-', fields[0].token_separators[0]);
    assert_eq!(1 as usize, fields[0].symbols_to_index.size());
    assert_eq!('_', fields[0].symbols_to_index[0]);

    //create another collection without fieldwise token separators
    let mut schema2 = parse(
        r#"{
                "name": "TokenSymbols2",
                "fields": [
                    {"name": "product", "type": "string"}
                ]
            }"#,
    );

    create_op = env.create_collection_json(schema2.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut coll2 = create_op.get();

    let mut doc = json!({});

    doc["product"] = json!("Nike-Running Shoe");
    assert!(coll.add(doc.dump()).ok());
    assert!(coll2.add(doc.dump()).ok());

    doc["product"] = json!("Adidias_Running_Shoe");
    assert!(coll.add(doc.dump()).ok());
    assert!(coll2.add(doc.dump()).ok());

    let mut res = search!(
        coll,
        "running",
        ["product"],
        "",
        EMPTY,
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
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"]);

    //search in anothe collection without fieldwise token separators
    res = search!(
        coll2,
        "running",
        ["product"],
        "",
        EMPTY,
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
    )
    .get();

    assert_eq!(0 as usize, res["hits"].size());

    //field level token separators should take presidence over collection level
    let mut schema3 = parse(
        r#"{
                "name": "TokenSymbols3",
                "fields": [
                    {"name": "product", "type": "string", "token_separators":["-"]}
                ],
                "token_separators":["_"]
            }"#,
    );

    create_op = env.create_collection_json(schema3.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut coll3 = create_op.get();

    doc["product"] = json!("Nike-Running_Shoe");
    assert!(coll3.add(doc.dump()).ok());

    doc["product"] = json!("Nike_Running-Shoe");
    assert!(coll3.add(doc.dump()).ok());

    res = search!(
        coll,
        "running",
        ["product"],
        "",
        EMPTY,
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
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"]); //field token separator works over collection level

    //validation

    //multi char string is not permitted
    let mut invalid_schema = parse(
        r#"{
                "name": "invalid_schema",
                "fields": [
                    {"name": "product", "type": "string", "token_separators":["_+#"], "symbols_to_index":["_"]}
                ]
            }"#,
    );

    create_op = env.create_collection_json(invalid_schema.clone());
    assert!(!create_op.ok());
    assert_eq!("The `token_separators` must be an array of characters.", create_op.error());

    //non string vals not permitted
    invalid_schema = parse(
        r#"{
                    "name": "invalid_schema",
                    "fields": [
                        {"name": "product", "type": "string", "token_separators":["_"], "symbols_to_index":[1]}
                    ]
                }"#,
    );

    create_op = env.create_collection_json(invalid_schema.clone());
    assert!(!create_op.ok());
    assert_eq!("The `symbols_to_index` must be an array of characters.", create_op.error());
}

#[test]
fn FieldTokenSeparatorsOnRestart() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "TokenSymbols",
        "fields": [
            {"name": "product", "type": "string", "token_separators":["-"], "symbols_to_index":["_"]},
            {"name": "desc", "type": "string", "token_separators":["&"], "symbols_to_index":["$"]}
        ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());

    let mut collection = create_op.get();

    let mut fields = collection.get_fields();

    assert_eq!(2 as usize, fields.size());
    assert_eq!("product", fields[0].name);
    assert_eq!(1 as usize, fields[0].token_separators.size());
    assert_eq!('-', fields[0].token_separators[0]);
    assert_eq!(1 as usize, fields[0].symbols_to_index.size());
    assert_eq!('_', fields[0].symbols_to_index[0]);

    assert_eq!("desc", fields[1].name);
    assert_eq!(1 as usize, fields[1].token_separators.size());
    assert_eq!('&', fields[1].token_separators[0]);
    assert_eq!(1 as usize, fields[1].symbols_to_index.size());
    assert_eq!('$', fields[1].symbols_to_index[0]);

    //dispose collection manager and reload
    drop(create_op);
    drop(collection);
    fields.clear();

    let mut state_dir_path = (test_tmp_path("/collection_all_fields")).to_string();
    env.restart();

    let mut collection = env.get_collection("TokenSymbols").unwrap();

    fields = collection.get_fields();

    assert_eq!(2 as usize, fields.size());
    assert_eq!("product", fields[0].name);
    assert_eq!(1 as usize, fields[0].token_separators.size());
    assert_eq!('-', fields[0].token_separators[0]);
    assert_eq!(1 as usize, fields[0].symbols_to_index.size());
    assert_eq!('_', fields[0].symbols_to_index[0]);

    assert_eq!("desc", fields[1].name);
    assert_eq!(1 as usize, fields[1].token_separators.size());
    assert_eq!('&', fields[1].token_separators[0]);
    assert_eq!(1 as usize, fields[1].symbols_to_index.size());
    assert_eq!('$', fields[1].symbols_to_index[0]);
}

#[test]
fn FieldNameEmpty() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "test",
        "fields": [ {"name": "", "type": "string"} ]
    }"#,
    );

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(!create_op.ok());
    assert_eq!("Field name cannot be empty.", create_op.error());
}
