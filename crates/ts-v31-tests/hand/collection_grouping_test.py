"""Hand edits of the collection_grouping_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []


# Whole tests ported by hand: a C++ lambda with a `nlohmann::json&` out-parameter and loops over brace lists.
EDITS += [
    ("SkipMissingReferenceStyleGroupFields", None, r"""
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
"""),
]

# Intentional deviations from v31: the exact group count instead of v31's LogLog-Beta estimate, and facets
# over the groups of every match instead of the top 250 groups only.
EDITS += [
    ("GroupMaxCandidates", 'assert_eq!(986, res_obj["found"]);',
     '// Deviation: v31 estimates 986 groups here (LogLog-Beta); the count is exact.\n    assert_eq!(991, res_obj["found"]);'),
    ("CompositeGroupSecondPassUsesExactGroupKeys",
     'assert_eq!(Index::DEFAULT_TOPSTER_SIZE, result["facet_counts"][0]["counts"][0]["count"]);',
     '// Deviation: v31 facets only the top 250 groups; every matching group (1024) counts.\n    assert_eq!(1024, result["facet_counts"][0]["counts"][0]["count"]);'),
]
