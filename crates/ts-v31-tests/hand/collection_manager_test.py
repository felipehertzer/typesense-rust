"""Hand edits of the collection_manager_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

CPP_RULES = [
    (r"\n[ \t]*delete (?:collection|coll\w*);", ""),
    (r"\n[ \t]*std::vector<char> \w+ = \{[^}]*\};", ""),
    (r"ASSERT_FALSE\((\w+) == nullptr\);", r"ASSERT_TRUE(\1.is_some());"),
    (r"StringUtils::deserialize_uint32_t\(", "deserialize_uint32_t("),
    (r"ASSERT_FALSE\(nullptr == collectionManager\.get_collection\(([^()]*)\)\.get\(\)\);", r"ASSERT_TRUE(collectionManager.get_collection(\1).is_some());"),
    (r"ASSERT_EQ\(nullptr, collectionManager\.get_collection\(([^()]*)\)\.get\(\)\);", r"ASSERT_TRUE(collectionManager.get_collection(\1).is_none());"),
    # Other names for the one manager.
    (r"CollectionManager\s*&\s*(?:collectionManager\d|cmanager)\s*=\s*(?:CollectionManager::get_instance\(\)|collectionManager);", ""),
    (r"\b(?:collectionManager\d|cmanager)\b", "collectionManager"),
    # A manager initialised again on the same store is the fixture's restart.
    (r"collectionManager\.dispose\(\);\s*delete store;\s*store = new Store\(([^;]*)\);\s*collectionManager\.init\(", r"@@RESTART@@(\1)@@("),
    (r"collectionManager\.init\(store,", "collectionManager.dispose();\n    delete store;\n    store = new Store(state_dir_path);\n    collectionManager.init(store,"),
    (r"@@RESTART@@\(([^@]*)\)@@\(", r"collectionManager.dispose();\n    delete store;\n    store = new Store(\1);\n    collectionManager.init("),
    # `init_collection(meta, next_seq_id, store, ratio, referenced_ins)`: the manager's store; references from the schemas.
    (r"std::map<std::string, std::map<std::string, reference_info_t>> referenced_ins;", ""),
    (r"init_collection\(([^;]*?), (\w+), store, [\d.]+f?, referenced_ins\)", r"init_collection(\1, \2)"),
    (r"tsl::htrie_map<char, field> (\w+) = ", r"auto \1 = "),
    (r"std::vector<std::shared_ptr<Collection>> (\w+) = ", r"auto \1 = "),
    (r"Config::get_instance\(\)\.set_enable_search_analytics\((\w+)\);", r"env.set_search_analytics(\1);"),
    (r"AnalyticsManager::get_instance\(\)", "AnalyticsManager(&env)"),
    (r"SearchAnalytics::get_instance\(\)", "SearchAnalytics(&env)"),
    (r"CollectionManager::preprocess_union_hits_for_conversation\(", "collectionManager.preprocess_union_hits_for_conversation("),
    (r"CollectionManager::parse_sort_by_str\(", "parse_sort_by_str("),
    (r"\.get_collections\((\w+)\)", r".get_collections_page(\1, 0)"),
    (r"\.get_collections\((\w+), (\w+)\)", r".get_collections_page(\1, \2)"),
    (r"get_collection_summaries\(([^,()]+), ([^,()]+), \{([^}]*)\}\)", r"get_collection_summaries(\1, \2, &[\3])"),
    (r"api_key_t (\w+)\(", r"auto \1 = api_key_t("),
    (r"ASSERT_FALSE\(nullptr == collectionManager\.get_collection_with_id\((\w+)\)\.get\(\)\);", r"ASSERT_TRUE(collectionManager.get_collection_with_id(\1).is_some());"),
    (r"ASSERT_EQ\(nullptr, collectionManager\.get_collection_with_id\((\w+)\)\.get\(\)\);", r"ASSERT_TRUE(collectionManager.get_collection_with_id(\1).is_none());"),
]

RS_RULES = [
    # `store->get_iterator()` over every key.
    (r"rocksdb::Iterator\* it = store\.get_iterator\(\);\n", ""),
    (r"for \(it\.SeekToFirst\(\); it\.Valid\(\); it\.Next\(\)\) \{\n(\s*)assert_eq!\(expected\[num_keys\+\+\], it\.key\(\)\.ToString\(\)\);\n(\s*)\}",
     r"for key in env.store_keys() {\n\1assert_eq!(expected[num_keys], key);\n\1num_keys += 1;\n\2}"),
    (r"\n[ \t]*delete it;", ""),
    (r"\bstore\.get\(([^;]*?), (\w+)\)", r"env.store_get(\1, &mut \2)"),
    (r"\bstore\.insert\(", "env.store_insert("),
    (r"(\w+)\.insert\(\1\.end\(\), (\w+)\.begin\(\), \2\.end\(\)\);", r"\1.as_array_mut().unwrap().extend(\2.as_array().cloned().unwrap_or_default());"),
    (r"\(doc\)\.into\(\)", "doc.clone()"),
    (r"get_text_embedder\(([^,()]+), (\d+)\)", r"get_text_embedder_dims(&\1, \2)"),
    (r"parse_sort_by_str\(((?:\"(?:[^\"\\\\]|\\\\.)*\"\s*)+),\s*sort_fields\)", r"parse_sort_by_str(\1, &mut sort_fields)"),
    (r"get_preset\(([^,()]+), (\w+)\)", r"get_preset(\1, &mut \2)"),
    (r"clone_collection\(([^,()]+), (\w+)\)", r"clone_collection(\1, \2, false)"),
    (r"let mut (\w+) = (\w+_config);", r"let mut \1 = \2.clone();"),
    (r"\.push_back\((embedding_field)\)", r".push_back(\1.clone())"),
    (r"upsert_preset\(([^,()]+), (\w+)\)", r"upsert_preset(\1, &\2)"),
    (r"\[sort_fields\]", "sort_fields.clone()"),
    (r"\.eval\.scores", ".eval_scores"),
    (r"\.eval\.mode", ".eval_mode"),
    (r"sort_by::eval_mode_t::sum_matches", "ts_query::params::EvalMode::SumMatches"),
    (r"sort_by::eval_mode_t::first_match", "ts_query::params::EvalMode::FirstMatch"),
    (r"init_collection\((\w+), ", r"init_collection(&\1, "),
    (r"\.create_rule\((\w+),", r".create_rule(&mut \1,"),
    (r"preprocess_result_docs_for_conversation\(([^;]*)\);", r"preprocess_result_docs_for_conversation(&\1);"),
    (r"preprocess_union_hits_for_conversation\((\w+)\)", r"preprocess_union_hits_for_conversation(&\1)"),
    (r"\n[ \t]*assert!\(it\.status\(\)\.ok\(\)\);", ""),
    (r'(\w+\["\w+"\]\.s\(\)) \+ \(([^()]+)\)\.to_string\(\)', r'format!("{}{}", \1, \2)'),
]

# Deviation from v31: a page of collections is taken in name order (v31 pages in its hash map's order,
# cp2 cp5 cp3 cp1 cp4): each expected name becomes the one at its position in name order.
_t = "CollectionPagination"
EDITS += [(_t, f'"{a}"', f'"@{b}"') for a, b in [("cp2", 1), ("cp5", 2), ("cp3", 3), ("cp1", 4), ("cp4", 5)]]
EDITS += [(_t, f'"@{n}"', f'"cp{n}"') for n in range(1, 6)]
EDITS += [(_t, "let mut limit = 0;", "// DEV: pages in name order (v31: its hash map's order).\n    let mut limit = 0;")]

# Tests with threads, their own store directory or v31's static helpers: ported by hand.
EDITS.append(("ParallelCollectionCreation", None, r"""
#[test]
fn ParallelCollectionCreation() {
    let env = Env::new();
    let _ = setup(&env);
    std::thread::scope(|s| {
        for i in 0..10 {
            let env = &env;
            s.spawn(move || {
                let coll_json = json!({"name": format!("parcoll{}", i + 1), "fields": [{"name": "title", "type": "string"}]});
                let coll_op = env.create_collection_json(coll_json);
                assert!(coll_op.ok(), "{}", coll_op.error());
            });
        }
    });
    let mut prev_id = i32::MAX as i64;
    for coll in env.get_collections().get() {
        // collections are sorted by ID, in descending order
        assert!((coll.get_collection_id() as i64) < prev_id);
        prev_id = coll.get_collection_id() as i64;
    }
}
"""))

EDITS.append(("AuthWithMultiSearchKeys", None, r"""
#[test]
fn AuthWithMultiSearchKeys() {
    let env = Env::new();
    let _ = setup(&env);
    let st = env.server();
    let key1 = ts_auth::ApiKey::new("api_key", "some key", vec!["documents:create".into()], vec!["foo".into()], 64723363199);
    assert!(st.auth.create_key(key1).is_ok());
    // empty req auth key (present in header / GET param)
    assert!(env.auth_key_matches("", "documents:create", &[ts_auth::CollectionKey::new("foo", "api_key")]));
    // should work with bootstrap key
    assert!(env.auth_key_matches("", "documents:create", &[ts_auth::CollectionKey::new("foo", "auth_key")]));
    // bad key
    assert!(!env.auth_key_matches("", "documents:create", &[ts_auth::CollectionKey::new("foo", "")]));
}
"""))

EDITS.append(("Symlinking", None, r"""
#[test]
fn Symlinking() {
    let mut env = Env::new();
    let _ = setup(&env);
    // try resolving on a blank slate
    let collection_option = env.resolve_symlink("collection");
    assert!(!collection_option.ok());
    assert_eq!(404, collection_option.code());
    assert_eq!(0, env.get_symlinks().len());

    // symlink name cannot be the same as an existing collection
    let inserted = env.upsert_symlink("collection1", "collection_2018");
    assert!(!inserted.ok());
    assert_eq!("Name `collection1` conflicts with an existing collection name.", inserted.error());

    // insert a symlink
    assert!(env.upsert_symlink("collection_link", "collection_2018").ok());
    let collection_option = env.resolve_symlink("collection_link");
    assert!(collection_option.ok());
    assert_eq!("collection_2018", collection_option.get());

    // let's try inserting another symlink
    env.upsert_symlink("company", "company_2018");
    let collection_option = env.resolve_symlink("company");
    assert!(collection_option.ok());
    assert_eq!("company_2018", collection_option.get());
    assert_eq!(2, env.get_symlinks().len());

    // update existing symlink
    assert!(env.upsert_symlink("company", "company_2019").ok());
    assert_eq!("company_2019", env.resolve_symlink("company").get());

    // add and update a symlink against an existing collection
    assert!(env.upsert_symlink("collection1_link", "collection1").ok());
    assert_eq!("collection1", env.resolve_symlink("collection1_link").get());

    // try to drop a collection using the alias `collection1_link`
    assert!(env.drop_collection("collection1_link").ok());

    // try to list collections now
    let summaries = env.get_collection_summaries(0, 0, &[]).get();
    assert_eq!(0, summaries.size());

    // remap alias to another non-existing collection
    assert!(env.upsert_symlink("collection1_link", "collection2").ok());
    assert_eq!("collection2", env.resolve_symlink("collection1_link").get());

    // remove link
    let _ = env.mgr.delete_symlink("collection");
    let collection_option = env.resolve_symlink("collection");
    assert!(!collection_option.ok());
    assert_eq!(404, collection_option.code());

    // try adding a few more symlinks
    env.upsert_symlink("company_1", "company_2018");
    env.upsert_symlink("company_2", "company_2019");
    env.upsert_symlink("company_3", "company_2020");

    // should be able to restore state on init
    env.restart();
    assert_eq!("company_2019", env.resolve_symlink("company").get());
    assert_eq!("company_2018", env.resolve_symlink("company_1").get());
    assert_eq!("company_2020", env.resolve_symlink("company_3").get());
}
"""))

EDITS.append(("LoadMultipleCollections", None, r"""
#[test]
fn LoadMultipleCollections() {
    let mut env = Env::new();
    for i in 0..100 {
        let schema = vec![
            field!("title", field_types::STRING, false),
            field!("starring", field_types::STRING, false),
            field!("cast", field_types::STRING_ARRAY, true, true),
            field!(".*_year", field_types::INT32, true, true),
            field!("location", field_types::GEOPOINT, false, true, true),
            field!("points", field_types::INT32, false),
        ];
        env.create_collection(&format!("collection{i}"), 4, &schema, "points").get();
    }
    assert_eq!(100, env.get_collections().get().len());
    env.restart();
    assert_eq!(100, env.get_collections().get().len());
    for i in 0..100 {
        env.drop_collection(&format!("collection{i}"));
    }
}
"""))

EDITS.append(("PopulateReferencedIns", None, r"""
#[test]
fn PopulateReferencedIns() {
    let collection_meta_jsons = vec![
        json!({"name": "A", "fields": [{"name": "a_id", "type": "string", "index": false}]}).dump(),
        json!({"name": "B", "fields": [
            {"name": "b_id", "type": "string"},
            {"name": "a_ref", "type": "string", "reference": "A.a_id"},
            {"name": "c_ref", "type": "string", "reference": "C.c_id", "async_reference": true}
        ]}).dump(),
        json!({"name": "C", "fields": [{"name": "c_id", "type": "int32", "optional": true}]}).dump(),
    ];
    let referenced_ins = Env::_populate_referenced_ins(&collection_meta_jsons);

    assert_eq!(2, referenced_ins.len());
    assert_eq!(1, referenced_ins.count("A"));
    assert_eq!(1, referenced_ins["A"].len());
    assert_eq!(1, referenced_ins["A"].count("B"));
    assert_eq!("B", referenced_ins["A"]["B"].collection);
    assert_eq!("a_ref", referenced_ins["A"]["B"].field);
    assert!(!referenced_ins["A"]["B"].is_async);
    assert_eq!("a_id", referenced_ins["A"]["B"].referenced_field.name);
    assert_eq!("string", referenced_ins["A"]["B"].referenced_field.r#type);
    assert!(!referenced_ins["A"]["B"].referenced_field.index);

    assert_eq!(1, referenced_ins.count("C"));
    assert_eq!(1, referenced_ins["C"].len());
    assert_eq!(1, referenced_ins["C"].count("B"));
    assert_eq!("B", referenced_ins["C"]["B"].collection);
    assert_eq!("c_ref", referenced_ins["C"]["B"].field);
    assert!(referenced_ins["C"]["B"].is_async);
    assert_eq!("c_id", referenced_ins["C"]["B"].referenced_field_name);
    assert_eq!("c_id", referenced_ins["C"]["B"].referenced_field.name);
    assert_eq!("int32", referenced_ins["C"]["B"].referenced_field.r#type);
    assert!(referenced_ins["C"]["B"].referenced_field.index);
    assert!(referenced_ins["C"]["B"].referenced_field.optional);
}
"""))
