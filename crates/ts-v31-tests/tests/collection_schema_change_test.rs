//! v31 `test/collection_schema_change_test.cpp`, ported (see `src/lib.rs`).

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
fn AddNewFieldsToCollection() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("The quick brown fox was too fast.");
    doc["tags"] = json!(json!(["experimental", "news"]));
    doc["category"] = json!("animals");
    doc["quantity"] = json!(100);
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "fox", ["title"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "tags", "type": "string[]", "infix": true},
            {"name": "category", "type": "string", "sort": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    results = search!(
        coll1,
        "eriment",
        ["tags"],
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

    sort_fields = vec![sort_by("category", "DESC")];
    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        EMPTY,
        sort_fields,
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

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "quantity", "type": "int32", "facet": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "quantity: 100",
        ["quantity"],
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
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!("100", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"]);

    // add a dynamic field
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*_bool", "type": "bool"},
            {"name": "age", "type": "auto", "optional": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    let mut coll_fields = coll1.get_fields();
    assert_eq!(7 as usize, coll_fields.size());
    assert_eq!(".*_bool", coll_fields[5].name);
    assert_eq!("age", coll_fields[6].name);

    doc["id"] = json!("1");
    doc["title"] = json!("The one");
    doc["tags"] = json!(json!(["sports", "news"]));
    doc["category"] = json!("things");
    doc["quantity"] = json!(200);
    doc["points"] = json!(100);
    doc["on_sale_bool"] = json!(true);
    doc["age"] = json!(45);

    assert!(coll1.add(doc.dump()).ok());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "on_sale_bool: true",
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
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "*",
        EMPTY,
        "age: 45",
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
    assert_eq!("1", results["hits"][0]["document"]["id"].s());

    // add auto field
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    doc["id"] = json!("2");
    doc["title"] = json!("The two");
    doc["tags"] = json!(json!(["sports", "news"]));
    doc["category"] = json!("things");
    doc["quantity"] = json!(200);
    doc["points"] = json!(100);
    doc["on_sale_bool"] = json!(false);
    doc["foobar"] = json!(123);

    assert!(coll1.add(doc.dump()).ok());
    results = search!(
        coll1,
        "*",
        EMPTY,
        "foobar: 123",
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
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // try to add auto field again
    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("The schema already contains a `.*` field.", alter_op.error());

    // try to add a regular field with 2 auto fields
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "bar", "type": "auto"},
            {"name": ".*", "type": "auto"},
            {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("There can be only one field named `.*`.", alter_op.error());

    // add non-index field
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "raw", "type": "int32", "index": false, "optional": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    // try to add `id` field
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "id", "type": "int32"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("Field `id` cannot be altered.", alter_op.error());

    assert_eq!(9 as usize, coll1.get_schema().size());
    // DEV typesense#2653: the resolved `auto` field replaces its declaration (v31 lists both).
    assert_eq!(11 as usize, coll1.get_fields().size());
    assert_eq!(5 as usize, coll1._get_index()._get_numerical_index().size());

    // fields should also be persisted properly on disk
    let mut collection_meta_json = String::new();
    collection_meta_json = env.collection_meta("coll1");
    let mut collection_meta = parse(&collection_meta_json);
    assert_eq!(11 as usize, collection_meta["fields"].size());

    // try restoring collection from disk: all fields should be preserved
    drop(coll1);
    env.restart();
    let mut coll1 = env.get_collection("coll1").unwrap();

    assert_eq!(9 as usize, coll1.get_schema().size());
    // DEV typesense#2653: the resolved `auto` field replaces its declaration (v31 lists both).
    assert_eq!(11 as usize, coll1.get_fields().size());
    assert_eq!(5 as usize, coll1._get_index()._get_numerical_index().size());

    env.drop_collection("coll1");
}

#[test]
fn DropFieldsFromCollection() {
    let mut env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!(".*", field_types::AUTO, false),
        field!("title", field_types::STRING, false, false, true, "", 1, 1),
        field!("location", field_types::GEOPOINT, false),
        field!("locations", field_types::GEOPOINT_ARRAY, false),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, true),
    ];

    let mut coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "points",
            vec![Arg::from((0).clone()), Arg::from(("auto").clone())],
        )
        .get();

    let mut lat_lngs: Vec<Vec<f64>> = vec![];
    lat_lngs.push_back([48.85821022164442, 2.294239067890161]);

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("The quick brown fox was too fast.");
    doc["location"] = json!(json!([48.85821022164442, 2.294239067890161]));
    doc["locations"] = json!(lat_lngs);
    doc["tags"] = json!(json!(["experimental", "news"]));
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*", "drop": true},
            {"name": "title", "drop": true},
            {"name": "location", "drop": true},
            {"name": "locations", "drop": true},
            {"name": "tags", "drop": true},
            {"name": "points", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    let mut res_op = search!(coll1, "quick", ["title"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `title` in the schema.", res_op.error());

    let mut search_schema = coll1.get_schema();
    assert_eq!(0 as usize, search_schema.size());

    let mut coll_fields = coll1.get_fields();
    assert_eq!(0 as usize, coll_fields.size());

    assert_eq!(0 as usize, coll1._get_index()._get_search_index().size());
    assert_eq!(0 as usize, coll1._get_index()._get_numerical_index().size());
    assert_eq!(0 as usize, coll1._get_index()._get_infix_index().size());
    assert_eq!(1, coll1._get_index().num_seq_ids());
    assert_eq!("", coll1.get_fallback_field_type());
    assert_eq!("", coll1.get_default_sorting_field());

    // try to drop `id` field
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "id", "drop": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("Field `id` cannot be altered.", alter_op.error());

    // try restoring collection from disk: all fields should be deleted
    drop(coll1);
    env.restart();
    let mut coll1 = env.get_collection("coll1").unwrap();

    search_schema = coll1.get_schema();
    assert_eq!(0 as usize, search_schema.size());

    coll_fields = coll1.get_fields();
    assert_eq!(0 as usize, coll_fields.size());

    assert_eq!(0 as usize, coll1._get_index()._get_search_index().size());
    assert_eq!(0 as usize, coll1._get_index()._get_numerical_index().size());
    assert_eq!(0 as usize, coll1._get_index()._get_infix_index().size());
    assert_eq!(1, coll1._get_index().num_seq_ids());
    assert_eq!("", coll1.get_default_sorting_field());
    assert_eq!("", coll1.get_fallback_field_type());

    results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());

    res_op = search!(coll1, "quick", ["title"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5);
    assert!(!res_op.ok());
    assert_eq!("Could not find a field named `title` in the schema.", res_op.error());

    env.drop_collection("coll1");
}

#[test]
fn AlterValidations() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", 1, 1),
        field!("location", field_types::GEOPOINT, false),
        field!("locations", field_types::GEOPOINT_ARRAY, false),
        field!("tags", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, true),
    ];

    let mut coll_create_op = env.create_collection_with(
        "coll1",
        1,
        &fields,
        "points",
        vec![Arg::from((0).clone()), Arg::from(("").clone())],
    );
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut coll1 = coll_create_op.get();

    let mut lat_lngs: Vec<Vec<f64>> = vec![];
    lat_lngs.push_back([48.85821022164442, 2.294239067890161]);

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("The quick brown fox was too fast.");
    doc["location"] = json!(json!([48.85821022164442, 2.294239067890161]));
    doc["locations"] = json!(lat_lngs);
    doc["tags"] = json!(json!(["experimental", "news"]));
    doc["desc"] = json!("Story about fox.");
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    // 1. Modify existing field, which is not supported

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "title", "type": "string[]"}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Field `title` is already part of the schema: To change this field, drop it first before adding it back to the schema.",
        alter_op.error()
    );

    // 2. Bad field format
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "age", "typezzz": "int32"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Wrong format for `fields`. It should be an array of objects containing `name`, `type`, `optional` and `facet` properties.",
        alter_op.error()
    );

    // 3. Try to drop non-existing field
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "age", "drop": true}
        ]
    }"#,
    );
    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("Field `age` is not part of collection schema.", alter_op.error());

    // 4. Bad value for `drop` parameter
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "title", "drop": 123}
        ]
    }"#,
    );
    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("Field `title` must have a drop value of `true`.", alter_op.error());

    // 5. New field schema should match on-disk data
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "desc", "type": "int32"}
        ]
    }"#,
    );
    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Schema change is incompatible with the type of documents already stored in this collection. Existing data for field `desc` cannot be coerced into an int32.",
        alter_op.error()
    );

    // 6. Prevent non-optional field when on-disk data has missing values
    doc.clear();
    doc["id"] = json!("1");
    doc["title"] = json!("The brown lion was too slow.");
    doc["location"] = json!(json!([68.85821022164442, 4.294239067890161]));
    doc["locations"] = json!(lat_lngs);
    doc["tags"] = json!(json!(["lion", "zoo"]));
    doc["points"] = json!(200);

    assert!(coll1.add(doc.dump()).ok());

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "desc", "type": "string", "optional": false}
        ]
    }"#,
    );
    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Field `desc` has been declared in the schema, but is not found in the documents already present in the collection. If you still want to add this field, set it as `optional: true`.",
        alter_op.error()
    );

    // 7. schema JSON missing "fields" property
    schema_changes = parse(
        r#"{
        "foo": "bar"
    }"#,
    );
    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "The `fields` value should be an array of objects containing the field `name` and other properties.",
        alter_op.error()
    );

    // 8. sending full collection schema, like creation body
    schema_changes = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "points", "type": "int32"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("Only `fields` and `metadata` can be updated at the moment.", alter_op.error());

    // 9. bad datatype in alter
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "title", "drop": true},
            {"name": "title", "type": "foobar"}
        ]
    }"#,
    );
    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("Field `title` has an invalid data type `foobar`, see docs for supported data types.", alter_op.error());

    // add + drop `id` field
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "id", "drop": true},
            {"name": "id", "type": "string"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!("Field `id` cannot be altered.", alter_op.error());

    env.drop_collection("coll1");
}

#[test]
fn DropPropertyShouldNotBeAllowedInSchemaCreation() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut req_json = parse(
        r#"{
        "name": "coll1",
        "fields": [{"name": "title", "type": "string", "drop": true}]
    }"#,
    );

    let mut coll1_op = env.create_collection_json(req_json.clone());
    assert!(!coll1_op.ok());
    assert_eq!("Invalid property `drop` on field `title`: it is allowed only during schema update.", coll1_op.error());

    env.drop_collection("coll1");
}

#[test]
fn AbilityToDropAndReAddIndexAtTheSameTime() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut req_json = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "timestamp", "type": "int32"},
            {"name": "timestamps", "type": "int32[]"}
        ]
    }"#,
    );

    let mut coll1_op = env.create_collection_json(req_json.clone());
    assert!(coll1_op.ok(), "{}", coll1_op.error());

    let mut coll1 = coll1_op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Hello");
    doc["timestamp"] = json!(3433232);
    doc["timestamps"] = json!(json!([1, 2, 3]));

    assert!(coll1.add(doc.dump()).ok());

    // try to alter with a bad type

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "title", "drop": true},
            {"name": "title", "type": "int32"}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Field `title` cannot be altered from `string` to `int32`: only widening or same-meaning type changes are allowed.",
        alter_op.error()
    );

    // existing data should not have been touched
    let mut res = search!(coll1, "he", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());

    // drop re-add with facet index
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "title", "drop": true},
            {"name": "title", "type": "string", "facet": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    res = search!(coll1, "*", EMPTY, "", ["title"], EMPTY, [0], 3, 1, FREQUENCY, [true]).get();

    assert_eq!(1, res["found"].i());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!(1 as usize, res["facet_counts"].size());
    assert_eq!(4 as usize, res["facet_counts"][0].size());
    assert_eq!("title", res["facet_counts"][0]["field_name"]);
    assert_eq!(1 as usize, res["facet_counts"][0]["counts"].size());
    assert_eq!("Hello", res["facet_counts"][0]["counts"][0]["value"].s());

    // migrate int32 to int64
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "timestamp", "drop": true},
            {"name": "timestamp", "type": "int64"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    assert_eq!("int64", coll1.get_schema()["timestamp"].type_);

    // migrate int32[] to int64[]
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "timestamps", "drop": true},
            {"name": "timestamps", "type": "int64[]"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    assert_eq!("int64[]", coll1.get_schema()["timestamps"].type_);

    env.drop_collection("coll1");
}

#[test]
fn AddAndDropFieldImmediately() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", 1, 1),
        field!("points", field_types::INT32, true),
    ];

    let mut coll1 = env
        .create_collection_with("coll1", 1, &fields, "points", vec![Arg::from((0).clone()), Arg::from(("").clone())])
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("The quick brown fox was too fast.");
    doc["points"] = json!(100);
    doc["quantity_int"] = json!(1000);
    doc["some_txt"] = json!("foo");

    assert!(coll1.add(doc.dump()).ok());
    assert_eq!(2 as usize, coll1.get_schema().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    let mut results = search!(coll1, "*", EMPTY, "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    // add a field via alter which we will try dropping later
    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*_int", "type": "int32", "optional": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());
    assert_eq!(3 as usize, coll1.get_schema().size());
    assert_eq!(4 as usize, coll1.get_fields().size());
    assert_eq!(1 as usize, coll1.get_dynamic_fields().size());

    results = search!(coll1, "*", EMPTY, "quantity_int: 1000", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    // drop + re-add dynamic field
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*_int", "type": "int32", "facet": true},
            {"name": ".*_int", "drop": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    assert_eq!(3 as usize, coll1.get_schema().size());
    assert_eq!(4 as usize, coll1.get_fields().size());
    assert_eq!(1 as usize, coll1.get_dynamic_fields().size());

    results = search!(coll1, "*", EMPTY, "", ["quantity_int"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("quantity_int", results["facet_counts"][0]["field_name"].s());

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*_int", "drop": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    assert_eq!(2 as usize, coll1.get_schema().size());
    assert_eq!(2 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    // with bad on-disk data
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*_txt", "type": "int32"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Schema change is incompatible with the type of documents already stored in this collection. Existing data for field `some_txt` cannot be coerced into an int32.",
        alter_op.error()
    );

    assert_eq!(2 as usize, coll1.get_schema().size());
    assert_eq!(2 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());
}

#[test]
fn DropSpecificDynamicField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut req_json = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": ".*_int", "type": "int32", "facet": true}
        ]
    }"#,
    );

    let mut coll1_op = env.create_collection_json(req_json.clone());
    assert!(coll1_op.ok(), "{}", coll1_op.error());

    let mut coll1 = coll1_op.get();

    let mut doc = json!({});
    doc["quantity_int"] = json!(1000);
    assert!(coll1.add(doc.dump()).ok());

    assert_eq!(2 as usize, coll1.get_fields().size());
    assert_eq!(1 as usize, coll1.get_schema().size());
    assert_eq!(1 as usize, coll1.get_dynamic_fields().size());

    // drop specific field via alter which we will try dropping later
    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "quantity_int", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_schema().size());
    assert_eq!(1 as usize, coll1.get_dynamic_fields().size());
}

#[test]
fn AddDynamicFieldMatchingMultipleFields() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "", 1, 1),
        field!("points", field_types::INT32, true),
    ];

    let mut coll1 = env
        .create_collection_with("coll1", 1, &fields, "points", vec![Arg::from((0).clone()), Arg::from(("").clone())])
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("The quick brown fox was too fast.");
    doc["points"] = json!(100);
    doc["quantity_int"] = json!(1000);
    doc["year_int"] = json!(2020);

    assert!(coll1.add(doc.dump()).ok());
    assert_eq!(2 as usize, coll1.get_schema().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    // add a dynamic field via alter that will target both _int fields
    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*_int", "type": "int32", "optional": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());
    assert_eq!(4 as usize, coll1.get_schema().size());
    assert_eq!(5 as usize, coll1.get_fields().size());
    assert_eq!(1 as usize, coll1.get_dynamic_fields().size());

    let mut results =
        search!(coll1, "*", EMPTY, "quantity_int: 1000", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    results = search!(coll1, "*", EMPTY, "year_int: 2020", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    // drop + re-add dynamic field that targets 2 underlying fields
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*_int", "type": "int32", "facet": true},
            {"name": ".*_int", "drop": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    assert_eq!(4 as usize, coll1.get_schema().size());
    assert_eq!(5 as usize, coll1.get_fields().size());
    assert_eq!(1 as usize, coll1.get_dynamic_fields().size());

    results = search!(coll1, "*", EMPTY, "", ["quantity_int"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("quantity_int", results["facet_counts"][0]["field_name"].s());

    results = search!(coll1, "*", EMPTY, "", ["year_int"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1, results["facet_counts"][0]["counts"][0]["count"].i());
    assert_eq!("year_int", results["facet_counts"][0]["field_name"].s());

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": ".*_int", "drop": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    assert_eq!(2 as usize, coll1.get_schema().size());
    assert_eq!(2 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());
}

#[test]
fn DropFieldNotExistingInDocuments() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // optional title field
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, true, true, "", 1, 1),
        field!("points", field_types::INT32, true),
    ];

    let mut coll1 = env
        .create_collection_with("coll1", 1, &fields, "points", vec![Arg::from((0).clone()), Arg::from(("").clone())])
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "title", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());
}

#[test]
fn ChangeFieldToCoercableTypeIsAllowed() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // optional title field
    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, true, true, "", 1, 1),
        field!("points", field_types::INT32, true),
    ];

    let mut coll1 = env
        .create_collection_with("coll1", 1, &fields, "points", vec![Arg::from((0).clone()), Arg::from(("").clone())])
        .get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["points"] = json!(100);

    assert!(coll1.add(doc.dump()).ok());

    // coerce field from int to string
    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "points", "drop": true},
            {"name": "points", "type": "string"}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Field `points` cannot be altered from `int32` to `string`: only widening or same-meaning type changes are allowed.",
        alter_op.error()
    );
}

#[test]
fn ChangeFromPrimitiveToDynamicField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut req_json = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "tags", "type": "string"}
        ]
    }"#,
    );

    let mut coll1_op = env.create_collection_json(req_json.clone());
    assert!(coll1_op.ok(), "{}", coll1_op.error());

    let mut coll1 = coll1_op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["tags"] = json!("123");

    assert!(coll1.add(doc.dump()).ok());

    assert_eq!(1 as usize, coll1.get_schema().size());
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    // try to alter to string* type

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "tags", "drop": true},
            {"name": "tags", "type": "string*", "facet": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    let mut results = search!(coll1, "123", ["tags"], "", ["tags"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    assert_eq!(1 as usize, coll1.get_schema().size());
    // DEV typesense#2653: the resolved field replaces its `string*`/`auto` declaration (v31 lists both).
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    // go back to plain string type
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "tags", "drop": true},
            {"name": "tags", "type": "string", "facet": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    results = search!(coll1, "123", ["tags"], "", ["tags"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    assert_eq!(1 as usize, coll1.get_schema().size());
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());
}

#[test]
fn ChangeFromPrimitiveToAutoField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut req_json = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "tags", "type": "string"}
        ]
    }"#,
    );

    let mut coll1_op = env.create_collection_json(req_json.clone());
    assert!(coll1_op.ok(), "{}", coll1_op.error());

    let mut coll1 = coll1_op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["tags"] = json!("123");

    assert!(coll1.add(doc.dump()).ok());

    assert_eq!(1 as usize, coll1.get_schema().size());
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    // try to alter to auto type

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "tags", "drop": true},
            {"name": "tags", "type": "auto", "facet": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    let mut results = search!(coll1, "123", ["tags"], "", ["tags"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    assert_eq!(1 as usize, coll1.get_schema().size());
    // DEV typesense#2653: the resolved field replaces its `string*`/`auto` declaration (v31 lists both).
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    // go back to plain string type
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "tags", "drop": true},
            {"name": "tags", "type": "string", "facet": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    results = search!(coll1, "123", ["tags"], "", ["tags"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    assert_eq!(1 as usize, coll1.get_schema().size());
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());
}

#[test]
fn ChangeFromStringStarToAutoField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut req_json = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "tags", "type": "string*"}
        ]
    }"#,
    );

    let mut coll1_op = env.create_collection_json(req_json.clone());
    assert!(coll1_op.ok(), "{}", coll1_op.error());

    let mut coll1 = coll1_op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["tags"] = json!("123");

    assert!(coll1.add(doc.dump()).ok());

    assert_eq!(1 as usize, coll1.get_schema().size());
    // DEV typesense#2653: the resolved field replaces its `string*`/`auto` declaration (v31 lists both).
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    // try to alter to auto type

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "tags", "drop": true},
            {"name": "tags", "type": "auto", "facet": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    let mut results = search!(coll1, "123", ["tags"], "", ["tags"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    assert_eq!(1 as usize, coll1.get_schema().size());
    // DEV typesense#2653: the resolved field replaces its `string*`/`auto` declaration (v31 lists both).
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());

    // go back to string* type
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "tags", "drop": true},
            {"name": "tags", "type": "string*", "facet": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    results = search!(coll1, "123", ["tags"], "", ["tags"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5).get();
    assert_eq!(1, results["found"].i());

    assert_eq!(1 as usize, coll1.get_schema().size());
    // DEV typesense#2653: the resolved field replaces its `string*`/`auto` declaration (v31 lists both).
    assert_eq!(1 as usize, coll1.get_fields().size());
    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());
}

#[test]
fn OrderOfDropShouldNotMatter() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut req_json = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "loc", "type": "geopoint"}
        ]
    }"#,
    );

    let mut coll1_op = env.create_collection_json(req_json.clone());
    assert!(coll1_op.ok(), "{}", coll1_op.error());

    let mut coll1 = coll1_op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["loc"] = json!(json!([1, 2]));

    assert!(coll1.add(doc.dump()).ok());

    // try to alter to a bad type (int32)

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "loc", "type": "int32"},
            {"name": "loc", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Field `loc` cannot be altered from `geopoint` to `int32`: only widening or same-meaning type changes are allowed.",
        alter_op.error()
    );

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "loc", "drop": true},
            {"name": "loc", "type": "int32"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Field `loc` cannot be altered from `geopoint` to `int32`: only widening or same-meaning type changes are allowed.",
        alter_op.error()
    );
}

#[test]
fn IndexFalseToTrue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut req_json = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string", "index": false, "facet": false, "optional": true}
        ]
    }"#,
    );

    let mut coll1_op = env.create_collection_json(req_json.clone());
    assert!(coll1_op.ok(), "{}", coll1_op.error());

    let mut coll1 = coll1_op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Typesense");

    assert!(coll1.add(doc.dump()).ok());

    // make field indexable

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "title", "drop": true},
            {"name": "title", "type": "string", "index": true, "facet": true, "optional": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    let mut res_op = search!(coll1, "type", ["title"], "", ["title"], EMPTY, [0], 3, 1, FREQUENCY, [true], 5);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());
    assert_eq!(1 as usize, res_op.get()["facet_counts"].size());
}

#[test]
fn DropGeoPointArrayField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // when a value is `null` initially, and is altered, subsequent updates should not fail
    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "geoloc", "type": "geopoint[]"}
        ]
    }"#,
    );

    let mut coll_create_op = env.create_collection_json(schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());
    let mut coll1 = coll_create_op.get();

    let mut doc = parse(
        r#"{
        "geoloc": [[10, 20]]
    }"#,
    );

    assert!(coll1.add(doc.dump()).ok());
    assert!(coll1.add(doc.dump()).ok());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "geoloc", "drop": true},
            {"name": "_geoloc", "type": "geopoint[]", "optional": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());
}

#[test]
fn AddingFieldWithExistingNullValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // when a value is `null` initially, and is altered, subsequent updates should not fail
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
    doc["num"] = json!(Value::Null);
    assert!(coll1.add(doc.dump()).ok());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "num", "type": "int32", "optional": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    // now try updating the doc
    doc["id"] = json!("0");
    doc["title"] = json!("Sample Title 1");
    doc["num"] = json!(100);
    assert!(coll1.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());

    let mut res = search!(coll1, "*", EMPTY, "num:100", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(1 as usize, res["hits"].size());
}

#[test]
fn DropIntegerFieldAndAddStringValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": ".*", "type": "auto"}
        ]
    }"#,
    );

    let mut coll_create_op = env.create_collection_json(schema.clone());
    assert!(coll_create_op.ok(), "{}", coll_create_op.error());

    let mut coll1 = coll_create_op.get();

    // index a label field as integer

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["label"] = json!("hello");
    doc["title"] = json!("Foo");
    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    // drop this field from schema
    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "label", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    // add new document with a string label
    doc["id"] = json!("1");
    doc["label"] = json!(1000);
    doc["title"] = json!("Bar");
    add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    // now we have documents which have both string and integer for the same field :BOOM:
    // schema change operation should not be allowed at this point
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "year", "type": "int32", "optional": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(!alter_op.ok());
    assert_eq!(
        "Schema change is incompatible with the type of documents already stored in this collection. Existing data for field `label` cannot be coerced into an int64.",
        alter_op.error()
    );

    // but should allow the problematic field to be dropped
    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "label", "drop": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    // add document with another field
    doc["id"] = json!("2");
    doc["label"] = json!("xyz");
    doc["year"] = json!(1947);
    add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    // try searching for string label
    let mut res_op = search!(coll1, "xyz", ["label"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());
}

#[test]
fn NestedFieldExplicitSchemaDropping() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // Plain object field
    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "person", "type": "object"},
            {"name": "school.city", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("Test");
    doc["person"] = json!(json!({}));
    doc["person"]["name"] = json!("Jack");
    doc["school"] = json!(json!({}));
    doc["school"]["city"] = json!("NYC");

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut fields = coll1.get_fields();
    let mut schema_map = coll1.get_schema();

    assert_eq!(4 as usize, fields.size());
    assert_eq!(4 as usize, schema_map.size());
    assert_eq!(2 as usize, coll1.get_nested_fields().size());

    // drop object field

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "person", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    fields = coll1.get_fields();
    schema_map = coll1.get_schema();

    assert_eq!(2 as usize, fields.size());
    assert_eq!(2 as usize, schema_map.size());
    assert_eq!(1 as usize, coll1.get_nested_fields().size());

    // drop primitive nested field

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "school.city", "drop": true}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    fields = coll1.get_fields();
    schema_map = coll1.get_schema();

    assert_eq!(1 as usize, fields.size());
    assert_eq!(1 as usize, schema_map.size());
    assert_eq!(0 as usize, coll1.get_nested_fields().size());
}

#[test]
fn NestedFieldSchemaAdditions() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("Test");
    doc["person"] = json!(json!({}));
    doc["person"]["name"] = json!("Jack");
    doc["school"] = json!(json!({}));
    doc["school"]["city"] = json!("NYC");
    doc["school"]["state"] = json!("NY");

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut fields = coll1.get_fields();
    let mut schema_map = coll1.get_schema();

    assert_eq!(1 as usize, fields.size());
    assert_eq!(1 as usize, schema_map.size());
    assert_eq!(0 as usize, coll1.get_nested_fields().size());

    // add plain object field

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "person", "type": "object"}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    fields = coll1.get_fields();
    schema_map = coll1.get_schema();

    assert_eq!(3 as usize, fields.size());
    assert_eq!(3 as usize, schema_map.size());
    assert_eq!(1 as usize, coll1.get_nested_fields().size());

    // nested primitive field

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "school.city", "type": "string"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    fields = coll1.get_fields();
    schema_map = coll1.get_schema();

    assert_eq!(4 as usize, fields.size());
    assert_eq!(4 as usize, schema_map.size());
    assert_eq!(2 as usize, coll1.get_nested_fields().size());

    // try searching on new fields
    let mut res_op = search!(coll1, "jack", ["person.name"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    res_op = search!(coll1, "nyc", ["school.city"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());
}

#[test]
fn DropAndReAddNestedObject() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "person", "type": "object"},
            {"name": "school.city", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("Test");
    doc["person"] = json!(json!({}));
    doc["person"]["name"] = json!("Jack");
    doc["school"] = json!(json!({}));
    doc["school"]["city"] = json!("NYC");

    let mut add_op = coll1.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut fields = coll1.get_fields();
    let mut schema_map = coll1.get_schema();

    assert_eq!(4 as usize, fields.size());
    assert_eq!(4 as usize, schema_map.size());

    // drop + re-add object field

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "person", "drop": true},
            {"name": "person", "type": "object"}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    fields = coll1.get_fields();
    schema_map = coll1.get_schema();

    let mut res_op = search!(coll1, "jack", ["person.name"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());

    assert_eq!(4 as usize, fields.size());
    assert_eq!(4 as usize, schema_map.size());

    // drop + re-add school

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "school.city", "drop": true},
            {"name": "school.city", "type": "string"}
        ]
    }"#,
    );

    alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    fields = coll1.get_fields();
    schema_map = coll1.get_schema();

    assert_eq!(4 as usize, fields.size());
    assert_eq!(4 as usize, schema_map.size());
}

#[test]
fn UpdateAfterNestedNullValue() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "lines", "optional": false, "type": "object[]"},
            {"name": "lines.name", "optional": true, "type": "string[]"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = parse(
        r#"
        {"id": "1", "lines": [{"name": null}]}
     "#,
    );

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "1", DIRTY_VALUES::DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    // add new field

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "title", "type": "string", "optional": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());
}

#[test]
fn AlterShouldBeAbleToHandleFieldValueCoercion() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "product", "optional": false, "type": "object"},
            {"name": "product.price", "type": "int64"},
            {"name": "title", "type": "string"},
            {"name": "description", "type": "string"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = parse(
        r#"
        {"id": "0", "product": {"price": 56.45}, "title": "Title 1", "description": "Description 1"}
     "#,
    );

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", DIRTY_VALUES::COERCE_OR_REJECT);
    assert!(add_op.ok(), "{}", add_op.error());

    // drop a field

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "description", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());
}

#[test]
fn AlterValidationShouldNotRejectBadValues() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "info", "type": "object"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(schema.clone()).get();

    let mut doc = parse(
        r#"
        {"info": {"year": 1999}}
     "#,
    );

    let mut add_op = coll1.add_with(doc.dump(), CREATE, "0", DIRTY_VALUES::COERCE_OR_DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    doc = parse(
        r#"
        {"info": {"year": "2001"}, "description": "test"}
     "#,
    );

    add_op = coll1.add_with(doc.dump(), CREATE, "1", DIRTY_VALUES::COERCE_OR_DROP);
    assert!(add_op.ok(), "{}", add_op.error());

    // add a new field

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "description", "type": "string", "optional": true}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    let mut res_op = search!(coll1, "test", ["description"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(1, res_op.get()["found"].i());
}

#[test]
fn GeoFieldSchemaAddition() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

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
    doc["title"] = json!("Title 1");
    doc["location"] = json!(json!([22.847641, 89.5405279]));

    coll1.add(doc.dump());
    doc["title"] = json!("Title 2");
    doc["location"] = json!(json!([22.8951791, 89.5125549]));
    coll1.add(doc.dump());

    // add location field

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "location", "type": "geopoint"}
        ]
    }"#,
    );

    let mut alter_op = coll1.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    // try searching on new fields
    let mut res_op = search!(
        coll1,
        "*",
        EMPTY,
        "location:(22.848641, 89.5406279, 50 km)",
        EMPTY,
        EMPTY,
        [0],
        3,
        1,
        FREQUENCY,
        [true]
    );
    assert!(res_op.ok(), "{}", res_op.error());
    assert_eq!(2, res_op.get()["found"].i());
}

#[test]
fn NestedFieldDrop() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
                "name": "docs",
                "enable_nested_fields": true,
                "fields": [
                    {"name": "shops", "type": "object[]", "index": true, "optional": true},
                    {"name": "shops.is_available", "type": "bool[]", "index": true, "optional": true}
                ]
            }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    cxx_at(&mut doc["shops"], 0)["is_available"] = json!(false);
    coll.add(doc.dump());

    let mut schema_change = parse(
        r#"{
        "fields": [
            {"name": "shops.is_available", "drop": true}
        ]
    }"#,
    );

    let mut schema_change_op = coll.alter(&mut schema_change);
    assert!(schema_change_op.ok(), "{}", schema_change_op.error());

    let mut actual_schema = coll.get_schema();
    assert_eq!(1 as usize, actual_schema.size());
    assert_eq!(1, actual_schema.count("shops"));

    // add the field back

    schema_change = parse(
        r#"{
        "fields": [
            {"name": "shops.is_available", "type": "bool[]", "index": true, "optional": true}
        ]
    }"#,
    );

    schema_change_op = coll.alter(&mut schema_change);
    assert!(schema_change_op.ok(), "{}", schema_change_op.error());
    actual_schema = coll.get_schema();
    assert_eq!(2 as usize, actual_schema.size());
    assert_eq!(1, actual_schema.count("shops"));
    assert_eq!(1, actual_schema.count("shops.is_available"));
}

#[test]
fn NestedFieldReIndex() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
                "name": "docs",
                "enable_nested_fields": true,
                "fields": [
                    {"name": "shops", "type": "object[]"},
                    {"name": "shops.is_available", "type": "bool[]"}
                ]
            }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    cxx_at(&mut doc["shops"], 0)["is_available"] = json!(false);
    coll.add(doc.dump());

    let mut schema_change = parse(
        r#"{
        "fields": [
            {"name": "shops.is_available", "drop": true},
            {"name": "shops.is_available", "type": "bool[]", "facet": true}
        ]
    }"#,
    );

    let mut schema_change_op = coll.alter(&mut schema_change);
    assert!(schema_change_op.ok(), "{}", schema_change_op.error());

    let mut actual_schema = coll.get_schema();
    assert_eq!(2 as usize, actual_schema.size());
    assert!(actual_schema["shops.is_available"].facet);
}

#[test]
fn UpdateSchemaWithNewEmbeddingField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
                "name": "objects",
                "fields": [
                {"name": "names", "type": "string[]"}
                ]
            }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut update_schema = parse(
        r#"{
                "fields": [
                {"name": "embedding", "type":"float[]", "embed":{"from": ["names"], "model_config": {"model_name": "ts/e5-small"}}}
                ]
            }"#,
    );

    let mut res = coll.alter(&mut update_schema);

    assert!(res.ok(), "{}", res.error());
    assert_eq!(1 as usize, coll.get_embedding_fields().size());

    let mut search_schema = coll.get_schema();

    let mut embedding_field_it = search_schema.find("embedding");
    assert!(embedding_field_it != coll.get_schema().end());
    assert_eq!("embedding", embedding_field_it.value().name);
    assert_eq!("float[]", embedding_field_it.value().type_);
    assert_eq!(384, embedding_field_it.value().num_dim);

    let mut doc = json!({});
    doc["names"] = json!(json!(["hello", "world"]));
    let mut add_op = coll.add(doc.dump());

    assert!(add_op.ok(), "{}", add_op.error());
    let mut added_doc = add_op.get();

    assert_eq!(384 as usize, added_doc["embedding"].fv().size());
}

#[test]
fn DropFieldUsedForEmbedding() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
            "name": "objects",
            "fields": [
                {"name": "title", "type": "string"},
                {"name": "names", "type": "string[]"},
                {"name": "category", "type":"string"},
                {"name": "embedding", "type":"float[]", "embed":{"from": ["names","category"],
                    "model_config": {"model_name": "ts/e5-small"}}},
                {"name": "embedding2", "type":"float[]", "embed":{"from": ["names"],
                                    "model_config": {"model_name": "ts/e5-small"}}}
            ]
        }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut embedding_fields = coll.get_embedding_fields();
    assert_eq!(2 as usize, embedding_fields.size());
    assert_eq!(2 as usize, embedding_fields["embedding"].embed[fields::from].sv().size());
    assert_eq!(1 as usize, embedding_fields["embedding2"].embed[fields::from].sv().size());

    let mut coll_schema = coll.get_schema();
    assert_eq!(5 as usize, coll_schema.size());

    let mut the_fields = coll.get_fields();
    assert_eq!(5 as usize, the_fields.size());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "names", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    embedding_fields = coll.get_embedding_fields();
    assert_eq!(1 as usize, embedding_fields.size());
    assert_eq!(1 as usize, embedding_fields["embedding"].embed[fields::from].sv().size());
    assert_eq!("category", embedding_fields["embedding"].embed[fields::from].sv()[0]);

    schema_changes = parse(
        r#"{
        "fields": [
            {"name": "category", "drop": true}
        ]
    }"#,
    );

    alter_op = coll.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    embedding_fields = coll.get_embedding_fields();
    assert_eq!(0 as usize, embedding_fields.size());
    assert_eq!(0 as usize, coll._get_index()._get_vector_index().size());

    // only title remains

    coll_schema = coll.get_schema();
    assert_eq!(1 as usize, coll_schema.size());
    assert_eq!("title", coll_schema["title"].name);

    the_fields = coll.get_fields();
    assert_eq!(1 as usize, the_fields.size());
    assert_eq!("title", the_fields[0].name);
}

#[test]
fn EmbeddingFieldsMapTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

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

    let mut embedding_fields_map = coll.get_embedding_fields();
    assert_eq!(1 as usize, embedding_fields_map.size());
    let mut embedding_field_it = embedding_fields_map.find("embedding");
    assert!(embedding_field_it != embedding_fields_map.end());
    assert_eq!("embedding", embedding_field_it.value().name);
    assert_eq!(1 as usize, embedding_field_it.value().embed[fields::from].sv().size());
    assert_eq!("name", embedding_field_it.value().embed[fields::from].sv()[0]);

    // drop the embedding field
    let mut schema_without_embedding = parse(
        r#"{
                            "fields": [
                            {"name": "embedding", "drop": true}
                            ]
                        }"#,
    );
    let mut update_op = coll.alter(&mut schema_without_embedding);

    assert!(update_op.ok(), "{}", update_op.error());

    embedding_fields_map = coll.get_embedding_fields();
    assert_eq!(0 as usize, embedding_fields_map.size());
}

#[test]
fn DropAndReindexEmbeddingField() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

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

    let mut create_op = env.create_collection_json(schema.clone());
    assert!(create_op.ok(), "{}", create_op.error());
    let mut coll = create_op.get();

    // drop the embedding field and reindex
    let mut alter_schema = parse(
        r#"{
        "fields": [
        {"name": "embedding", "drop": true},
        {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/e5-small"}}}
        ]
    }"#,
    );

    let mut update_op = coll.alter(&mut alter_schema);
    assert!(update_op.ok(), "{}", update_op.error());

    let mut embedding_fields_map = coll.get_embedding_fields();

    assert_eq!(1 as usize, embedding_fields_map.size());

    // try adding a document
    let mut doc = json!({});
    doc["name"] = json!("hello");
    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());
    let mut added_doc = add_op.get();
    assert_eq!(384 as usize, added_doc["embedding"].fv().size());

    // alter with bad schema
    alter_schema = parse(
        r#"{
        "fields": [
        {"name": "embedding", "drop": true},
        {"name": "embedding", "type":"float[]", "embed":{"from": ["namez"], "model_config": {"model_name": "ts/e5-small"}}}
        ]
    }"#,
    );

    update_op = coll.alter(&mut alter_schema);
    assert!(!update_op.ok());
    assert_eq!(
        "Property `embed.from` can only refer to string, string array or image (for supported models) fields.",
        update_op.error()
    );

    // alter with bad model name
    alter_schema = parse(
        r#"{
        "fields": [
        {"name": "embedding", "drop": true},
        {"name": "embedding", "type":"float[]", "embed":{"from": ["name"], "model_config": {"model_name": "ts/x5-small"}}}
        ]
    }"#,
    );

    update_op = coll.alter(&mut alter_schema);
    assert!(!update_op.ok());
    assert_eq!("Model not found", update_op.error());

    // should still be able to add doc after aborted alter
    add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());
    added_doc = add_op.get();
    assert_eq!(384 as usize, added_doc["embedding"].fv().size());
}

#[test]
fn EmbeddingFieldAlterDropTest() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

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

    let mut vec_index = coll._get_index()._get_vector_index();
    assert_eq!(1 as usize, vec_index.size());
    assert_eq!(1, vec_index.count("embedding"));

    let mut schema_change = parse(
        r#"{
                "fields": [
                {"name": "embedding", "drop": true}
                ]
            }"#,
    );

    let mut schema_change_op = coll.alter(&mut schema_change);

    assert!(schema_change_op.ok(), "{}", schema_change_op.error());
    vec_index = coll._get_index()._get_vector_index();
    assert_eq!(0 as usize, vec_index.size());
    assert_eq!(0, vec_index.count("embedding"));
}

#[test]
fn EmbeddingFieldAlterUpdateOldDocs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
            "name": "objects",
            "fields": [
                {"name": "title", "type": "string"},
                {"name": "nested", "type": "object"}
            ],
            "enable_nested_fields": true
        }"#,
    );

    env.set_model_dir(test_models_dir());

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["title"] = json!("hello");
    doc["nested"] = json!(json!({}));
    doc["nested"]["hello"] = json!("world");

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut schema_change = parse(
        r#"{
            "fields": [
                {"name": "embedding", "type":"float[]", "embed":{"from": ["title"], "model_config": {"model_name": "ts/e5-small"}}}
            ]
        }"#,
    );

    let mut schema_change_op = coll.alter(&mut schema_change);
    assert!(schema_change_op.ok(), "{}", schema_change_op.error());

    let mut search_res = search!(coll, "*", EMPTY, "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5);

    assert_eq!(1, search_res.get()["found"].i());
    assert_eq!(384 as usize, search_res.get()["hits"][0]["document"]["embedding"].fv().size());
    assert_eq!(1 as usize, search_res.get()["hits"][0]["document"]["nested"].size());
    assert_eq!(0, search_res.get()["hits"][0]["document"].count(".flat"));
    assert_eq!(0, search_res.get()["hits"][0]["document"].count("nested.hello"));
}

#[test]
fn AlterAddSameFieldTwice() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
            "name": "objects",
            "fields": [
                {"name": "title", "type": "string"}
            ]
        }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut schema_change = parse(
        r#"{
            "fields": [
                {"name": "title", "drop": true},
                {"name": "title", "type": "string", "facet": true},
                {"name": "title", "type": "string", "index": true}
            ]
        }"#,
    );
    let mut schema_change_op = coll.alter(&mut schema_change);
    assert!(!schema_change_op.ok());
    assert_eq!("There can be only one field named `title`.", schema_change_op.error());

    schema_change = parse(
        r#"{
            "fields": [
                {"name": "title", "drop": true},
                {"name": "title", "type": "string", "facet": true}
            ]
        }"#,
    );
    schema_change_op = coll.alter(&mut schema_change);
    assert!(schema_change_op.ok(), "{}", schema_change_op.error());
}

#[test]
fn AlterUnsortableFieldWithSortEnabled() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
            "name": "objects",
            "fields": [
                {"name": "title", "type": "string"}
            ]
        }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut schema_change = parse(
        r#"{
            "fields": [
                {"name": "test", "type": "auto", "sort": true}
            ]
        }"#,
    );
    let mut schema_change_op = coll.alter(&mut schema_change);
    assert!(!schema_change_op.ok());
    assert_eq!("The type `auto` is not sortable.", schema_change_op.error());

    // Get fields to verify no update happened
    let mut fields = coll.get_fields();
    assert_eq!(1 as usize, fields.size());
    assert_eq!("title", fields[0].name);
    assert_eq!("string", fields[0].type_);
}

#[test]
fn DropObjectFieldWithSimilarPrefix() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // dropping an object field like "attributes" only removes nested children
    // (like "attributes.filter") and NOT top-level fields with similar prefix (like "attributes_filter")
    let mut schema = parse(
        r#"{
        "name": "companies",
        "enable_nested_fields": true,
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "attributes", "type": "object"},
            {"name": "attributes.filter", "type": "int64"},
            {"name": "attributes.nested_string", "type": "string"},
            {"name": "attributes_filter", "type": "int64"},
            {"name": "attributes_nested_string", "type": "string"}
        ]
    }"#,
    );

    let mut coll = env.create_collection_json(schema.clone()).get();
    // `coll != nullptr`: `get()` above fails on a failed create.

    let mut fields = coll.get_fields();
    let mut schema_map = coll.get_schema();

    assert_eq!(6 as usize, fields.size());
    assert_eq!(6 as usize, schema_map.size());
    assert_eq!(1 as usize, coll.get_nested_fields().size());

    assert_eq!(1, schema_map.count("title"));
    assert_eq!(1, schema_map.count("attributes"));

    assert_eq!(1, schema_map.count("attributes.filter"));
    assert_eq!(1, schema_map.count("attributes.nested_string"));
    assert_eq!(1, schema_map.count("attributes_filter"));
    assert_eq!(1, schema_map.count("attributes_nested_string"));

    let mut doc = json!({});
    doc["title"] = json!("Test Company");
    doc["attributes"] = json!(json!({}));
    doc["attributes"]["filter"] = json!(100);
    doc["attributes"]["nested_string"] = json!("gianno");
    doc["attributes_filter"] = json!(100);
    doc["attributes_nested_string"] = json!("gianno");

    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut schema_changes = parse(
        r#"{
        "fields": [
            {"name": "attributes", "drop": true}
        ]
    }"#,
    );

    let mut alter_op = coll.alter(&mut schema_changes);
    assert!(alter_op.ok(), "{}", alter_op.error());

    fields = coll.get_fields();
    schema_map = coll.get_schema();

    // 3 fields left: title, attributes_filter, attributes_nested_string
    assert_eq!(3 as usize, fields.size());
    assert_eq!(3 as usize, schema_map.size());
    assert_eq!(0 as usize, coll.get_nested_fields().size());

    assert_eq!(0, schema_map.count("attributes"));
    assert_eq!(0, schema_map.count("attributes.filter"));
    assert_eq!(0, schema_map.count("attributes.nested_string"));

    assert_eq!(1, schema_map.count("title"));
    assert_eq!(1, schema_map.count("attributes_filter"));
    assert_eq!(1, schema_map.count("attributes_nested_string"));
}
