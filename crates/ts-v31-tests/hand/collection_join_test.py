"""Hand edits of the collection_join_test draft: (test, old, new), or (test, None, port) for a whole test."""

_COMMON = ("let mut req_params: std::collections::BTreeMap<String, String> = Default::default(); "
           "let mut embedded_params = json!({}); let mut json_res = String::new(); let now_ts = 0i64; "
           "let mut query_fields: Vec<String> = vec![]; let mut sort_fields: Vec<SortBy> = vec![];")

# The file's fixtures besides CollectionJoinTest: their collections, and the members their tests use.
FIXTURE_PRELUDES = {
    "JoinIncludeExcludeFieldsTest": "setup_include_exclude(&env); let products = env.get_collection(\"Products\").unwrap(); "
                                    "let customers = env.get_collection(\"Customers\").unwrap(); " + _COMMON,
    "JoinSortTest": "setup_sort(&env); let products = env.get_collection(\"Products\").unwrap(); "
                    "let customers = env.get_collection(\"Customers\").unwrap(); " + _COMMON,
}
EXTRA_MAPS = ["req_params"]

CPP_RULES = [
    # Whole-line comments (one inside an initializer list stops its conversion).
    (r"\n[ \t]*//[^\n]*", ""),
    # A search's start time, and `do_union` as the union tests call it.
    (r"std::chrono::duration_cast<std::chrono::microseconds>\(\s*std::chrono::system_clock::now\(\)\.time_since_epoch\(\)\)\.count\(\)", "now_micros_i64()"),
    (r"collectionManager\.do_union\(", "union_search!(env, "),
    (r"api_key_t (\w+)\(", r"auto \1 = api_key_t_joins("),
    (r"api_key_t::FAR_FUTURE_TIMESTAMP", "ts_auth::FAR_FUTURE_TIMESTAMP"),
    (r"auto& (\w+) = collectionManager\.getAuthManager\(\);", r"auto \1 = collectionManager.getAuthManager();"),
    (r"StringUtils::base64_encode\(\s*StringUtils::hmac\((\w+(?:\.|->)value),\s*(\w+)\)\s*\+\s*\1\.substr\(0,\s*api_key_t::PREFIX_LEN\)\s*\+\s*\2\s*\)",
     r"ts_auth::generate_scoped_search_key(&\1, &\2)"),
    (r"std::vector<nlohmann::json> (\w+)\(1, nlohmann::json::object\(\)\);", r"std::vector<nlohmann::json> \1 = {nlohmann::json::object()};"),
    # `ref_include_collection_names_t*`, allocated by `Join::get_reference_collection_names`.
    (r"ref_include_collection_names_t\* (\w+) = nullptr;", r"auto \1 = RefIncludes::null();"),
    (r"\n[ \t]*delete ref_includes;", ""),
    (r"\bref_includes = nullptr;", "ref_includes = RefIncludes::null();"),
    # `CollectionManager::get_instance()` is the test's manager.
    (r"\n[ \t]*auto& cm = CollectionManager::get_instance\(\);", ""),
    (r"\bcm\.", "collectionManager."),
    (r"filter_result_t (\w+);", r"auto \1 = FilterResult::default();"),
    # A count of the collection's stored documents through a RocksDB iterator (one statement per line).
    (r"auto iter_upper_bound_key = (\w+)->get_seq_id_collection_prefix\(\) \+ \"`\";[^\n]*", r"auto docs_count = \1->stored_doc_count();"),
    (r"\n[ \t]*auto iter_upper_bound = new rocksdb::Slice\(iter_upper_bound_key\);", ""),
    (r"\n[ \t]*auto seq_id_prefix = \w+->get_seq_id_collection_prefix\(\);", ""),
    (r"\n[ \t]*auto it = collectionManager\.get_store\(\)->scan\([^;\n]*\);", ""),
    (r"\n[ \t]*uint32_t docs_count = 0;\n[ \t]*while\(it->Valid\(\)[^\n]*\n[ \t]*docs_count\+\+;\n[ \t]*it->Next\(\);\n[ \t]*\}", ""),
    (r"\n[ \t]*delete iter_upper_bound;\n[ \t]*delete it;", ""),
]
RS_RULES = [
    # `auto coll = collectionManager.get_collection(name); ASSERT_NE(nullptr, coll)` (a shared_ptr): the collection.
    (r"(?m)^([ \t]*)let mut (\w+) = env\.get_collection\(([^;]*)\);\n([ \t]*)assert!\(\2\.is_some\(\)\);",
     r"\1let mut \2 = env.get_collection(\3);\n\4assert!(\2.is_some());\n\4let mut \2 = \2.unwrap();"),
    # Names kept in `std::string`s, passed on as the C++ copies them.
    (r"upsert_symlink\((\w+), (\w+)\)", r"upsert_symlink(&\1, &\2)"),
    (r"referenced_ins\[(\w+)\]", r"referenced_ins[&*\1]"),
    (r"(referenced_ins\[[^\]]*\])\[(\w+)\]", r"\1[&*\2]"),
    # `const std::string name = "…"`: a name used as is.
    (r"let mut (\w+_name) = \((\"[^\"]*\")\)\.to_string\(\);", r"let \1: &str = \2;"),
    (r"\bstore\.get\(([^;]*?), (\w+)\)\)", r"env.store_get(\1, &mut \2))"),
    (r"\bstore\.insert\(", "env.store_insert("),
    (r"std::string\(Collection::SEQ_ID_PREFIX\)", "Collection::SEQ_ID_PREFIX"),
    (r"StringUtils::serialize_uint32_t\(", "serialize_uint32_t("),
    # A query run before and after a restart takes the env it runs on.
    (r"let (\w+) = \|stage: &str\| \{", r"let \1 = |env: &Env, stage: &str| {"),
    (r"\brun_join_query\((\"[^\"]*\")\)", r"run_join_query(&env, \1)"),
    (r"\bstore\.contains\(", "env.store_contains("),
    # v31's staged backfill API (`crate::async_backfill` through the harness).
    (r"Collection::async_reference_backfill_update_map_t (\w+);", r"let mut \1 = StagedUpdates::default();"),
    (r"\.stage_async_reference_helper_backfill\((\"[^\"]*\"), (\w+), (\"[^\"]*\"), (\w+)\)", r".stage_async_reference_helper_backfill(\1, &\2, \3, &mut \4)"),
    (r"\.apply_staged_async_reference_updates\((\w+), (\w+), (\w+)\)", r".apply_staged_async_reference_updates(&\1, &\2, &mut \3)"),
    (r"let mut future_parent_seq_id_key = (.*);", r"let future_parent_seq_id_key = \1;"),
    (r"env\.store_insert\(future_parent_seq_id_key,", "env.store_insert(&future_parent_seq_id_key,"),
    (r"env\.store_contains\(future_parent_seq_id_key\)", "env.store_contains(&future_parent_seq_id_key)"),
    # A sequence id (`uint32_t`) against a stored helper (JSON integer).
    (r"assert_eq!\((\w+_seq_id_op)\.get\(\), ", r"assert_eq!(\1.get() as i64, "),
    (r"assert_ne!\((\w+_seq_id_op)\.get\(\), (\w+\[)", r"assert_ne!(\1.get() as i64, \2"),
    # `add_curation_index(name)`: an empty index of that name.
    (r"add_curation_index\((\"[^\"]*\")\)", r"add_curation_index(\1, env.curation_index(\1))"),
    (r"\.get\((\w+_ids)\[i\]\)", r".get(\1[i].as_str())"),
    (r"get_filter_ids_with_lock\((\w+), (\w+), false\)", r"get_filter_ids_with_lock_opts(\1, &mut \2, false, true)"),
    (r"(= [\w\[\]\.]+\.nested_join_includes(?:\[\d+\]\.nested_join_includes)?);", r"\1.clone();"),
    (r"for is_array in (\[[^\]]*\])\.iter\(\)", r"for is_array in \1"),
    (r"let mut related_ids: Vec<i64> = vec!\[\];", "let mut related_ids: Vec<u32> = vec![];"),
    (r"get_related_parent_ids_with_lock\(([^;]*), (\w+)\);", r"get_related_parent_ids_with_lock(\1, &mut \2);"),
    (r"return \{\};", "return Vec::new();"),
    (r"let mut (\w+) = req_params;", r"let mut \1 = req_params.clone();"),
    (r"\bauto\* (\w+) = ", r"let \1 = "),
    (r"ADD_FAILURE\(\) << ([^;]*);", r'panic!("{}", \1);'),
    (r"get_filter_ids_with_lock\((\w+), (\w+), &mut false\)", r"get_filter_ids_with_lock_opts(\1, &mut \2, false, true)"),
    (r"vec!\[UINT32_MAX, ", "vec![u32::MAX as i64, "),
    (r"let mut (\w+) = (schema_json|policy);", r"let mut \1 = \2.clone();"),
    (r"json!\(policy\)", "json!(policy.clone())"),
    (r"try \{\n(\s*)([^\n]*)\n\s*\} catch \(const std::exception& e\) \{\n\s*FAIL\(\) << [^\n]*\n\s*\}", r"\1\2"),
    # nlohmann compares 1 with 1.0 as numbers.
    (r"assert_eq!\((\d+), (.*\[\"rank_fusion_score\"\])\);", r"assert_eq!(\1 as f64, \2.f());"),
    (r"\bauto([a-z_]\w*) = ", r"let \1 = "),
    (r"for \(let mut i = 100; i != 0; i--\) \{", "for i in (1..=100).rev() {"),
    (r"(\w+_score) = (res_obj(?:\[[^\]]+\])+);", r"\1 = \2.clone();"),
    (r"create_collection_json\((\w+)\)", r"create_collection_json(\1.clone())"),
    (r"get_document_from_store\(([^;]*?)\.i\(\),", r"get_document_from_store(\1.i() as u32,"),
    (r"\.get\(doc_id\)", ".get(doc_id.as_str())"),
    (r"\.emplace\(([^,]+), (\w+(?:\[[^\]]+\])+)\)", r".emplace(\1, &\2)"),
    (r"env\.get_collection\(([^()]*)\)\.unwrap\(\)\.get\(\);", r"env.get_collection(\1).unwrap();"),
    (r"assert!\((\w+_score) ([<>]) (\w+_score)\);", r"assert!(\1.f() \2 \3.f());"),
    # Two threads creating collections at once: scoped threads over the same server.
    (r"std::thread t1\(\[\]\(\) \{", "std::thread::scope(|s| {\n    let t1 = s.spawn(|| {"),
    (r"std::thread t2\(\[\]\(\) \{", "let t2 = s.spawn(|| {"),
    (r"t1\.join\(\);\n(\s*)t2\.join\(\);", r't1.join().expect("t1");\n\1t2.join().expect("t2");\n\1});'),
    (r"collectionManager\.create_collection\((\w+)\)", r"env.create_collection_json(\1)"),
    (r"get_document_from_store\(\s*([^;]*?),\s*(\w+)\)", r"get_document_from_store(\1, &mut \2, false)"),
    (r"get_filter_ids_with_lock\(([^;]*?), (\w+)\)", r"get_filter_ids_with_lock(\1, &mut \2)"),
    (r"(\w+)\[\1\.size\(\) - 1\] = '(.)';", r"\1.pop(); \1.push('\2');"),
    (r"\(bool\)\(", "("),
    (r"assert!\(!(.*\[\"cascade_delete\"\])\);", r"assert!(!\1.b());"),
    (r"\((\w+)\+\+\)", r"{ let v = \1; \1 += 1; v }"),
    (r"json!\(\(i >= 2\) \? 50\.0 \+ i : 150\.0 \+ i\)", r"json!(if i >= 2 { 50.0 + i as f64 } else { 150.0 + i as f64 })"),
    (r"(?m)^([ \t]*)(\w+(?:\[[^\]\n]+\])+) = (\"[^\"\n]*\");$", r"\1\2 = json!(\3);"),
    (r"let mut documents = \{\n((?:[ \t]*parse\(r#\"[\s\S]*?\"#\),?\n)+?)([ \t]*)\};", r"let mut documents = vec![\n\1\2];"),
    (r"std::vector<std::pair<std::string, Vec<String>>> cases = \{\n[ \t]*\{(\"[^\"]*\"), \[([^\]]*)\]\},\n[ \t]*\{(\"[^\"]*\"), \[([^\]]*)\]\}\n[ \t]*\};",
     r"let cases: Vec<(String, Vec<String>)> = vec![(\1.to_string(), [\2].iter().map(|s| s.to_string()).collect()), (\3.to_string(), [\4].iter().map(|s| s.to_string()).collect())];"),
    (r"test_case\.first", "test_case.0"),
    (r"test_case\.second", "test_case.1"),
    (r"std::vector<uint32_t>\(\[([^\]]*)\]\)", r"vec![\1]"),
    (r"std::vector<nlohmann::json>\((\d+), json!\(\{\}\)\)", r"vec![json!({}); \1]"),
    (r"for \(auto\* (\w+) : \[([^\]]*)\]\) \{", r"for \1 in [\2] {"),
    (r"let mut (\w+) = (\w+) \? (.+?) : nlohmann::json\((\w+)\);", r"let mut \1 = if \2 { \3 } else { json!(\4) };"),
    (r"for \(let mut i = 10; let mut j = 0; i >= 2; i-=2, j\+\+\) \{", r"for (i, j) in (2..=10usize).rev().step_by(2).zip(0usize..) {"),
    (r"std::vector<ref_include_exclude_fields> (\w+);", r"let mut \1: Vec<ref_include_exclude_fields> = Vec::new();"),
    (r"std::vector<uint32_t> (\w+)\{([^}]*)\};", r"let mut \1: Vec<u32> = vec![\2];"),
    (r"Join::get_reference_collection_names\((\w+), (\w+)\)", r"Join::get_reference_collection_names(&\1, &mut \2)"),
    (r"Join::initialize_ref_include_exclude_fields_vec\((\w+),\s*(\w+),\s*(\w+),\s*(\w+)\)",
     r"Join::initialize_ref_include_exclude_fields_vec(&\1, &mut \2, &mut \3, &mut \4)"),
    (r"\.get_collection\(([^()]*)\)\.(get_reference_fields|get_async_referenced_ins|is_referenced_in|get_object_reference_fields)\(",
     r".get_collection(\1).unwrap().\2("),
    (r"\.create_key\((\w+)\)", r".create_key(\1.clone())"),
    (r"(api_key_t_joins\([^;]*?,\s*(?:true|false),\s*)(\w+)\)", r"\1&\2)"),
    (r"\{ (\w+)\[0\] \} else \{ (\w+) \}\)", r"{ \1[0].clone() } else { \2.clone() })"),
    (r"\.authenticate\(([^,()]+),\s*\[((?:[^\[\]]|\[[^\]]*\])*)\],\s*(\w+),\s*(\w+)\)", r".authenticate(\1, &[\2], &mut \3, &mut \4)"),
    # Copies the C++ makes of a json or a map.
    (r"let mut (\w+) = (params|embedded|embedded_params|request)\b(?!\.|\[);", r"let mut \1 = \2.clone();"),
    (r"(Vec<Value> = vec!\[)([^\]\n]*)\]", lambda m: m.group(1) + ", ".join((x.strip() + ".clone()") if __import__("re").fullmatch(r"[a-z_]\w*", x.strip()) else x.strip() for x in m.group(2).split(",")) + "]"),
    (r"(\w+)\.insert\(\((\"[^\"]+\")\)\.to_string\(\), \((\w+)\)\.into\(\)\);", r"\1.insert(\2.to_string(), \3.to_string());"),
]

EDITS = []

def _block(tests, why):
    for t in tests:
        EDITS.append((t, f"#[test]\nfn {t}() {{", f"#[test]\n#[ignore = \"blocked: {why}\"]\nfn {t}() {{"))


# `filter_result_t` combination tests: the C++ builds raw arrays; here `filter_result_t::new`, `rfr`,
# `rfr_nested` and `refmap` build the same results (src/lib.rs).
EDITS += [
    ("AndFilterResults_NoReference", None, r"""
#[test]
fn AndFilterResults_NoReference() {
    let a = filter_result_t::new(&(0..9).collect::<Vec<u32>>(), None);
    let b = filter_result_t::new(&(2..10u32).filter(|i| i % 3 == 0).collect::<Vec<u32>>(), None);
    // a.docs: [0..8] , b.docs: [3, 6, 9]
    let mut result = filter_result_t::default();
    filter_result_t::and_filter_results(&a, &b, &mut result);
    assert_eq!(2, result.count);
    assert!(result.coll_to_references.is_none());
    let docs = vec![3u32, 6];
    for i in 0..result.count {
        assert_eq!(docs[i], result.docs[i]);
    }
}
"""),
    ("AndFilterResults_WithReferences", None, r"""
#[test]
fn AndFilterResults_WithReferences() {
    let a_docs: Vec<u32> = (0..9).collect();
    let a_refs = a_docs.iter().map(|i| refmap(vec![("foo", rfr(&[10 - i]))])).collect();
    let a = filter_result_t::new(&a_docs, Some(a_refs));
    let b_docs: Vec<u32> = (2..10u32).filter(|i| i % 3 == 0).collect();
    let b_refs = b_docs.iter().map(|i| refmap(vec![("bar", rfr(&[2 * i]))])).collect();
    let b = filter_result_t::new(&b_docs, Some(b_refs));
    // a.docs: [0..8] , b.docs: [3, 6, 9]
    let mut result = filter_result_t::default();
    filter_result_t::and_filter_results(&a, &b, &mut result);
    assert_eq!(2, result.count);
    let refs = result.coll_to_references.as_ref().expect("references");
    assert_eq!(2, refs[0].len());
    assert!(refs[0].contains_key("foo"));
    assert!(refs[0].contains_key("bar"));
    let (docs, foo_reference, bar_reference) = (vec![3u32, 6], vec![7u32, 4], vec![6u32, 12]);
    for i in 0..result.count {
        assert_eq!(docs[i], result.docs[i]);
        assert_eq!(1, refs[i]["foo"].count);
        assert_eq!(foo_reference[i], refs[i]["foo"].docs[0]);
        assert_eq!(1, refs[i]["bar"].count);
        assert_eq!(bar_reference[i], refs[i]["bar"].docs[0]);
    }
}
"""),
    ("OrFilterResults_NoReference", None, r"""
#[test]
fn OrFilterResults_NoReference() {
    let a = filter_result_t::new(&(2..10u32).filter(|i| i % 3 == 0).collect::<Vec<u32>>(), None);
    let mut b = filter_result_t::default();
    // a.docs: [3, 6, 9], b.docs: []
    let mut result1 = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result1);
    assert_eq!(3, result1.count);
    assert!(result1.coll_to_references.is_none());
    let mut expected = vec![3u32, 6, 9];
    for i in 0..result1.count {
        assert_eq!(expected[i], result1.docs[i]);
    }
    b = filter_result_t::new(&(0..9).collect::<Vec<u32>>(), None);
    // a.docs: [3, 6, 9], b.docs: [0..8]
    let mut result2 = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result2);
    assert_eq!(10, result2.count);
    assert!(result2.coll_to_references.is_none());
    expected = (0..10).collect();
    for i in 0..result2.count {
        assert_eq!(expected[i], result2.docs[i]);
    }
    // v31's test writes the vector into `a.docs` (`a.docs[j++] = i`), so `c` stays empty.
    let c = filter_result_t::default();
    let mut result3 = filter_result_t::default();
    // b.docs: [0..8], c.docs: [0, 4, 5]
    filter_result_t::or_filter_results(&b, &c, &mut result3);
    assert_eq!(9, result3.count);
    assert!(result3.coll_to_references.is_none());
    expected = (0..9).collect();
    for i in 0..result3.count {
        assert_eq!(expected[i], result3.docs[i]);
    }
}
"""),
    ("OrFilterResults_WithReferences", None, r"""
#[test]
fn OrFilterResults_WithReferences() {
    let a_docs: Vec<u32> = (2..10u32).filter(|i| i % 3 == 0).collect();
    let a = filter_result_t::new(&a_docs, Some(a_docs.iter().map(|i| refmap(vec![("foo", rfr(&[2 * i]))])).collect()));
    let mut b = filter_result_t::default();
    // a.docs: [3, 6, 9], b.docs: []
    let mut result1 = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result1);
    assert_eq!(3, result1.count);
    let refs1 = result1.coll_to_references.as_ref().expect("references");
    assert_eq!(1, refs1[0].len());
    assert!(refs1[0].contains_key("foo"));
    let (mut expected, foo_reference) = (vec![3u32, 6, 9], vec![6u32, 12, 18]);
    for i in 0..result1.count {
        assert_eq!(expected[i], result1.docs[i]);
        assert_eq!(1, refs1[i]["foo"].count);
        assert_eq!(foo_reference[i], refs1[i]["foo"].docs[0]);
    }
    let b_docs: Vec<u32> = (0..9).collect();
    b = filter_result_t::new(&b_docs, Some(b_docs.iter().map(|i| refmap(vec![("bar", rfr(&[10 - i]))])).collect()));
    // a.docs: [3, 6, 9], b.docs: [0..8]
    let mut result2 = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result2);
    assert_eq!(10, result2.count);
    expected = (0..10).collect();
    let foo_map: std::collections::BTreeMap<u32, u32> = [(3, 6), (6, 12), (9, 18)].into_iter().collect();
    let bar_map: std::collections::BTreeMap<u32, u32> = [(0, 10), (1, 9), (2, 8), (3, 7), (4, 6), (5, 5), (6, 4), (7, 3), (8, 2)].into_iter().collect();
    let refs2 = result2.coll_to_references.as_ref().expect("references");
    for i in 0..result2.count {
        let d = i as u32;
        assert_eq!(expected[i], result2.docs[i]);
        match foo_map.get(&d) {
            Some(r) => {
                assert_eq!(1, refs2[i]["foo"].count);
                assert_eq!(*r, refs2[i]["foo"].docs[0]);
            }
            None => assert!(!refs2[i].contains_key("foo")),
        }
        match bar_map.get(&d) {
            Some(r) => {
                assert_eq!(1, refs2[i]["bar"].count);
                assert_eq!(*r, refs2[i]["bar"].docs[0]);
            }
            None => assert!(!refs2[i].contains_key("bar")),
        }
    }
    let baz_map: std::collections::BTreeMap<u32, u32> = [(0, 2), (4, 0), (5, 8)].into_iter().collect();
    let c_docs: Vec<u32> = baz_map.keys().copied().collect();
    let c = filter_result_t::new(&c_docs, Some(baz_map.values().map(|r| refmap(vec![("baz", rfr(&[*r]))])).collect()));
    let mut result3 = filter_result_t::default();
    // b.docs: [0..8], c.docs: [0, 4, 5]
    filter_result_t::or_filter_results(&b, &c, &mut result3);
    assert_eq!(9, result3.count);
    expected = (0..9).collect();
    let refs3 = result3.coll_to_references.as_ref().expect("references");
    for i in 0..result3.count {
        let d = i as u32;
        assert_eq!(expected[i], result3.docs[i]);
        match bar_map.get(&d) {
            Some(r) => {
                assert_eq!(1, refs3[i]["bar"].count);
                assert_eq!(*r, refs3[i]["bar"].docs[0]);
            }
            None => assert!(!refs3[i].contains_key("bar")),
        }
        match baz_map.get(&d) {
            Some(r) => {
                assert_eq!(1, refs3[i]["baz"].count);
                assert_eq!(*r, refs3[i]["baz"].docs[0]);
            }
            None => assert!(!refs3[i].contains_key("baz")),
        }
    }
}
"""),
]

def _null_refs_test(name, left_refs):
    with_refs = 'filter_result_t::new(&[2, 3], Some(vec![refmap(vec![("foo", rfr_nested(&[20], vec![refmap(vec![("bar", rfr(&[200]))])]))]), refmap(vec![("foo", rfr_nested(&[30], vec![refmap(vec![("bar", rfr(&[300]))])]))])]))'
    plain = 'filter_result_t::new(&[1, 2, 4], None)'
    a, b = (plain, with_refs) if left_refs else (with_refs, plain)
    return (name, None, f"""
#[test]
fn {name}() {{
    let a = {a};
    let b = {b};
    let mut result = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result);
    assert_eq!(4, result.count);
    let refs = result.coll_to_references.as_ref().expect("references");
    assert_eq!(1, result.docs[0]);
    assert!(refs[0].is_empty());
    for (i, doc, foo, bar) in [(1usize, 2u32, 20u32, 200u32), (2, 3, 30, 300)] {{
        assert_eq!(doc, result.docs[i]);
        assert!(refs[i].contains_key("foo"));
        let foo_reference = &refs[i]["foo"];
        assert_eq!(1, foo_reference.count);
        assert_eq!(foo, foo_reference.docs[0]);
        let nested = foo_reference.coll_to_references.as_ref().expect("nested references");
        assert!(nested[0].contains_key("bar"));
        assert_eq!(bar, nested[0]["bar"].docs[0]);
    }}
    assert_eq!(4, result.docs[3]);
    assert!(refs[3].is_empty());
}}
""")

EDITS += [_null_refs_test("OrFilterResults_NullReferencesOnLeft", True), _null_refs_test("OrFilterResults_NullReferencesOnRight", False)]

EDITS += [
    ("AndFilterResults_WithNestedReferences", None, r"""
#[test]
fn AndFilterResults_WithNestedReferences() {
    let l2 = |doc: u32, l3: &str, l3doc: u32| refmap(vec![("L2", rfr_nested(&[doc], vec![refmap(vec![(l3, rfr(&[l3doc]))])]))]);
    let mut a = filter_result_t::new(&[1, 3], Some(vec![l2(2, "L3_1", 1), l2(0, "L3_1", 0)]));
    let mut b = filter_result_t::new(&[2, 3], Some(vec![l2(1, "L3_2", 1), l2(0, "L3_2", 1)]));
    let mut result_1 = filter_result_t::default();
    filter_result_t::and_filter_results(&a, &b, &mut result_1);
    assert_eq!(1, result_1.count);
    assert_eq!(3, result_1.docs[0]);
    let refs = result_1.coll_to_references.as_ref().expect("references");
    assert_eq!(1, refs[0].len());
    let doc_3_l2 = &refs[0]["L2"];
    assert_eq!(1, doc_3_l2.count);
    assert_eq!(0, doc_3_l2.docs[0]);
    let nested = doc_3_l2.coll_to_references.as_ref().expect("nested");
    assert_eq!(2, nested[0].len());
    // Since the ANDed results don't have any common references, we combine the reference result.
    assert_eq!(1, nested[0]["L3_1"].count);
    assert_eq!(0, nested[0]["L3_1"].docs[0]);
    assert!(nested[0]["L3_1"].coll_to_references.is_none());
    assert_eq!(1, nested[0]["L3_2"].count);
    assert_eq!(1, nested[0]["L3_2"].docs[0]);
    assert!(nested[0]["L3_2"].coll_to_references.is_none());

    a = filter_result_t::new(&[1, 3], Some(vec![l2(1, "L3_1", 1), l2(0, "L3_1", 3)]));
    b = filter_result_t::new(&[1, 3], Some(vec![l2(1, "L3_1", 0), l2(0, "L3_1", 3)]));
    let mut result_2 = filter_result_t::default();
    filter_result_t::and_filter_results(&a, &b, &mut result_2);
    assert_eq!(1, result_2.count);
    assert_eq!(3, result_2.docs[0]);
    let refs = result_2.coll_to_references.as_ref().expect("references");
    assert_eq!(1, refs[0].len());
    let doc_3_l2 = &refs[0]["L2"];
    assert_eq!(1, doc_3_l2.count);
    assert_eq!(0, doc_3_l2.docs[0]);
    let nested = doc_3_l2.coll_to_references.as_ref().expect("nested");
    assert_eq!(1, nested[0].len());
    assert_eq!(1, nested[0]["L3_1"].count);
    assert_eq!(3, nested[0]["L3_1"].docs[0]);
    assert!(nested[0]["L3_1"].coll_to_references.is_none());
}
"""),
    ("OrFilterResults_WithNestedReferences", None, r"""
#[test]
fn OrFilterResults_WithNestedReferences() {
    let l2 = |doc: u32, l3: &str, l3doc: u32| refmap(vec![("L2", rfr_nested(&[doc], vec![refmap(vec![(l3, rfr(&[l3doc]))])]))]);
    let a_result = filter_result_t::new(&[1, 3], Some(vec![l2(2, "L3_1", 1), l2(0, "L3_1", 0)]));
    let b_result = filter_result_t::new(&[2, 3], Some(vec![l2(1, "L3_2", 1), l2(0, "L3_2", 0)]));
    let mut or_result = filter_result_t::default();
    filter_result_t::or_filter_results(&a_result, &b_result, &mut or_result);
    assert_eq!(3, or_result.count);
    let expected = vec![1u32, 2, 3];
    for i in 0..expected.len() {
        assert_eq!(expected[i], or_result.docs[i]);
    }
    let refs = or_result.coll_to_references.as_ref().expect("references");
    for (i, l2doc, l3, l3doc) in [(0usize, 2u32, "L3_1", 1u32), (1, 1, "L3_2", 1)] {
        assert_eq!(1, refs[i].len());
        let r = &refs[i]["L2"];
        assert_eq!(1, r.count);
        assert_eq!(l2doc, r.docs[0]);
        let nested = r.coll_to_references.as_ref().expect("nested");
        assert_eq!(1, nested[0].len());
        assert_eq!(1, nested[0][l3].count);
        assert_eq!(l3doc, nested[0][l3].docs[0]);
        assert!(nested[0][l3].coll_to_references.is_none());
    }
    assert_eq!(1, refs[2].len());
    let r = &refs[2]["L2"];
    assert_eq!(1, r.count);
    assert_eq!(0, r.docs[0]);
    let nested = r.coll_to_references.as_ref().expect("nested");
    assert_eq!(2, nested[0].len());
    for l3 in ["L3_1", "L3_2"] {
        assert_eq!(1, nested[0][l3].count);
        assert_eq!(0, nested[0][l3].docs[0]);
        assert!(nested[0][l3].coll_to_references.is_none());
    }

    // Regression case for OR-ing the same joined collection when each reference doc
    // also carries nested references of its own.
    let a = filter_result_t::new(&[10], Some(vec![refmap(vec![("foo", rfr_nested(&[101], vec![refmap(vec![("bar", rfr(&[1001]))])]))])]));
    let b = filter_result_t::new(&[10], Some(vec![refmap(vec![("foo", rfr_nested(&[202], vec![refmap(vec![("bar", rfr(&[2002]))])]))])]));
    let mut result = filter_result_t::default();
    filter_result_t::or_filter_results(&a, &b, &mut result);
    assert_eq!(1, result.count);
    assert_eq!(10, result.docs[0]);
    let refs = result.coll_to_references.as_ref().expect("references");
    let foo_result = &refs[0]["foo"];
    assert_eq!(2, foo_result.count);
    assert_eq!(101, foo_result.docs[0]);
    assert_eq!(202, foo_result.docs[1]);
    let nested = foo_result.coll_to_references.as_ref().expect("nested");
    assert_eq!(1001, nested[0]["bar"].docs[0]);
    assert_eq!(2002, nested[1]["bar"].docs[0]);
}
"""),
]

EDITS += [("IndexDocumentHavingAsyncReferenceField", "    drop(customers);\n    drop(coll1);\n    drop(songs_coll);\n", "")]

# Tests with C++ lambdas: ported by hand.
EDITS.append(("AsyncRefFieldReverseJoinSurvivesAliasTargetSwap", None, r"""
#[test]
fn AsyncRefFieldReverseJoinSurvivesAliasTargetSwap() {
    let env = Env::new();
    let parent_alias_name = "postgresql";
    let parent_v1_collection_name = "postgresql_v1";
    let parent_v2_collection_name = "postgresql_v2";
    let child_collection_name = "include";
    let create_parent_collection = |collection_name: &str, matching_doc_id: &str, add_dummy_first: bool| {
        let mut schema_json = json!({});
        schema_json["name"] = json!(collection_name);
        schema_json["fields"] = json!([
            {"name": "variant_pack_uuid", "type": "string", "facet": true},
            {"name": "display_name", "type": "string"}
        ]);
        let collection_create_op = env.create_collection_json(schema_json);
        assert!(collection_create_op.ok(), "{}", collection_create_op.error());
        let parent = collection_create_op.get();
        if add_dummy_first {
            let add_op = parent.add(r#"{"id": "dummy-v2", "variant_pack_uuid": "dummy", "display_name": "placeholder"}"#);
            assert!(add_op.ok(), "{}", add_op.error());
        }
        let matching_doc = json!({"id": matching_doc_id, "variant_pack_uuid": "vp-11", "display_name": "coconut water"});
        let add_op = parent.add(&matching_doc.dump());
        assert!(add_op.ok(), "{}", add_op.error());
        let add_op = parent.add(r#"{"id": "vp-12", "variant_pack_uuid": "vp-12", "display_name": "coconut milk"}"#);
        assert!(add_op.ok(), "{}", add_op.error());
        parent
    };
    let parent_v1 = create_parent_collection(parent_v1_collection_name, "vp-11-v1", false);
    let upsert_op = env.upsert_symlink(parent_alias_name, parent_v1_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    let mut child_schema = json!({});
    child_schema["name"] = json!(child_collection_name);
    child_schema["fields"] = json!([
        {"name": "variant_pack_uuid", "type": "string", "facet": true,
         "reference": format!("{parent_alias_name}.variant_pack_uuid"), "async_reference": true},
        {"name": "restaurant_uuid", "type": "string", "facet": true}
    ]);
    let collection_create_op = env.create_collection_json(child_schema);
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let child = collection_create_op.get();
    assert!(child.add(r#"{"id": "inc-1", "variant_pack_uuid": "vp-11", "restaurant_uuid": "r1"}"#).ok());
    assert!(child.add(r#"{"id": "inc-2", "variant_pack_uuid": "vp-12", "restaurant_uuid": "r2"}"#).ok());

    let run_reverse_join_query = |stage: &str, expected_doc_id: &str| {
        let mut req_params = params(&[("collection", parent_alias_name), ("q", "water"), ("query_by", "display_name"),
                                      ("filter_by", "$include(restaurant_uuid:=`r1`)")]);
        let mut json_res = String::new();
        let search_op = env.do_search_into(&mut req_params, &json!({}), &mut json_res);
        assert!(search_op.ok(), "{stage}: {}", search_op.error());
        let res_obj = parse(&json_res);
        assert!(res_obj["found"].i() == 1 && res_obj["hits"].size() == 1, "{stage}: {json_res}");
        assert_eq!(expected_doc_id, res_obj["hits"][0]["document"]["id"].s(), "{stage}: {json_res}");
    };

    run_reverse_join_query("before alias swap", "vp-11-v1");
    let parent_v1_seq_id_op = parent_v1.doc_id_to_seq_id("vp-11-v1");
    assert!(parent_v1_seq_id_op.ok(), "{}", parent_v1_seq_id_op.error());
    let child_doc = child.get("inc-1").get();
    assert_eq!(parent_v1_seq_id_op.get() as i64, child_doc["variant_pack_uuid_sequence_id"].i());

    let parent_v2 = create_parent_collection(parent_v2_collection_name, "vp-11-v2", true);
    let parent_v2_seq_id_op = parent_v2.doc_id_to_seq_id("vp-11-v2");
    assert!(parent_v2_seq_id_op.ok(), "{}", parent_v2_seq_id_op.error());
    assert_ne!(parent_v1_seq_id_op.get(), parent_v2_seq_id_op.get());

    let upsert_op = env.upsert_symlink(parent_alias_name, parent_v2_collection_name);
    assert!(upsert_op.ok(), "{}", upsert_op.error());

    run_reverse_join_query("after alias swap", "vp-11-v2");

    let referenced_in_op = env.is_referenced_in_with_lock(parent_v2_collection_name, child_collection_name);
    assert!(referenced_in_op.ok(), "{}", referenced_in_op.error());
    assert_eq!("variant_pack_uuid", referenced_in_op.get().field);
    assert_eq!("variant_pack_uuid", referenced_in_op.get().referenced_field_name);

    let async_refs = parent_v2.get_async_referenced_ins();
    assert_eq!(1, async_refs.len());
    assert_eq!(1, async_refs.count("variant_pack_uuid"));
    assert_eq!(1, async_refs["variant_pack_uuid"].count(reference_pair_t(child_collection_name, "variant_pack_uuid")));

    let old_async_refs = parent_v1.get_async_referenced_ins();
    assert!(old_async_refs.is_empty());
    let old_referenced_in_op = env.is_referenced_in_with_lock(parent_v1_collection_name, child_collection_name);
    assert!(!old_referenced_in_op.ok());

    let ref_fields = child.get_reference_fields();
    assert_eq!(1, ref_fields.len());
    assert_eq!(parent_v2_collection_name, ref_fields.begin().second.collection);
    assert_eq!("variant_pack_uuid", ref_fields.begin().second.field);
    assert_eq!("variant_pack_uuid", ref_fields.begin().second.referenced_field.name);

    let child_doc = child.get("inc-1").get();
    assert_eq!(parent_v2_seq_id_op.get() as i64, child_doc["variant_pack_uuid_sequence_id"].i());
}
"""))

EDITS.append(("AsyncRefFieldAliasReferenceWithoutPersistedReferencedIns", None, r"""
#[test]
fn AsyncRefFieldAliasReferenceWithoutPersistedReferencedIns() {
    let mut env = Env::new();
    {
        let collection_create_op = env.create_collection_json(parse(r#"{"name": "production.bookings",
            "fields": [{"name": "x", "type": "string", "facet": true}]}"#));
        assert!(collection_create_op.ok());
        let bookings = collection_create_op.get();
        assert!(env.upsert_symlink("bookings", "production.bookings").ok());
        let collection_create_op = env.create_collection_json(parse(r#"{"name": "production.booking-payments",
            "fields": [
                {"name": "bookingId", "type": "string", "facet": true, "sort": true, "reference": "bookings.id", "async_reference": true},
                {"name": "amount", "type": "int32", "facet": true}
            ]}"#));
        assert!(collection_create_op.ok());
        let booking_payments = collection_create_op.get();
        let add_op = bookings.add(r#"{"id":"booking-11","x":"11"}"#);
        assert!(add_op.ok(), "{}", add_op.error());
        let add_op = booking_payments.add(r#"{"id":"payment-1","bookingId":"booking-11","amount":100}"#);
        assert!(add_op.ok(), "{}", add_op.error());
    }
    let run_join_query = |env: &Env, stage: &str| {
        let mut req_params = params(&[("collection", "production.booking-payments"), ("q", "*"), ("query_by", "bookingId"),
                                      ("filter_by", "$bookings(x:=`11`)")]);
        let mut json_res = String::new();
        let search_op = env.do_search_into(&mut req_params, &json!({}), &mut json_res);
        assert!(search_op.ok(), "{stage}: {}", search_op.error());
        let res_obj = parse(&json_res);
        assert_eq!(1, res_obj["found"].i(), "{stage}: {json_res}");
        assert_eq!(1, res_obj["hits"].size(), "{stage}: {json_res}");
        assert_eq!("payment-1", res_obj["hits"][0]["document"]["id"].s());
    };
    run_join_query(&env, "before restart");

    // Removing "$REFERENCED_INS" key from the store to emulate previous versions.
    assert!(env.store_contains(CollectionManager::REFERENCED_INS));
    assert!(env.store_remove(CollectionManager::REFERENCED_INS));
    assert!(!env.store_contains(CollectionManager::REFERENCED_INS));

    env.restart();

    // "$REFERENCED_INS" should be populated and persisted again.
    assert!(env.store_contains(CollectionManager::REFERENCED_INS));

    let referenced_in_op = env.is_referenced_in_with_lock("production.bookings", "production.booking-payments");
    assert!(referenced_in_op.ok(), "{}", referenced_in_op.error());
    let referenced_in = referenced_in_op.get();
    assert_eq!("bookingId", referenced_in.field);
    assert_eq!("id", referenced_in.referenced_field_name);
    assert!(referenced_in.is_async);

    let reloaded_bookings = env.get_collection("production.bookings");
    assert!(reloaded_bookings.is_some());
    let async_refs = reloaded_bookings.unwrap().get_async_referenced_ins();
    assert_eq!(1, async_refs.len());
    assert_eq!(1, async_refs.count("id"));
    assert_eq!(0, async_refs.count(""));
    assert_eq!(1, async_refs["id"].count(reference_pair_t("production.booking-payments", "bookingId")));

    run_join_query(&env, "after restart without $REFERENCED_INS key in store");
}
"""))

# Deviation from v31: a reference to an alias whose target does not exist yet stays under the alias (v31
# moves it to the alias's new target when the alias moves, though that collection does not exist yet).
_t = "AsyncRefFieldAliasTargetSwapToFutureCollectionRebindsAliasReferencesOnly"
EDITS += [
    (_t, "assert_eq!(0, referenced_ins.count(parent_alias_name));\n    assert_eq!(1, referenced_ins.count(parent_v2_collection_name));\n    assert_eq!(1, referenced_ins[&*parent_v2_collection_name].count(child_collection_referencing_alias_name));\n    assert_eq!(0, referenced_ins[&*parent_v2_collection_name].count(child_collection_referencing_parent_v1_name));",
     "// DEV: under the alias until its new target exists (v31 moves it to the target's name at once).\n    assert_eq!(1, referenced_ins.count(parent_alias_name));\n    assert_eq!(1, referenced_ins[&*parent_alias_name].count(child_collection_referencing_alias_name));\n    assert_eq!(0, referenced_ins[&*parent_alias_name].count(child_collection_referencing_parent_v1_name));"),
]

# v31's `collection_manager_before_async_reference_backfill_apply` hook: here it is handed the referencing
# collections, and acts on this test's own (tests run in parallel).
EDITS.append(("CreateTimeAsyncBackfillRetainsReferencingCollectionUntilApply", None, r"""
#[test]
fn CreateTimeAsyncBackfillRetainsReferencingCollectionUntilApply() {
    let env = Env::new();
    let parent_collection_name = "create_time_backfill_parent";
    let child_collection_name = "create_time_backfill_child";
    let schema_json = parse(r#"{"name": "create_time_backfill_child", "fields": [
        {"name": "parent_id", "type": "string", "reference": "create_time_backfill_parent.id", "async_reference": true}]}"#);
    let collection_create_op = env.create_collection_json(schema_json);
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    let child = collection_create_op.get();
    let add_op = child.add(r#"{"id":"child-1","parent_id":"parent-1"}"#);
    assert!(add_op.ok(), "{}", add_op.error());
    let child_doc = child.get("child-1").get();
    assert_eq!(Join::reference_helper_sentinel_value, child_doc["parent_id_sequence_id"]);

    let child_weak = std::sync::Arc::downgrade(&child.c);
    drop(child);

    let future_collection_id = env.get_next_collection_id();
    let future_parent_seq_id_key = format!("{}_{}_{}", future_collection_id, Collection::SEQ_ID_PREFIX, serialize_uint32_t(0));
    assert!(env.store_insert(&future_parent_seq_id_key, r#"{"id":"parent-1","name":"Parent One"}"#));

    let hook_ran = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (ran, mgr) = (hook_ran.clone(), env.mgr.clone());
    *ts_engine::async_backfill::BEFORE_APPLY.lock().unwrap() = Some(std::sync::Arc::new(move |names: &[String]| {
        if !names.iter().any(|n| n == "create_time_backfill_child") || ran.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        mgr.drop_collection("create_time_backfill_child")?;
        if child_weak.strong_count() == 0 {
            return Err(ts_schema::ApiError::new(500, "Staged async reference backfill did not retain the referencing collection."));
        }
        Ok(())
    }));
    struct ResetHook;
    impl Drop for ResetHook {
        fn drop(&mut self) {
            *ts_engine::async_backfill::BEFORE_APPLY.lock().unwrap() = None;
        }
    }
    let _reset = ResetHook;

    let collection_create_op = env.create_collection_json(json!({"name": parent_collection_name, "fields": [{"name": "name", "type": "string"}]}));
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    assert!(hook_ran.load(std::sync::atomic::Ordering::SeqCst));
    assert!(env.get_collection(child_collection_name).is_none());
}
"""))

# v31's corruptor thread (a stored helper broken while the alias swap's backfill runs): ported by hand.
EDITS.append(("FailedAliasTargetSwapAsyncBackfillRestoresReferenceOwnership", None, r"""
#[test]
fn FailedAliasTargetSwapAsyncBackfillRestoresReferenceOwnership() {
    let env = Env::new();
    let (alias, v1_name, v2_name, child_name) = ("authors_rollback_alias", "authors_rollback_v1", "authors_rollback_v2", "books_referencing_authors_rollback_alias");
    let parent_v1 = parent_with(&env, v1_name, &[json!({"id": "author-1", "name": "Enid Blyton"})]);
    let parent_v1_seq_id_op = parent_v1.doc_id_to_seq_id("author-1");
    assert!(parent_v1_seq_id_op.ok());
    assert!(env.upsert_symlink(alias, v1_name).ok());
    let child = child_of(&env, child_name, alias);
    assert!(child.add(r#"{"id":"book-1","author_ids":["author-1"],"title":"Alias Book"}"#).ok());
    let child_doc = child.get("book-1").get();
    assert_eq!(1, child_doc["author_ids_sequence_id"].size());
    assert_eq!(parent_v1_seq_id_op.get() as i64, child_doc["author_ids_sequence_id"][0].i());
    let mut docs = dummies(5000);
    docs.push(json!({"id": "author-1", "name": "Enid Blyton v2"}));
    let parent_v2 = parent_with(&env, v2_name, &docs);

    let (upsert_op, corruption_done) = upsert_symlink_with_corruptor(&env, &child, "author_ids", alias, v2_name, "book-1");
    assert!(corruption_done, "Test did not reach the post-mutation async backfill window.");
    assert!(!upsert_op.ok());
    assert!(upsert_op.error().contains("author_ids_sequence_id"), "{}", upsert_op.error());
    let alias_op = env.resolve_symlink(alias);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(v1_name, alias_op.get());
    let referenced_ins = env._get_referenced_ins();
    assert_eq!(1, referenced_ins.count(v1_name));
    assert_eq!(1, referenced_ins[v1_name].count(child_name));
    assert_eq!(0, referenced_ins.count(v2_name));
    let parent_v1_async_refs = parent_v1.get_async_referenced_ins();
    assert_eq!(1, parent_v1_async_refs.len());
    assert_eq!(1, parent_v1_async_refs.count("id"));
    assert_eq!(1, parent_v1_async_refs["id"].count(reference_pair_t(child_name, "author_ids")));
    assert!(parent_v2.get_async_referenced_ins().is_empty());
    let ref_fields = child.get_reference_fields();
    assert_eq!(1, ref_fields.len());
    assert_eq!(v1_name, ref_fields.begin().second.collection);
    assert_eq!("id", ref_fields.begin().second.field);
    assert_eq!("id", ref_fields.begin().second.referenced_field.name);
}
"""))

EDITS.append(("FailedAliasTargetSwapAsyncBackfillDoesNotLeaveNewTargetHelperIds", None, r"""
#[test]
fn FailedAliasTargetSwapAsyncBackfillDoesNotLeaveNewTargetHelperIds() {
    let env = Env::new();
    let (alias, v1_name, v2_name, child_name) = ("authors_partial_backfill_alias", "authors_partial_backfill_v1", "authors_partial_backfill_v2", "books_referencing_authors_partial_backfill_alias");
    let parent_v1 = parent_with(&env, v1_name, &[json!({"id": "author-1", "name": "Author One v1"}), json!({"id": "author-2", "name": "Author Two v1"})]);
    let (v1_author_1, v1_author_2) = (parent_v1.doc_id_to_seq_id("author-1").get(), parent_v1.doc_id_to_seq_id("author-2").get());
    assert!(env.upsert_symlink(alias, v1_name).ok());
    let child = child_of(&env, child_name, alias);
    assert!(child.add(r#"{"id":"book-1","author_ids":["author-1"],"title":"First Alias Book"}"#).ok());
    assert!(child.add(r#"{"id":"book-2","author_ids":["author-2"],"title":"Second Alias Book"}"#).ok());
    assert_eq!(v1_author_1 as i64, child.get("book-1").get()["author_ids_sequence_id"][0].i());
    assert_eq!(v1_author_2 as i64, child.get("book-2").get()["author_ids_sequence_id"][0].i());
    let mut docs = vec![json!({"id": "dummy-before-author-1", "name": "Dummy Before Author One"}), json!({"id": "author-1", "name": "Author One v2"})];
    docs.extend(dummies(5000));
    docs.push(json!({"id": "author-2", "name": "Author Two v2"}));
    let parent_v2 = parent_with(&env, v2_name, &docs);
    let v2_author_1 = parent_v2.doc_id_to_seq_id("author-1").get();
    assert_ne!(v1_author_1, v2_author_1);

    let (upsert_op, corruption_done) = upsert_symlink_with_corruptor(&env, &child, "author_ids", alias, v2_name, "book-2");
    assert!(corruption_done, "Test did not reach the async backfill failure window.");
    assert!(!upsert_op.ok());
    assert!(upsert_op.error().contains("author_ids_sequence_id"), "{}", upsert_op.error());
    let alias_op = env.resolve_symlink(alias);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(v1_name, alias_op.get());
    let book_1_doc = child.get("book-1").get();
    assert_eq!(1, book_1_doc["author_ids_sequence_id"].size());
    assert_eq!(v1_author_1 as i64, book_1_doc["author_ids_sequence_id"][0].i());
    assert_ne!(v2_author_1 as i64, book_1_doc["author_ids_sequence_id"][0].i());
}
"""))

EDITS.append(("FailedAliasTargetSwapAsyncBackfillRollbackRestoresPreviouslyBackfilledChildren", None, r"""
#[test]
fn FailedAliasTargetSwapAsyncBackfillRollbackRestoresPreviouslyBackfilledChildren() {
    let env = Env::new();
    let (alias, v1_name, v2_name) = ("authors_multi_backfill_alias", "authors_multi_backfill_v1", "authors_multi_backfill_v2");
    let (first_name, second_name) = ("a_books_referencing_authors_multi_backfill_alias", "b_books_referencing_authors_multi_backfill_alias");
    let parent_v1 = parent_with(&env, v1_name, &[json!({"id": "author-1", "name": "Author One v1"}), json!({"id": "author-2", "name": "Author Two v1"})]);
    let (v1_author_1, v1_author_2) = (parent_v1.doc_id_to_seq_id("author-1").get(), parent_v1.doc_id_to_seq_id("author-2").get());
    assert!(env.upsert_symlink(alias, v1_name).ok());
    let first_child = child_of(&env, first_name, alias);
    let second_child = child_of(&env, second_name, alias);
    assert!(first_child.add(r#"{"id":"book-a","author_ids":["author-1"],"title":"First Alias Book"}"#).ok());
    assert!(second_child.add(r#"{"id":"book-b","author_ids":["author-2"],"title":"Second Alias Book"}"#).ok());
    assert_eq!(v1_author_1 as i64, first_child.get("book-a").get()["author_ids_sequence_id"][0].i());
    assert_eq!(v1_author_2 as i64, second_child.get("book-b").get()["author_ids_sequence_id"][0].i());
    let mut docs = vec![json!({"id": "dummy-before-author-1", "name": "Dummy Before Author One"}), json!({"id": "author-1", "name": "Author One v2"})];
    docs.extend(dummies(5000));
    docs.push(json!({"id": "author-2", "name": "Author Two v2"}));
    let parent_v2 = parent_with(&env, v2_name, &docs);
    let v2_author_1 = parent_v2.doc_id_to_seq_id("author-1").get();
    assert_ne!(v1_author_1, v2_author_1);

    let (upsert_op, corruption_done) = upsert_symlink_with_corruptor(&env, &second_child, "author_ids", alias, v2_name, "book-b");
    assert!(corruption_done, "Test did not reach the second child async backfill failure window.");
    assert!(!upsert_op.ok());
    assert!(upsert_op.error().contains("author_ids_sequence_id"), "{}", upsert_op.error());
    let alias_op = env.resolve_symlink(alias);
    assert!(alias_op.ok(), "{}", alias_op.error());
    assert_eq!(v1_name, alias_op.get());
    assert_eq!(v1_name, first_child.get_reference_fields().begin().second.collection);
    assert_eq!(v1_name, second_child.get_reference_fields().begin().second.collection);
    let first_child_doc = first_child.get("book-a").get();
    assert_eq!(1, first_child_doc["author_ids_sequence_id"].size());
    assert_eq!(v1_author_1 as i64, first_child_doc["author_ids_sequence_id"][0].i());
    assert_ne!(v2_author_1 as i64, first_child_doc["author_ids_sequence_id"][0].i());
}
"""))

# typesense#3107 (the pull request edits this test the same way): a reference value with a lone backtick makes an
# unbalanced filter, refused as such.
EDITS += [
    ("IndexDocumentHavingReferenceField",
     'assert_eq!("Reference document having `string_field:= Tomaten g`estückelt ` not found in the collection `coll1`.",\n              add_doc_op.error());',
     '// DEV typesense#3107: an unbalanced backtick is refused (v31 looks the value up as written).\n    assert_eq!("Could not parse the filter query: unbalanced backticks.", add_doc_op.error());'),
]
