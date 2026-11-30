"""Hand edits of the collection_infix_search_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

# v31 keeps each infix field's tokens in 4 sets (by `StringUtils::hash_wy`); the Rust index searches infixes over
# the field's term dictionary. The checks that a delete and an update leave no stale token read that dictionary.
EDITS += [
    ("InfixDeleteAndUpdate", None, r"""
#[test]
fn InfixDeleteAndUpdate() {
    let env = Env::new();
    let fields = vec![field!("title", field_types::STRING, false, false, true, "", -1, 1), field!("points", field_types::INT32, false)];
    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();
    let mut doc = json!({"id": "0", "title": "GH100037IN8900X", "points": 100});
    assert!(coll1.add(doc.dump()).ok());

    let search = |q: &str| search!(coll1, q, ["title"], "", EMPTY, EMPTY, [0], 3, 1, FREQUENCY, [true], 5, EMPTY, EMPTY, 10, "", 30, 4,
                                   "title", 20, EMPTY, EMPTY, EMPTY, 0, "<mark>", "</mark>", EMPTY, 1000, true, false, true, "", false,
                                   6000 * 1000, 4, 7, fallback, 4, [always]).get();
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
"""),
]
