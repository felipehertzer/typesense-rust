//! v31 `test/collection_synonyms_test.cpp`, ported (see `src/lib.rs`).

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

/// `CollectionSynonymsTest::setupCollection`: the set `index`, then `coll_mul_fields` (title, starring, cast,
/// points) linked to it, with `test/multi_field_documents.jsonl`.
fn setup(env: &Env) -> Coll<'_> {
    let manager = env.synonym_manager();
    manager.add_synonym_index("index", env.synonym_index("index"));
    let fields = vec![
        field!("title", field_types::STRING, false),
        field!("starring", field_types::STRING, true),
        field!("cast", field_types::STRING_ARRAY, true),
        field!("points", field_types::INT32, false),
    ];
    let coll_mul_fields = env.create_collection("coll_mul_fields", 4, &fields, "points").get();
    coll_mul_fields.set_synonym_sets(strs(&["index"]));
    for line in fixture_lines("test/multi_field_documents.jsonl") {
        coll_mul_fields.add(&line);
    }
    coll_mul_fields
}
#[test]
fn SynonymParsingFromJson() {
    let env = Env::new();
    let syn_json = json!({"id": "syn-1", "root": "Ocean", "synonyms": ["Sea"]});
    let mut synonym = synonym_t::default();
    let mut syn_op = synonym_t::parse(&syn_json, &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());
    assert_eq!("syn-1", synonym.id);
    assert_eq!("ocean", synonym.root[0]);
    assert_eq!("sea", synonym.synonyms[0][0]);

    // should accept without root
    syn_op = synonym_t::parse(&json!({"id": "syn-1", "synonyms": ["Sea", "ocean"]}), &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());

    // should preserve symbols
    let syn_plus_json =
        json!({"id": "syn-plus", "root": "+", "synonyms": ["plus", "#"], "symbols_to_index": ["+", "#"]});
    let mut synonym_plus = synonym_t::default();
    syn_op = synonym_t::parse(&syn_plus_json, &mut synonym_plus);
    assert!(syn_op.ok(), "{}", syn_op.error());
    assert_eq!("syn-plus", synonym_plus.id);
    assert_eq!("+", synonym_plus.root[0]);
    assert_eq!("plus", synonym_plus.synonyms[0][0]);
    assert_eq!("#", synonym_plus.synonyms[1][0]);
    let view_json = synonym_plus.to_view_json();
    assert_eq!(2, view_json["symbols_to_index"].size());
    assert_eq!("+", view_json["symbols_to_index"][0].s());
    assert_eq!("#", view_json["symbols_to_index"][1].s());

    // when `id` is not given
    syn_op = synonym_t::parse(&json!({"root": "Ocean", "synonyms": ["Sea"]}), &mut synonym);
    assert!(!syn_op.ok());
    assert_eq!("Missing `id` field.", syn_op.error());

    // synonyms missing
    syn_op = synonym_t::parse(&json!({"id": "syn-1", "root": "Ocean"}), &mut synonym);
    assert!(!syn_op.ok());
    assert_eq!("Could not find an array of `synonyms`", syn_op.error());

    // synonyms bad type
    syn_op = synonym_t::parse(&json!({"id": "syn-1", "root": "Ocean", "synonyms": [["Sea", 1]]}), &mut synonym);
    assert!(!syn_op.ok());
    assert_eq!("Could not find a valid string array of `synonyms`", syn_op.error());
    syn_op = synonym_t::parse(&json!({"id": "syn-1", "root": "Ocean", "synonyms": []}), &mut synonym);
    assert!(!syn_op.ok());
    assert_eq!("Could not find an array of `synonyms`", syn_op.error());

    // empty string in synonym list
    syn_op = synonym_t::parse(&json!({"id": "syn-1", "root": "Ocean", "synonyms": [["Foo", ""]]}), &mut synonym);
    assert!(!syn_op.ok());
    assert_eq!("Could not find a valid string array of `synonyms`", syn_op.error());

    // root bad type
    syn_op = synonym_t::parse(&json!({"id": "syn-1", "root": 120, "synonyms": ["Sea"]}), &mut synonym);
    assert!(!syn_op.ok());
    assert_eq!("Key `root` should be a string.", syn_op.error());

    // bad symbols to index
    syn_op = synonym_t::parse(
        &json!({"id": "syn-1", "root": "Ocean", "synonyms": ["Sea"], "symbols_to_index": []}),
        &mut synonym,
    );
    assert!(!syn_op.ok());
    assert_eq!("Synonym `symbols_to_index` should be an array of strings.", syn_op.error());
    syn_op = synonym_t::parse(
        &json!({"id": "syn-1", "root": "Ocean", "synonyms": ["Sea"], "symbols_to_index": ["%^"]}),
        &mut synonym,
    );
    assert!(!syn_op.ok());
    assert_eq!("Synonym `symbols_to_index` should be an array of single character symbols.", syn_op.error());
}

#[test]
fn SynonymReductionOneWay() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut results: Vec<Vec<String>> = vec![];

    let mut synonym1 = parse(
        r#"{
        "id": "nyc-expansion",
        "root": "nyc",
        "synonyms": ["new york"]
    }"#,
    );

    let mut add_op = manager.upsert_synonym_item("index", synonym1);
    assert!(add_op.ok(), "{}", add_op.error());

    results.clear();
    coll_mul_fields.synonym_reduction(["red", "nyc", "tshirt"], "", &mut results);

    assert_eq!(1 as usize, results.size());
    assert_eq!(4 as usize, results[0].size());

    let mut red_new_york_tshirts: Vec<String> = strs(&["red", "new", "york", "tshirt"]);
    for i in 0..red_new_york_tshirts.size() {
        assert_eq!(red_new_york_tshirts[i], results[0][i]);
    }

    // when no synonyms exist, reduction should return nothing

    results.clear();
    coll_mul_fields.synonym_reduction(["foo", "bar", "baz"], "", &mut results);
    assert_eq!(0 as usize, results.size());

    // compression and also ensure that it does not revert back to expansion rule

    results.clear();
    let mut synonym2 = parse(
        r#"{
        "id": "new-york-compression",
        "root": "new york",
        "synonyms": ["nyc"]
    }"#,
    );
    manager.upsert_synonym_item("index", synonym2);

    coll_mul_fields.synonym_reduction(["red", "new", "york", "tshirt"], "", &mut results);

    assert_eq!(1 as usize, results.size());
    assert_eq!(3 as usize, results[0].size());

    let mut red_nyc_tshirts: Vec<String> = strs(&["red", "nyc", "tshirt"]);
    for i in 0..red_nyc_tshirts.size() {
        assert_eq!(red_nyc_tshirts[i], results[0][i]);
    }

    // replace two synonyms with the same length
    results.clear();
    let mut synonym3 = parse(
        r#"{
        "id": "t-shirt-compression",
        "root": "t shirt",
        "synonyms": ["tshirt"]
    }"#,
    );
    manager.upsert_synonym_item("index", synonym3);

    coll_mul_fields.synonym_reduction(["new", "york", "t", "shirt"], "", &mut results);

    assert_eq!(3 as usize, results.size());
    assert_eq!(3 as usize, results[0].size());
    assert_eq!(3 as usize, results[1].size());
    assert_eq!(2 as usize, results[2].size());

    assert_eq!("new", results[0][0]);
    assert_eq!("york", results[0][1]);
    assert_eq!("tshirt", results[0][2]);

    assert_eq!("nyc", results[1][0]);
    assert_eq!("t", results[1][1]);
    assert_eq!("shirt", results[1][2]);

    assert_eq!("nyc", results[2][0]);
    assert_eq!("tshirt", results[2][1]);

    // replace two synonyms with different lengths
    results.clear();
    let mut synonym4 = parse(
        r#"{
        "id": "red-crimson",
        "root": "red",
        "synonyms": ["crimson"]
    }"#,
    );
    manager.upsert_synonym_item("index", synonym4);

    coll_mul_fields.synonym_reduction(["red", "new", "york", "cap"], "", &mut results);

    assert_eq!(3 as usize, results.size());

    assert_eq!(4 as usize, results[0].size());
    assert_eq!(3 as usize, results[1].size());
    assert_eq!(3 as usize, results[2].size());

    assert_eq!("crimson", results[0][0]);
    assert_eq!("new", results[0][1]);
    assert_eq!("york", results[0][2]);
    assert_eq!("cap", results[0][3]);

    assert_eq!("crimson", results[1][0]);
    assert_eq!("nyc", results[1][1]);
    assert_eq!("cap", results[1][2]);

    assert_eq!("red", results[2][0]);
    assert_eq!("nyc", results[2][1]);
    assert_eq!("cap", results[2][2]);
}

#[test]
fn SynonymReductionMultiWay() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut synonym1 = parse(
        r#"{
        "id": "ipod-synonyms",
        "synonyms": ["ipod", "i pod", "pod"]
    }"#,
    );

    let mut op = manager.upsert_synonym_item("index", synonym1);

    let mut results: Vec<Vec<String>> = vec![];
    coll_mul_fields.synonym_reduction(["ipod"], "", &mut results);

    assert_eq!(2 as usize, results.size());
    assert_eq!(2 as usize, results[0].size());
    assert_eq!(1 as usize, results[1].size());

    let mut i_pod: Vec<String> = strs(&["i", "pod"]);
    for i in 0..i_pod.size() {
        assert_eq!(i_pod[i], results[0][i]);
    }

    assert_eq!("pod", results[1][0]);

    let mut synonym2 = parse(
        r#"{
        "id": "car-synonyms",
        "synonyms": ["car", "automobile", "vehicle"]
    }"#,
    );

    op = manager.upsert_synonym_item("index", synonym2);
    assert!(op.ok(), "{}", op.error());
    results.clear();

    coll_mul_fields.synonym_reduction(["car"], "", &mut results);

    assert_eq!(2 as usize, results.size());
    assert_eq!(1 as usize, results[0].size());
    assert_eq!(1 as usize, results[1].size());

    assert_eq!("automobile", results[0][0]);
    assert_eq!("vehicle", results[1][0]);

    results.clear();

    coll_mul_fields.synonym_reduction(["automobile"], "", &mut results);
    assert_eq!(2 as usize, results.size());

    assert_eq!(1 as usize, results[0].size());
    assert_eq!(1 as usize, results[1].size());

    let mut synonym3 = parse(
        r#"{
        "id": "card-synonyms-3",
        "synonyms": ["credit card", "payment card", "cc"]
    }"#,
    );
    op = manager.upsert_synonym_item("index", synonym3);
    assert!(op.ok(), "{}", op.error());

    results.clear();
    coll_mul_fields.synonym_reduction(["credit", "card"], "", &mut results);
    assert_eq!(2 as usize, results.size());
    assert_eq!(1 as usize, results[0].size());
    assert_eq!(2 as usize, results[1].size());

    assert_eq!("cc", results[0][0]);
    assert_eq!("payment", results[1][0]);
    assert_eq!("card", results[1][1]);

    results.clear();
    coll_mul_fields.synonym_reduction(["payment", "card"], "", &mut results);

    assert_eq!(2 as usize, results.size());
    assert_eq!(1 as usize, results[0].size());
    assert_eq!(2 as usize, results[1].size());

    assert_eq!("cc", results[0][0]);
    assert_eq!("credit", results[1][0]);
    assert_eq!("card", results[1][1]);
}

#[test]
fn SynonymBelongingToMultipleSets() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut synonym1 = parse(
        r#"{
        "id": "iphone-synonyms",
        "synonyms": ["i phone", "smart phone"]
    }"#,
    );

    let mut synonym2 = parse(
        r#"{
        "id": "samsung-synonyms",
        "synonyms": ["smart phone", "galaxy phone", "samsung phone"]
    }"#,
    );

    manager.upsert_synonym_item("index", synonym1);
    manager.upsert_synonym_item("index", synonym2);

    let mut results: Vec<Vec<String>> = vec![];
    coll_mul_fields.synonym_reduction(["smart", "phone"], "", &mut results);

    assert_eq!(3 as usize, results.size());
    assert_eq!(2 as usize, results[0].size());
    assert_eq!(2 as usize, results[1].size());
    assert_eq!(2 as usize, results[2].size());

    assert_eq!("galaxy", results[0][0]);
    assert_eq!("phone", results[0][1]);

    assert_eq!("i", results[1][0]);
    assert_eq!("phone", results[1][1]);

    assert_eq!("samsung", results[2][0]);
    assert_eq!("phone", results[2][1]);
}

#[test]
fn OneWaySynonym() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut syn_json = json!({"id": "syn-1", "root": "Ocean", "synonyms": ["Sea"]});

    let mut synonym = synonym_t::default();
    let mut syn_op = synonym_t::parse(&syn_json, &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());

    // without synonym

    let mut res = search!(coll_mul_fields, "ocean", ["title"], "", EMPTY, EMPTY, [0], 10).get();
    assert_eq!(0 as usize, res["hits"].size());
    assert_eq!(0, res["found"].i());

    // add synonym and redo search
    assert!(manager.upsert_synonym_item("index", synonym.to_view_json()).ok());

    res = search!(coll_mul_fields, "ocean", ["title"], "", EMPTY, EMPTY, [0], 10).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(1, res["found"].i());
}

#[test]
fn SynonymQueryVariantWithDropTokens() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("category", field_types::STRING_ARRAY, false),
        field!("location", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut syn_json = json!({"id": "syn-1", "root": "us", "synonyms": ["united states"]});

    let mut synonym = synonym_t::default();
    let mut syn_op = synonym_t::parse(&syn_json, &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());
    manager.upsert_synonym_item("index", synonym.to_view_json());

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["category"].push_back("sneakers");
    doc1["category"].push_back("jewellery");
    doc1["location"] = json!("united states");
    doc1["points"] = json!(10);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["category"].push_back("gloves");
    doc2["category"].push_back("wallets");
    doc2["location"] = json!("united states");
    doc2["points"] = json!(20);

    let mut doc3 = json!({});
    doc3["id"] = json!("2");
    doc3["category"].push_back("sneakers");
    doc3["category"].push_back("jewellery");
    doc3["location"] = json!("england");
    doc3["points"] = json!(30);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());
    assert!(coll1.add(doc3.dump()).ok());

    let mut res =
        search!(coll1, "us sneakers", ["category", "location"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10)
            .get();
    assert_eq!(3 as usize, res["hits"].size());

    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());
    assert_eq!("2", res["hits"][2]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SynonymsTextMatchSameAsRootQuery() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("title", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut syn_json = json!({"id": "syn-1", "root": "ceo", "synonyms": ["chief executive officer"]});

    let mut synonym = synonym_t::default();
    let mut syn_op = synonym_t::parse(&syn_json, &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());
    manager.upsert_synonym_item("index", synonym.to_view_json());

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["name"] = json!("Dan Fisher");
    doc1["title"] = json!("Chief Executive Officer");
    doc1["points"] = json!(10);

    let mut doc2 = json!({});
    doc2["id"] = json!("1");
    doc2["name"] = json!("Jack Sparrow");
    doc2["title"] = json!("CEO");
    doc2["points"] = json!(20);

    assert!(coll1.add(doc1.dump()).ok());
    assert!(coll1.add(doc2.dump()).ok());

    let mut res = search!(coll1, "ceo", ["name", "title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(2 as usize, res["hits"].size());

    assert_eq!("1", res["hits"][0]["document"]["id"].s());
    assert_eq!("0", res["hits"][1]["document"]["id"].s());
    assert_eq!(res["hits"][1]["text_match"].i(), res["hits"][0]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn MultiWaySynonym() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut syn_json = json!({"id": "syn-1", "synonyms": ["Home Land", "Homeland", "homǝland"]});

    let mut synonym = synonym_t::default();
    let mut syn_op = synonym_t::parse(&syn_json, &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());

    // without synonym

    let mut res = search!(coll_mul_fields, "homǝland", ["title"], "", EMPTY, EMPTY, [0], 10).get();
    assert_eq!(0 as usize, res["hits"].size());
    assert_eq!(0, res["found"].i());

    manager.upsert_synonym_item("index", synonym.to_view_json());

    res = search!(coll_mul_fields, "homǝland", ["title"], "", EMPTY, EMPTY, [0], 10).get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(1, res["found"].i());
    assert_eq!("<mark>Homeland</mark> Security", res["hits"][0]["highlights"][0]["snippet"].s());

    let mut syn_json2 = json!({"id": "syn-2", "synonyms": ["Samuel L. Jackson", "Sam Jackson", "Leroy"]});

    res = search!(
        coll_mul_fields,
        "samuel leroy jackson",
        ["starring"],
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
    assert_eq!(0 as usize, res["hits"].size());

    manager.upsert_synonym_item("index", syn_json2);

    res = search!(coll_mul_fields, "samuel leroy jackson", ["starring"], "", EMPTY, EMPTY, [0], 10).get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(2, res["found"].i());
    assert_eq!(
        "<mark>Samuel</mark> <mark>L</mark>. <mark>Jackson</mark>",
        res["hits"][0]["highlights"][0]["snippet"].s()
    );
    assert_eq!(
        "<mark>Samuel</mark> <mark>L</mark>. <mark>Jackson</mark>",
        res["hits"][1]["highlights"][0]["snippet"].s()
    );

    // for now we don't support synonyms on ANY prefix

    res = search!(coll_mul_fields, "ler", ["starring"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();
    assert_eq!(0 as usize, res["hits"].size());
    assert_eq!(0, res["found"].i());
}

#[test]
fn ExactMatchRankedSameAsSynonymMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Laughing out Loud", "Description 1", "100"]),
        strs(&["Stop Laughing", "Description 2", "120"]),
        strs(&["LOL sure", "Laughing out loud sure", "200"]),
        strs(&["Really ROFL now", "Description 3", "250"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["description"] = json!(records[i][1]);
        doc["points"] = json!((records[i][2]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut syn_json = json!({"id": "syn-1", "synonyms": ["Lol", "ROFL", "laughing"]});

    let mut synonym = synonym_t::default();
    let mut syn_op = synonym_t::parse(&syn_json, &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());

    manager.upsert_synonym_item("index", synonym.to_view_json());

    let mut res = search!(coll1, "laughing", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();

    assert_eq!(4 as usize, res["hits"].size());
    assert_eq!(4, res["found"].i());

    assert_eq!("3", res["hits"][0]["document"]["id"].s());
    assert_eq!("2", res["hits"][1]["document"]["id"].s());
    assert_eq!("1", res["hits"][2]["document"]["id"].s());
    assert_eq!("0", res["hits"][3]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn ExactMatchVsSynonymMatchCrossFields() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Head of Marketing", "The Chief Marketing Officer", "100"]),
        strs(&["VP of Sales", "Preparing marketing and sales materials.", "120"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["description"] = json!(records[i][1]);
        doc["points"] = json!((records[i][2]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut syn_json = json!({"id": "syn-1", "synonyms": ["cmo", "Chief Marketing Officer", "VP of Marketing"]});

    let mut synonym = synonym_t::default();
    let mut syn_op = synonym_t::parse(&syn_json, &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());

    manager.upsert_synonym_item("index", synonym.to_view_json());

    let mut res =
        search!(coll1, "cmo", ["title", "description"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(2, res["found"].i());

    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SynonymFieldOrdering() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    // Synonym match on a field earlier in the fields list should rank above exact match of another field

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> = vec![
        strs(&["LOL really", "Description 1", "50"]),
        strs(&["Never stop", "Description 2", "120"]),
        strs(&["Yes and no", "Laughing out loud sure", "100"]),
        strs(&["And so on", "Description 3", "250"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["description"] = json!(records[i][1]);
        doc["points"] = json!((records[i][2]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut syn_json = json!({"id": "syn-1", "synonyms": ["Lol", "ROFL", "laughing"]});

    let mut synonym = synonym_t::default();
    let mut syn_op = synonym_t::parse(&syn_json, &mut synonym);
    assert!(syn_op.ok(), "{}", syn_op.error());

    manager.upsert_synonym_item("index", synonym.to_view_json());

    let mut res =
        search!(coll1, "laughing", ["title", "description"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();

    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(2, res["found"].i());

    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("2", res["hits"][1]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn DeleteAndUpsertDuplicationOfSynonms() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    manager.upsert_synonym_item("index", parse(r#"{"id": "ipod-synonyms", "synonyms": ["i pod", "Apple Phone"]}"#));
    manager.upsert_synonym_item(
        "index",
        parse(r#"{"id": "case-synonyms", "root": "Cases", "synonyms": ["phone cover", "mobile protector"]}"#),
    );
    manager.upsert_synonym_item(
        "index",
        parse(r#"{"id": "samsung-synonyms", "root": "s3", "synonyms": ["s3 phone", "samsung"]}"#),
    );

    let mut list_op = manager.list_synonym_items("index", 0, 0);
    assert!(list_op.ok(), "{}", list_op.error());
    assert_eq!(3 as usize, list_op.get().size());
    assert!(manager.delete_synonym_item("index", "ipod-synonyms").ok());
    assert!(manager.delete_synonym_item("index", "case-synonyms").ok());

    let mut res_op =
        search!(coll_mul_fields, "apple phone", ["starring"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());

    res_op = search!(coll_mul_fields, "cases", ["starring"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]);
    assert!(res_op.ok(), "{}", res_op.error());

    let mut list_op2 = manager.list_synonym_items("index", 0, 0);
    assert!(list_op2.ok(), "{}", list_op2.error());
    assert_eq!(1 as usize, list_op2.get().size());
    assert_eq!("samsung-synonyms", list_op2.get()[0]["id"]);

    let mut upsert_op = manager.upsert_synonym_item(
        "index",
        parse(
            r#"{"id": "samsung-synonyms", "root": "s3 smartphone",
                                                    "synonyms": ["s3 phone", "samsung"]}"#,
        ),
    );
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut list_op3 = manager.list_synonym_items("index", 0, 0);
    assert!(list_op3.ok(), "{}", list_op3.error());
    assert_eq!(1 as usize, list_op3.get().size());

    let mut get_item = manager.get_synonym_item("index", "samsung-synonyms");
    assert!(get_item.ok(), "{}", get_item.error());
    assert_eq!("s3 smartphone", get_item.get()["root"]);

    assert!(manager.delete_synonym_item("index", "samsung-synonyms").ok());

    let mut list_op4 = manager.list_synonym_items("index", 0, 0);
    assert!(list_op4.ok(), "{}", list_op4.error());
    assert_eq!(0 as usize, list_op4.get().size());
}

#[test]
fn UpsertAndSearch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
          {"name": "title", "type": "string", "locale": "da" },
          {"name": "points", "type": "int32" }
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut doc = json!({});
    doc["title"] = json!("Rose gold rosenblade, 500 stk");
    doc["points"] = json!(0);
    coll1.add(doc.dump());

    manager.upsert_synonym_item(
        "index",
        parse(
            r#"{"id":"abcde","locale":"da","root":"",
                           "synonyms":["rosegold","rosaguld","rosa guld","rose gold","roseguld","rose guld"]}"#,
        ),
    );

    let mut list_op = manager.list_synonym_items("index", 0, 0);
    assert!(list_op.ok(), "{}", list_op.error());
    assert_eq!(1 as usize, list_op.get().size());

    // try to upsert synonym with same ID
    let mut upsert_op = manager.upsert_synonym_item(
        "index",
        parse(
            r#"{"id":"abcde","locale":"da","root":"",
                           "synonyms":["rosegold","rosaguld","rosa guld","rose gold","roseguld","rose guld"]}"#,
        ),
    );
    assert!(upsert_op.ok(), "{}", upsert_op.error());
    let mut list_op2 = manager.list_synonym_items("index", 0, 0);
    assert!(list_op2.ok(), "{}", list_op2.error());
    assert_eq!(1 as usize, list_op2.get().size());

    // now try searching
    let mut res = search!(coll1, "rosa guld", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(1, res["found"].i());
}

#[test]
fn SynonymJsonSerialization() {
    let mut synonym1 = synonym_t::default();
    synonym1.id = "ipod-synonyms".to_string();
    synonym1.root = strs(&["apple", "ipod"]);
    synonym1.raw_root = "apple ipod".to_string();
    synonym1.raw_synonyms = strs(&["ipod", "i pod", "pod"]);
    synonym1.synonyms.push(strs(&["ipod"]));
    synonym1.synonyms.push(strs(&["i", "pod"]));
    synonym1.synonyms.push(strs(&["pod"]));

    let obj = synonym1.to_view_json();
    assert_eq!("ipod-synonyms", obj["id"].s());
    assert_eq!("apple ipod", obj["root"].s());
    assert_eq!(3, obj["synonyms"].size());
    assert_eq!("ipod", obj["synonyms"][0].s());
    assert_eq!("i pod", obj["synonyms"][1].s());
    assert_eq!("pod", obj["synonyms"][2].s());
}

#[test]
fn SynonymSingleTokenExactMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false),
        field!("description", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Smashed Lemon", "Description 1", "100"]),
        strs(&["Lulu Guinness", "Description 2", "100"]),
        strs(&["Lululemon", "Description 3", "100"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["description"] = json!(records[i][1]);
        doc["points"] = json!((records[i][2]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    manager.upsert_synonym_item("index", parse(r#"{"id": "syn-1", "root": "lulu lemon", "synonyms": ["lululemon"]}"#));

    let mut res = search!(coll1, "lulu lemon", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();

    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(1, res["found"].i());

    assert_eq!("2", res["hits"][0]["document"]["id"].s());

    env.drop_collection("coll1");
}

#[test]
fn SynonymExpansionAndCompressionRanking() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Smashed Lemon", "100"]), strs(&["Lulu Lemon", "100"]), strs(&["Lululemon", "200"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!((records[i][1]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    manager.upsert_synonym_item("index", parse(r#"{"id": "syn-1", "root": "lululemon", "synonyms": ["lulu lemon"]}"#));

    let mut res = search!(coll1, "lululemon", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(2, res["found"].i());

    // Even thought "lulu lemon" has two token synonym match, it should have same text match score as "lululemon"
    // and hence must be tied and then ranked on "points"
    assert_eq!("2", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());
    assert_eq!(res["hits"][0]["text_match"].i(), res["hits"][1]["text_match"].i());

    // now with compression synonym
    manager.upsert_synonym_item("index", parse(r#"{"id": "syn-1", "root": "lulu lemon", "synonyms": ["lululemon"]}"#));

    res = search!(coll1, "lulu lemon", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(2, res["found"].i());

    // Even thought "lululemon" has single token synonym match, it should have same text match score as "lulu lemon"
    // and hence must be tied and then ranked on "points"
    assert_eq!("2", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());

    assert_eq!(res["hits"][0]["text_match"].i(), res["hits"][1]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn SynonymQueriesMustHavePrefixEnabled() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> = vec![strs(&["Nonstick Cookware", "100"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!((records[i][1]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    manager.upsert_synonym_item("index", parse(r#"{"id": "syn-1", "root": "ns", "synonyms": ["nonstick"]}"#));

    let mut res = search!(coll1, "ns cook", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!(1, res["found"].i());

    res = search!(coll1, "ns cook", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(0 as usize, res["hits"].size());

    env.drop_collection("coll1");
}

#[test]
fn SynonymUpsertTwice() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    manager.upsert_synonym_item(
        "index",
        parse(r#"{"id": "syn-1", "root": "prairie city", "synonyms": ["prairie", "prairiecty"]}"#),
    );
    manager.upsert_synonym_item(
        "index",
        parse(r#"{"id": "syn-1", "root": "prairie city", "synonyms": ["prairie", "prairiecty"]}"#),
    );

    let mut res = search!(coll1, "prairie city", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, res["hits"].size());
    assert_eq!(0, res["found"].i());

    env.drop_collection("coll1");
}

#[test]
fn SynonymUpsertTwiceLocale() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    manager.upsert_synonym_item(
        "index",
        parse(r#"{"id": "syn-1", "locale": "th", "root": "สวัสดีตอนเช้าครับ", "synonyms": ["สวัสดีตอนเช้าค่ะ"]}"#),
    );
    manager.upsert_synonym_item(
        "index",
        parse(r#"{"id": "syn-1", "locale": "th", "root": "สวัสดีตอนเช้าครับ", "synonyms": ["สวัสดีตอนเช้าค่ะ"]}"#),
    );

    let mut res = search!(coll1, "สวัสดีตอนเช้าครับ", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, res["hits"].size());
    assert_eq!(0, res["found"].i());

    env.drop_collection("coll1");
}

#[test]
fn HandleSpecialSymbols() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "points",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((["+"]).clone()),
                Arg::from((["."]).clone()),
            ],
        )
        .get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> = vec![strs(&["+", "100"]), strs(&["example.com", "100"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!((records[i][1]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut syn_plus_json = json!({"id": "syn-1", "root": "plus", "synonyms": ["+"], "symbols_to_index": ["+"]});

    assert!(manager.upsert_synonym_item("index", syn_plus_json).ok());

    let mut res = search!(coll1, "plus", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn SynonymForNonAsciiLanguage() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env
        .create_collection_with(
            "coll1",
            1,
            &fields,
            "points",
            vec![
                Arg::from((0).clone()),
                Arg::from(("").clone()),
                Arg::from((["+"]).clone()),
                Arg::from((["."]).clone()),
            ],
        )
        .get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> = vec![strs(&["அனைவருக்கும் வணக்கம்", "100"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!((records[i][1]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut syn_plus_json = json!({"id": "syn-1", "root": "எல்லோருக்கும்", "synonyms": ["அனைவருக்கும்"]});

    assert!(manager.upsert_synonym_item("index", syn_plus_json).ok());

    let mut res = search!(coll1, "எல்லோருக்கும்", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());
}

#[test]
fn SynonymForKorean() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "title", "type": "string", "locale": "ko"},
          {"name": "points", "type": "int32" }
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["도쿄구울", "100"]), strs(&["도쿄 구울", "100"]), strs(&["구울", "100"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!((records[i][1]).parse::<i64>().unwrap());

        let mut add_op = coll1.add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut synonym1 = parse(
        r#"{
        "id": "syn-1",
        "root": "",
        "synonyms": ["도쿄구울", "도쿄 구울", "구울"],
        "locale": "ko"
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym1).ok());

    let mut res = search!(coll1, "도쿄구울", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(3 as usize, res["hits"].size());

    res = search!(coll1, "도쿄 구울", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(3 as usize, res["hits"].size());

    res = search!(coll1, "구울", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(3 as usize, res["hits"].size());
}

#[test]
fn SynonymWithLocaleMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll1",
        "fields": [
          {"name": "title_en", "type": "string"},
          {"name": "title_es", "type": "string", "locale": "es"},
          {"name": "title_de", "type": "string", "locale": "de"}
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll1 = op.get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["Brun New Shoe", "Zapato  nuevo / Sandalen", "Nagelneuer Schuh"]),
        strs(&["Marrones socks", "Calcetines marrones / Schuh", "Braune Socken"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title_en"] = json!(records[i][0]);
        doc["title_es"] = json!(records[i][1]);
        doc["title_de"] = json!(records[i][2]);

        let mut add_op = coll1.add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut synonym1 = parse(
        r#"{
        "id": "syn-1",
        "root": "",
        "synonyms": ["marrones", "brun"],
        "locale": "es"
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym1).ok());

    let mut synonym2 = parse(
        r#"{
        "id": "syn-2",
        "root": "",
        "synonyms": ["schuh", "sandalen"],
        "locale": "de"
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym2).ok());

    // the "es" synonym should NOT be resolved to en locale (missing locale field)
    let mut res = search!(coll1, "brun", ["title_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"]);

    // the "de" synonym should not work for "es"
    res = search!(coll1, "schuh", ["title_es"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"]);
}

#[test]
fn MultipleSynonymSubstitution() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll2",
        "fields": [
          {"name": "title", "type": "string"},
          {"name": "gender", "type": "string"}
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();

    let mut records: Vec<Vec<String>> = vec![strs(&["Beautiful Blazer", "Male"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["gender"] = json!(records[i][1]);

        let mut add_op = coll2.add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut synonym1 = parse(
        r#"{
        "id": "foobar",
        "synonyms": ["blazer", "suit"]
    }"#,
    );

    let mut synonym2 = parse(
        r#"{
        "id": "foobar2",
        "synonyms": ["male", "man"]
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym1).ok());
    assert!(manager.upsert_synonym_item("index", synonym2).ok());

    let mut res =
        search!(coll2, "blazer male", ["title", "gender"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());

    res = search!(coll2, "blazer man", ["title", "gender"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());

    res = search!(coll2, "suit male", ["title", "gender"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());

    res = search!(coll2, "suit man", ["title", "gender"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
}

#[test]
fn EnableSynonymFlag() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll2",
        "fields": [
          {"name": "title", "type": "string"},
          {"name": "gender", "type": "string"}
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll2 = op.get();

    let mut records: Vec<Vec<String>> = vec![strs(&["Beautiful Blazer", "Male"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["gender"] = json!(records[i][1]);

        let mut add_op = coll2.add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut synonym1 = parse(
        r#"{
        "id": "foobar",
        "synonyms": ["blazer", "suit"]
    }"#,
    );

    let mut synonym2 = parse(
        r#"{
        "id": "foobar2",
        "synonyms": ["male", "man"]
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym1).ok());
    assert!(manager.upsert_synonym_item("index", synonym2).ok());
    let mut enable_synonyms = true;

    let mut res = search!(
        coll2,
        "suit man",
        ["title", "gender"],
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
        false,
        enable_synonyms
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());

    enable_synonyms = false.clone();
    res = search!(
        coll2,
        "suit man",
        ["title", "gender"],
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
        false,
        enable_synonyms
    )
    .get();

    assert_eq!(0 as usize, res["hits"].size());
}

#[test]
fn SynonymTypos() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll3",
        "fields": [
          {"name": "title", "type": "string"}
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll3 = op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Cool Trousers");

    let mut add_op = coll3.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut synonym1 = parse(
        r#"{
        "id": "foobar",
        "synonyms": ["trousers", "pants"]
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym1).ok());

    let mut res = search!(coll3, "trousers", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());

    res = search!(coll3, "pants", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());

    //try with typos
    let mut synonym_num_typos = 0;
    res = search!(
        coll3,
        "patns",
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
        false,
        true,
        false,
        synonym_num_typos
    )
    .get();
    assert_eq!(0 as usize, res["hits"].size());

    synonym_num_typos = 2;

    res = search!(
        coll3,
        "patns",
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
        false,
        true,
        false,
        false,
        synonym_num_typos
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());

    //max 2 typos supported
    synonym_num_typos = 3;
    let mut search_op = search!(
        coll3,
        "trosuers",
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
        false,
        true,
        false,
        false,
        synonym_num_typos
    );

    assert!(!search_op.ok());
    assert_eq!("Value of `synonym_num_typos` must not be greater than 2.", search_op.error());
}

#[test]
fn LongCompressedPrefixFullKeyValidation() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let index = env.synonym_index("long_compressed_prefix_ascii");
    let mut synonym = synonym_t::default();
    assert!(
        synonym_t::parse(&json!({"id": "long-bookkeeping", "synonyms": ["bookkeepingx", "ledger"]}), &mut synonym).ok()
    );
    assert!(index.add_synonym(&synonym, false).ok());
    let mut sibling_synonym = synonym_t::default();
    assert!(
        synonym_t::parse(
            &json!({"id": "long-bookkeeping-sibling", "synonyms": ["bookkeepingz", "journal"]}),
            &mut sibling_synonym
        )
        .ok()
    );
    assert!(index.add_synonym(&sibling_synonym, false).ok());

    let mut results: Vec<Vec<String>> = vec![];
    index.synonym_reduction(["bookkeepinhx"], "", &mut results, false, 0);
    assert!(results.empty());

    results.clear();
    index.synonym_reduction(["bookkeepinhx"], "", &mut results, false, 1);
    assert_eq!(2, results.size());
    assert!(results.contains(&strs(&["bookkeepingx"])));
    assert!(results.contains(&strs(&["ledger"])));

    results.clear();
    index.synonym_reduction(["bookkeepinhy"], "", &mut results, false, 1);
    assert!(results.empty());

    results.clear();
    index.synonym_reduction(["bookkeeping"], "", &mut results, true, 0);
    assert_eq!(4, results.size());
    assert!(results.contains(&strs(&["bookkeepingx"])));
    assert!(results.contains(&strs(&["bookkeepingz"])));
}

#[test]
fn LongCompressedPrefixAndMultibyteValidation() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let index = env.synonym_index("long_compressed_prefix");
    let mut synonym = synonym_t::default();
    assert!(synonym_t::parse(&json!({"id": "long-prefix", "synonyms": ["bookkeepingx", "ledger"]}), &mut synonym).ok());
    assert!(index.add_synonym(&synonym, false).ok());
    let mut sibling_synonym = synonym_t::default();
    assert!(
        synonym_t::parse(
            &json!({"id": "long-prefix-sibling", "synonyms": ["bookkeepingz", "journal"]}),
            &mut sibling_synonym
        )
        .ok()
    );
    assert!(index.add_synonym(&sibling_synonym, false).ok());

    let mut results: Vec<Vec<String>> = vec![];
    index.synonym_reduction(["bookkeepinh"], "", &mut results, true, 0);
    assert!(results.empty());

    index.synonym_reduction(["bookkeepinh"], "", &mut results, true, 1);
    assert_eq!(4, results.size());
    assert!(results.contains(&strs(&["bookkeepingx"])));
    assert!(results.contains(&strs(&["bookkeepingz"])));
    assert!(results.contains(&strs(&["journal"])));
    assert!(results.contains(&strs(&["ledger"])));

    let thai_index = env.synonym_index("long_compressed_prefix_thai");
    let mut thai_synonym = synonym_t::default();
    assert!(
        synonym_t::parse(&json!({"id": "thai-long-key", "synonyms": ["ประเทศไทย", "country"]}), &mut thai_synonym).ok()
    );
    assert!(thai_index.add_synonym(thai_synonym, false).ok());
    let mut thai_sibling_synonym = synonym_t::default();
    assert!(
        synonym_t::parse(
            &json!({"id": "thai-long-key-sibling", "synonyms": ["ประเทศไทน", "nation"]}),
            &mut thai_sibling_synonym
        )
        .ok()
    );
    assert!(thai_index.add_synonym(thai_sibling_synonym, false).ok());

    results.clear();
    thai_index.synonym_reduction(["ประเทษไทย"], "", &mut results, false, 0);
    assert!(results.empty());
}

#[test]
fn LongCompressedPrefixCandidateCap() {
    let mut root = synonym_node_t::default();
    let candidates = strs(&[
        "bookkeepinga",
        "bookkeepingb",
        "bookkeepingc",
        "bookkeepingd",
        "bookkeepinge",
        "bookkeepingf",
        "bookkeepingg",
        "bookkeepingh",
        "bookkeepingi",
        "bookkeepingj",
        "bookkeepingk",
    ]);
    for i in 0..candidates.len() {
        let mut synonym = synonym_t::default();
        assert!(
            synonym_t::parse(&json!({"id": format!("candidate-cap-{i}"), "synonyms": [candidates[i]]}), &mut synonym)
                .ok()
        );
        assert!(root.add(&synonym).ok());
    }
    let matches = root.get_matching_children("bookkeepinha", 1, false);
    assert_eq!(1, matches.len());
    assert_eq!("bookkeepinga", matches[0].token);
}

#[test]
fn SynonymPrefix() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll3",
        "fields": [
          {"name": "title", "type": "string"}
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll3 = op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("Cool Trousers");
    let mut add_op = coll3.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    doc["id"] = json!("1");
    doc["title"] = json!("Cool Pants");
    add_op = coll3.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let mut synonym1 = parse(
        r#"{
        "id": "foobar",
        "synonyms": ["trousers", "pants"]
    }"#,
    );
    let mut syn_op = manager.upsert_synonym_item("index", synonym1);

    assert!(syn_op.ok(), "{}", syn_op.error());

    let mut synonym_prefix = false;

    let mut res = search!(
        coll3,
        "pan",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        false,
        true,
        synonym_prefix
    )
    .get();

    assert_eq!(0 as usize, res["hits"].size());

    synonym_prefix = true.clone();

    res = search!(
        coll3,
        "pan",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        false,
        true,
        false,
        synonym_prefix
    )
    .get();

    assert_eq!(2 as usize, res["hits"].size());
}

#[test]
fn SynonymsPagination() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let mgr = env.synonym_manager();
    for i in 0..5 {
        let synonym_json = json!({"id": format!("foobar{}", i + 1), "synonyms": ["blazer", "suit"]});
        mgr.upsert_synonym_item("index", synonym_json);
    }
    let ids = |limit: u32, offset: u32| -> Vec<String> {
        mgr.list_synonym_items("index", limit, offset).get().as_array().unwrap().iter().map(|s| s["id"].s()).collect()
    };
    assert_eq!(ids(2, 0), strs(&["foobar1", "foobar2"]));
    assert_eq!(ids(2, 3), strs(&["foobar4", "foobar5"]));
    assert_eq!(ids(0, 1), strs(&["foobar2", "foobar3", "foobar4", "foobar5"]));
    assert_eq!(ids(1, 4), strs(&["foobar5"]));
    assert_eq!(ids(8, 0), strs(&["foobar1", "foobar2", "foobar3", "foobar4", "foobar5"]));
    assert_eq!(ids(4, 3), strs(&["foobar4", "foobar5"]));

    // invalid offset
    let synonym_op = mgr.list_synonym_items("index", 0, 6);
    assert!(!synonym_op.ok());
    assert_eq!("Invalid offset param.", synonym_op.error());
}

#[test]
fn AddDuplicateIndexRemovesOld() {
    let env = Env::new();
    let mgr = env.synonym_manager();
    let add_op1 = mgr.add_empty_synonym_index("dup_index");
    assert!(add_op1.ok(), "{}", add_op1.error());
    let idx1 = add_op1.get();
    let add_op2 = mgr.add_empty_synonym_index("dup_index");
    assert!(add_op2.ok(), "{}", add_op2.error());
    let idx2 = add_op2.get();
    assert!(!std::sync::Arc::ptr_eq(&idx1, &idx2));
    let get_op = mgr.get_synonym_index("dup_index");
    assert!(get_op.ok(), "{}", get_op.error());
    assert!(std::sync::Arc::ptr_eq(&get_op.get(), &idx2));
    let rem_op = mgr.remove_synonym_index("dup_index");
    assert!(rem_op.ok(), "{}", rem_op.error());
}

#[test]
fn RemoveNonexistentIndex() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mgr = &manager;
    let mut rem_op = mgr.remove_synonym_index("does_not_exist");
    assert!(!rem_op.ok());
    assert_eq!(rem_op.error(), "Synonym index not found");
}

#[test]
fn GetAllSynonymIndicesJson() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mgr = &manager;
    mgr.add_empty_synonym_index("idx1");
    mgr.add_empty_synonym_index("idx2");
    let mut all_json = mgr.get_all_synonym_indices_json();
    assert!(all_json.is_array());
    assert_eq!(all_json.size(), 3);
    let mut names = std::collections::BTreeSet::<String>::new();
    for obj in all_json.iter() {
        names.insert(obj["name"].s());
    }
    assert!((names.count("idx1") != 0));
    assert!((names.count("idx2") != 0));
}

#[test]
fn ValidateSynonymIndexPayload() {
    let env = Env::new();
    let manager = env.synonym_manager();
    let mut op = manager.validate_synonym_index(json!(123));
    assert!(!op.ok());
    assert_eq!(op.error(), "Invalid synonym index format");

    op = manager.validate_synonym_index(json!({"name": "foo"}));
    assert!(!op.ok());
    assert_eq!(op.error(), "Missing or invalid 'items' field");

    op = manager.validate_synonym_index(json!({"name": "foo", "items": [{"id": "syn-1", "synonyms": [1, 2]}]}));
    assert!(!op.ok());
    assert!(op.error().contains("Could not find a valid string array of `synonyms`"));
}

#[test]
fn SynonymIndexInSearchParams() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let idx = env.synonym_index("tsyn_idx");

    let mut synonym1 = json!({"id": "syn-1", "synonyms": ["apple", "fruit"]});
    let mut syn = synonym_t::default();
    synonym_t::parse(&synonym1, &mut syn);
    idx.add_synonym(syn, true);

    let mgr = &manager;
    mgr.add_synonym_index("tsyn_idx", idx);

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];
    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    coll1.add(parse(r#"{"id": "1", "title": "apple", "points": 100}"#).dump());

    let mut search_op = search!(coll1, "fruit", ["title"], "", EMPTY, EMPTY, [0], 10);
    assert!(search_op.ok(), "{}", search_op.error());
    assert_eq!(search_op.get()["hits"].size(), 0);

    search_op = search!(
        coll1,
        "fruit",
        ["title"],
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
        false,
        true,
        false,
        false,
        0,
        false,
        false,
        DEFAULT_FILTER_BY_CANDIDATES,
        false,
        true,
        true,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        0,
        ["tsyn_idx"]
    );

    assert!(search_op.ok(), "{}", search_op.error());
    let mut res = search_op.get();
    assert_eq!(res["hits"].size(), 1);
    assert_eq!(res["hits"][0]["document"]["id"].s(), "1");
    assert_eq!(res["hits"][0]["document"]["title"].s(), "apple");
    assert_eq!(res["hits"][0]["document"]["points"].i(), 100);
}

#[test]
fn SynonymPrefixDisabled() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll3",
        "fields": [
          {"name": "title", "type": "string"}
        ]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("ccccc");
    let mut add_op = coll.add(doc.dump());
    assert!(add_op.ok(), "{}", add_op.error());

    let idx = env.synonym_index("tsyn_idx");

    let mgr = &manager;

    let mut synonym1 = json!({"id": "syn-1", "synonyms": ["test", "ccccc"]});
    let mut syn = synonym_t::default();
    synonym_t::parse(&synonym1, &mut syn);
    idx.add_synonym(syn, true);
    mgr.add_synonym_index("tsyn_idx", idx);
    coll.set_synonym_sets(["tsyn_idx"]);

    let mut synonym_prefix = false;

    let mut res = search!(
        coll,
        "t",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        false,
        true,
        synonym_prefix
    )
    .get();

    assert_eq!(0 as usize, res["hits"].size());

    synonym_prefix = true.clone();

    res = search!(
        coll,
        "t",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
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
        false,
        true,
        false,
        synonym_prefix
    )
    .get();

    assert_eq!(1 as usize, res["hits"].size());
}

#[test]
fn SynonymMatchShouldNotOutrankCloserDirectMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    let mut records: Vec<Vec<String>> =
        vec![strs(&["Horween Brown Chromexcel Horsehide brwn", "100"]), strs(&["The Chromexcel For Brown", "100"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["points"] = json!((records[i][1]).parse::<i64>().unwrap());

        assert!(coll1.add(doc.dump()).ok());
    }

    manager.upsert_synonym_item("index", parse(r#"{"id": "syn-1", "root": "brown", "synonyms": ["brwn"]}"#));

    let mut res =
        search!(coll1, "brown chromexcel", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(2 as usize, res["hits"].size());
    assert_eq!(2, res["found"].i());

    // Better word proximity must be ranked higher with better match score

    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());

    assert_ne!(res["hits"][0]["text_match"].i(), res["hits"][1]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn SynonymDirectMatchOutrankDirectMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    manager.upsert_synonym_item(
        "index",
        parse(r#"{"id": "syn-cap", "root": "marketing officer", "synonyms": ["chief marketing officer"]}"#),
    );

    let mut a = json!({});
    a["id"] = json!("0");
    a["title"] = json!("Marketing Officer");
    a["points"] = json!(100);
    let mut b = json!({});
    b["id"] = json!("1");
    b["title"] = json!("chief Marketing really very extremely amazingly far Officer");
    b["points"] = json!(100);

    assert!(coll1.add(a.dump()).ok());
    assert!(coll1.add(b.dump()).ok());

    let mut res =
        search!(coll1, "marketing officer", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(2 as usize, res["hits"].size());

    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());

    assert_ne!(res["hits"][0]["text_match"].i(), res["hits"][1]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn DemoteSynonymMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> =
        vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    coll1.set_synonym_sets(["index"]);

    manager.upsert_synonym_item(
        "index",
        parse(r#"{"id": "syn-cap", "root": "cmo", "synonyms": ["chief marketing officer"]}"#),
    );

    let mut a = json!({});
    a["id"] = json!("0");
    a["title"] = json!("cmo");
    a["points"] = json!(100);
    let mut b = json!({});
    b["id"] = json!("1");
    b["title"] = json!("chief Marketing Officer");
    b["points"] = json!(100);

    assert!(coll1.add(a.dump()).ok());
    assert!(coll1.add(b.dump()).ok());
    let mut demote_synonym_match = true;

    let mut search_op = search!(
        coll1,
        "cmo",
        ["title"],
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
        false,
        true,
        demote_synonym_match,
        false,
        0,
        false,
        true,
        DEFAULT_FILTER_BY_CANDIDATES,
        false,
        true,
        true,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        0
    );

    let mut res = search_op.get();
    assert_eq!(2 as usize, res["hits"].size());

    assert_eq!("0", res["hits"][0]["document"]["id"].s());
    assert_eq!("1", res["hits"][1]["document"]["id"].s());

    assert!(res["hits"][0]["text_match"].i() > res["hits"][1]["text_match"].i());

    env.drop_collection("coll1");
}

#[test]
fn DeEnLocaleFieldSpecificSynonyms() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "de_en_test_coll",
        "fields": [
          {"name": "title_de_en", "type": "string", "locale": "de_en"},
          {"name": "title_en", "type": "string"}
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title_de_en"] = json!("apple");
    doc["title_en"] = json!("apple");
    assert!(coll.add(doc.dump()).ok());

    // create a synonym "orange" . "apple" with de_en locale
    let mut synonym = parse(
        r#"{
        "id": "orange-apple",
        "root": "orange",
        "synonyms": ["apple"],
        "locale": "de_en"
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym).ok());

    // search for "orange" in de_en field: should find "apple" because of synonym
    let mut res = search!(coll, "orange", ["title_de_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());

    // search for "orange" in regular field: should NOT find anything
    res = search!(coll, "orange", ["title_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(0 as usize, res["hits"].size());

    // search for "apple" directly: should find the document
    res = search!(coll, "apple", ["title_en"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 0).get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("0", res["hits"][0]["document"]["id"].s());

    env.drop_collection("de_en_test_coll");
}

#[test]
fn SynonymsWontMatchPrefix() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll_prefix_test",
        "fields": [
          {"name": "title", "type": "string"}
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("variant");
    assert!(coll.add(doc.dump()).ok());

    let mut synonym = parse(
        r#"{
        "id": "run-syn",
        "synonyms": ["virginia", "va"]
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym).ok());

    // search for prefix "ru"
    let mut res = search!(
        coll,
        "virginia",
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
        false,
        true,
        false
    )
    .get();
    assert_eq!(0 as usize, res["hits"].size());

    res = search!(
        coll,
        "va",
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
        false,
        true,
        false
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
}

#[test]
fn SynonymResolutionPreferExactMatch() {
    let env = Env::new();
    let coll_mul_fields = setup(&env);
    let manager = env.synonym_manager();
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut schema = parse(
        r#"{
        "name": "coll_synonym_exact_match",
        "fields": [
            {"name": "title", "type": "string"}
        ],
        "synonym_sets": ["index"]
    }"#,
    );

    let mut op = env.create_collection_json(schema.clone());
    assert!(op.ok(), "{}", op.error());
    let mut coll = op.get();

    let mut records: Vec<Vec<String>> = vec![strs(&["gold"]), strs(&["headphones"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);

        let mut add_op = coll.add(doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
    }

    let mut synonym = parse(
        r#"{
        "id": "gold-syn",
        "synonyms": ["gold", "auksines"]
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym).ok());

    let mut synonym2 = parse(
        r#"{
        "id": "headphones-syn",
        "synonyms": ["headphones", "ausines"]
    }"#,
    );

    assert!(manager.upsert_synonym_item("index", synonym2).ok());

    // Search for "ausines" with synonym_num_typos = 1 should match "headphones" synonym
    let mut synonym_num_typos = 1;
    let mut res = search!(
        coll,
        "ausines",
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
        false,
        true,
        false,
        true,
        synonym_num_typos
    )
    .get();
    assert_eq!(1 as usize, res["hits"].size());
    assert_eq!("1", res["hits"][0]["document"]["id"].s());
    assert_eq!("headphones", res["hits"][0]["document"]["title"].s());
}
