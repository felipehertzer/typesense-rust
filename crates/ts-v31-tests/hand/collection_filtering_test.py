"""Hand edits of the collection_filtering_test draft: (test, old, new), or (test, None, port) for a whole test."""

# C++ re-inits the manager with `--filter-by-max-ops 109`; here the limit is set on the same manager.
CPP_RULES = [
    (r"collectionManager\.dispose\(\);\s*delete store;\s*store = new Store\(state_dir_path\);\s*"
     r"collectionManager\.init\(store, 1\.0, \"auth_key\", quit, (\d+)\);[^\n]*\n.*?ASSERT_TRUE\(load_op\.ok\(\)\);",
     r"env.set_filter_by_max_ops(\1);"),
]

EDITS = [
    ("MissingFilterDoesNotHijackStringValuesContainingMissing", None, r"""
#[test]
fn MissingFilterDoesNotHijackStringValuesContainingMissing() {
    let env = Env::new();
    let op = env.create_collection_json(parse(r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true}
        ]
    }"#));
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
    assert_eq!("Missing filter can only be applied to optional fields with `track_missing_values` enabled in the schema.", filter_op.error());
    let f = root("color: _missing");
    assert_eq!(Missing, f.comparators[0]);
    assert!(!f.apply_not_equals);
    for q in ["title: pre_missing_post", "title: `_missing`", "title:=_missing", "title: _missing value"] {
        assert_ne!(Missing, root(q).comparators[0], "{q}");
    }
    env.drop_collection("products");
}
"""),
    # The C++ test walks v31's lazy filter iterator (`is_valid` / `next` / `seq_id`); what it finds is checked here.
    ("MissingFilterLazyEvaluation", None, r"""
#[test]
fn MissingFilterLazyEvaluation() {
    let env = Env::new();
    let op = env.create_collection_json(parse(r#"{
        "name": "products",
        "fields": [
            {"name": "title", "type": "string"},
            {"name": "color", "type": "string", "optional": true, "track_missing_values": true}
        ]
    }"#));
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
"""),
]


