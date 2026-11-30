"""Hand edits of the collection_nested_fields_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []


EDITS += [
    # `expected_json` keeps its type (a C++ `const char*` given new raw strings).
    ("FlattenJSONObject", '"#.to_string();', '"#;'),
    ("SearchOnFieldsOnWildcardSchema", "coll1.get_document_from_store(0, raw_doc, true);", "coll1.get_document_from_store(0, &mut raw_doc, true);"),
    ("ShouldNotPruneEmptyFields", "let mut expected_doc = doc;", "let mut expected_doc = doc.clone();"),
    # The reload: drop what borrows the old manager, restart on the same data dir, look the collection up again.
    ("EmplaceWithMissingArrayValueOnOptionalField", "    let env = Env::new();", "    let mut env = Env::new();"),
]

EDITS.append(("EmplaceWithMissingArrayValueOnOptionalField", "    coll1 = env.get_collection(\"coll1\").unwrap();\n    assert!(coll1.is_some());", "    let coll1 = env.get_collection(\"coll1\").unwrap();"))

EDITS += [
    ("FirstNullObjectArrayRemoval", None, r'''
#[test]
fn FirstNullObjectArrayRemoval() {
    let env = Env::new();
    let schema = json!({"name": "null_array", "enable_nested_fields": true, "fields": [
        {"name": "items", "type": "object[]", "optional": true},
        {"name": "items.userId", "type": "int64[]", "optional": true}
    ]});
    let created = env.create_collection_json(schema);
    assert!(created.ok(), "{}", created.error());
    let coll = created.get();
    let mut user_id = 30;
    for operation in [UPDATE, UPSERT] {
        for replacement in [json!([]), Value::Null] {
            user_id += 1;
            let doc = json!({"id": "0", "items": [null, {"userId": user_id}]});
            let filter = format!("items.userId:={user_id}");
            assert!(coll.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
            let before = search!(coll, "*", EMPTY, filter, EMPTY, EMPTY, [0]);
            assert!(before.ok(), "{}", before.error());
            assert_eq!(1, before.get()["found"].i());
            let patch = json!({"id": "0", "items": replacement});
            assert!(coll.add_with(patch.dump(), operation, "", dirty_values::COERCE_OR_REJECT).ok());
            let after = search!(coll, "*", EMPTY, filter, EMPTY, EMPTY, [0]);
            assert!(after.ok(), "{}", after.error());
            assert_eq!(0, after.get()["found"].i(), "{operation} {replacement}");
            assert!(coll.remove("0").ok());
        }
    }
}
'''),
    ("NestedArrayRemovalTracksMissingImmediately", None, r'''
#[test]
fn NestedArrayRemovalTracksMissingImmediately() {
    let env = Env::new();
    let schema = json!({"name": "nested_missing", "enable_nested_fields": true, "fields": [
        {"name": "items", "type": "object[]", "optional": true},
        {"name": "items.userId", "type": "int64[]", "optional": true, "track_missing_values": true},
        {"name": "wrapper", "type": "object", "optional": true},
        {"name": "wrapper.items", "type": "object[]", "optional": true},
        {"name": "wrapper.items.userId", "type": "int64[]", "optional": true, "track_missing_values": true}
    ]});
    let created = env.create_collection_json(schema);
    assert!(created.ok(), "{}", created.error());
    let coll = created.get();
    for operation in [UPDATE, UPSERT] {
        for replacement in [json!([]), Value::Null] {
            let doc = parse(r#"{"id":"0","items":[{"userId":31}],"wrapper":{"items":[{"userId":32}]}}"#);
            assert!(coll.add_with(doc.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT).ok());
            let patch = json!({"id": "0", "items": replacement, "wrapper": {"items": replacement}});
            assert!(coll.add_with(patch.dump(), operation, "", dirty_values::COERCE_OR_REJECT).ok());
            for name in ["items.userId", "wrapper.items.userId"] {
                let missing = search!(coll, "*", EMPTY, format!("{name}: _missing"), EMPTY, EMPTY, [0]);
                assert!(missing.ok(), "{}", missing.error());
                assert_eq!(1, missing.get()["found"].i(), "{name} {operation} {replacement}");
                let present = search!(coll, "*", EMPTY, format!("{name}: !_missing"), EMPTY, EMPTY, [0]);
                assert!(present.ok(), "{}", present.error());
                assert_eq!(0, present.get()["found"].i(), "{name} {operation} {replacement}");
            }
            assert!(coll.remove("0").ok());
        }
    }
}
'''),
    ("UpdateDeepNestedObjectArrayRemovesChildIndexes", None, r'''
#[test]
fn UpdateDeepNestedObjectArrayRemovesChildIndexes() {
    let env = Env::new();
    let schema = parse(r#"{
        "name": "review_tasks_nested",
        "enable_nested_fields": true,
        "fields": [
          {"name": "wrapper", "type": "object", "optional": true},
          {"name": "wrapper.reviewQueue", "type": "object[]", "optional": true},
          {"name": "wrapper.reviewQueue.reviewerId", "type": "int64[]", "facet": true, "optional": true},
          {"name": "wrapper.label", "type": "string", "optional": true}
        ]
    }"#);
    let create_op = env.create_collection_json(schema);
    assert!(create_op.ok(), "{}", create_op.error());
    let coll = create_op.get();
    for replacement in [json!([]), Value::Null] {
        let doc = parse(r#"{"id":"0","wrapper":{"reviewQueue":[{"reviewerId":9001}],"label":"retained"}}"#);
        assert!(coll.add_with(doc.dump(), UPSERT, "", dirty_values::COERCE_OR_REJECT).ok());
        let before = search!(coll, "*", EMPTY, "wrapper.reviewQueue.reviewerId:=9001", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
        assert!(before.ok(), "{}", before.error());
        assert_eq!(1, before.get()["found"].i());
        let mut patch = parse(r#"{"id":"0","wrapper":{}}"#);
        patch["wrapper"]["reviewQueue"] = replacement.clone();
        assert!(coll.add_with(patch.dump(), UPDATE, "", dirty_values::COERCE_OR_REJECT).ok());
        let after = search!(coll, "*", EMPTY, "wrapper.reviewQueue.reviewerId:=9001", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
        assert!(after.ok(), "{}", after.error());
        assert_eq!(0, after.get()["found"].i(), "{replacement}");
        let retained = search!(coll, "retained", ["wrapper.label"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]);
        assert!(retained.ok(), "{}", retained.error());
        assert_eq!(1, retained.get()["found"].i(), "{replacement}");
        let stored = coll.get("0");
        assert!(stored.ok(), "{}", stored.error());
        assert_eq!("retained", stored.get()["wrapper"]["label"]);
        if replacement.is_null() {
            assert!(!stored.get()["wrapper"].contains("reviewQueue"));
        } else {
            assert_eq!(replacement, stored.get()["wrapper"]["reviewQueue"]);
        }
    }
}
'''),
    ("NestedStringArrayHighlight", None, r'''
#[test]
fn NestedStringArrayHighlight() {
    let env = Env::new();
    let sort_fields: Vec<SortBy> = vec![];
    let schema = parse(r#"{
        "name": "coll1",
        "enable_nested_fields": true,
        "fields": [
            {"name": "passages", "type": "object[]"},
            {"name": "passages.text", "type": "string[]"}
        ]
    }"#);
    let op = env.create_collection_json(schema);
    assert!(op.ok(), "{}", op.error());
    let coll1 = op.get();
    let doc_str = String::from(r#"{"passages": [{"text": "In January 1880, two of Tesla's uncles put together enough money to help him "#)
        + "leave Gospić for Prague, where he was to study. He arrived too late to enroll at Charles-Ferdinand "
        + "University; he had never studied Greek, a required subject; and he was illiterate in Czech, another "
        + "required subject. Tesla did, however, attend lectures in philosophy at the university as an auditor "
        + "but he did not receive grades for the courses."
        + r#""}]}"#;
    let doc1 = parse(&doc_str);
    coll1.add_with(doc1.dump(), CREATE, "", dirty_values::COERCE_OR_REJECT);
    let results = search!(coll1, "grades", ["passages.text"], "", EMPTY, sort_fields, [0], 10, 1,
                          token_ordering::FREQUENCY, [true], 10, EMPTY, EMPTY, 10, "", 30, 4).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("he did not receive <mark>grades</mark> for the courses.",
               results["hits"][0]["highlight"]["passages"][0]["text"]["snippet"].s());
}
'''),
]
