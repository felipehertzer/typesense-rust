"""Hand edits of the collection_synonyms_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []



EDITS += [
    ("SynonymParsingFromJson", None, r"""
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
    let syn_plus_json = json!({"id": "syn-plus", "root": "+", "synonyms": ["plus", "#"], "symbols_to_index": ["+", "#"]});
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
    syn_op = synonym_t::parse(&json!({"id": "syn-1", "root": "Ocean", "synonyms": ["Sea"], "symbols_to_index": []}), &mut synonym);
    assert!(!syn_op.ok());
    assert_eq!("Synonym `symbols_to_index` should be an array of strings.", syn_op.error());
    syn_op = synonym_t::parse(&json!({"id": "syn-1", "root": "Ocean", "synonyms": ["Sea"], "symbols_to_index": ["%^"]}), &mut synonym);
    assert!(!syn_op.ok());
    assert_eq!("Synonym `symbols_to_index` should be an array of single character symbols.", syn_op.error());
}
"""),
    ("SynonymJsonSerialization", None, r"""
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
"""),
    ("LongCompressedPrefixCandidateCap", None, r"""
#[test]
fn LongCompressedPrefixCandidateCap() {
    let mut root = synonym_node_t::default();
    let candidates = strs(&[
        "bookkeepinga", "bookkeepingb", "bookkeepingc", "bookkeepingd",
        "bookkeepinge", "bookkeepingf", "bookkeepingg", "bookkeepingh",
        "bookkeepingi", "bookkeepingj", "bookkeepingk",
    ]);
    for i in 0..candidates.len() {
        let mut synonym = synonym_t::default();
        assert!(synonym_t::parse(&json!({"id": format!("candidate-cap-{i}"), "synonyms": [candidates[i]]}), &mut synonym).ok());
        assert!(root.add(&synonym).ok());
    }
    let matches = root.get_matching_children("bookkeepinha", 1, false);
    assert_eq!(1, matches.len());
    assert_eq!("bookkeepinga", matches[0].token);
}
"""),
    ("SynonymsPagination", None, r"""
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
"""),
    ("AddDuplicateIndexRemovesOld", None, r"""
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
"""),
    ("ValidateSynonymIndexPayload", None, r"""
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
"""),
    ("LongCompressedPrefixFullKeyValidation", None, r"""
#[test]
fn LongCompressedPrefixFullKeyValidation() {
    let env = Env::new();
    let coll_mul_fields = setup(&env); let manager = env.synonym_manager(); let mut sort_fields: Vec<SortBy> = vec![];

    let index = env.synonym_index("long_compressed_prefix_ascii");
    let mut synonym = synonym_t::default();
    assert!(synonym_t::parse(&json!({"id": "long-bookkeeping", "synonyms": ["bookkeepingx", "ledger"]}), &mut synonym).ok());
    assert!(index.add_synonym(&synonym, false).ok());
    let mut sibling_synonym = synonym_t::default();
    assert!(synonym_t::parse(&json!({"id": "long-bookkeeping-sibling", "synonyms": ["bookkeepingz", "journal"]}), &mut sibling_synonym).ok());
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
"""),
    ("LongCompressedPrefixAndMultibyteValidation", None, r"""
#[test]
fn LongCompressedPrefixAndMultibyteValidation() {
    let env = Env::new();
    let coll_mul_fields = setup(&env); let manager = env.synonym_manager(); let mut sort_fields: Vec<SortBy> = vec![];

    let index = env.synonym_index("long_compressed_prefix");
    let mut synonym = synonym_t::default();
    assert!(synonym_t::parse(&json!({"id": "long-prefix", "synonyms": ["bookkeepingx", "ledger"]}), &mut synonym).ok());
    assert!(index.add_synonym(&synonym, false).ok());
    let mut sibling_synonym = synonym_t::default();
    assert!(synonym_t::parse(&json!({"id": "long-prefix-sibling", "synonyms": ["bookkeepingz", "journal"]}), &mut sibling_synonym).ok());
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
    assert!(synonym_t::parse(&json!({"id": "thai-long-key", "synonyms": ["ประเทศไทย", "country"]}), &mut thai_synonym).ok());
    assert!(thai_index.add_synonym(thai_synonym, false).ok());
    let mut thai_sibling_synonym = synonym_t::default();
    assert!(synonym_t::parse(&json!({"id": "thai-long-key-sibling", "synonyms": ["ประเทศไทน", "nation"]}), &mut thai_sibling_synonym).ok());
    assert!(thai_index.add_synonym(thai_sibling_synonym, false).ok());

    results.clear();
    thai_index.synonym_reduction(["ประเทษไทย"], "", &mut results, false, 0);
    assert!(results.empty());
}
"""),
]
