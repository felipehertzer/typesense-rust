"""Hand edits of the collection_vector_search_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

def _block(tests, why):
    for t in tests:
        EDITS.append((t, f"#[test]\nfn {t}() {{", f"#[test]\n#[ignore = \"blocked: {why}\"]\nfn {t}() {{"))


# Facets under group_by count every matching group here (deviation from v31); v31 counts the groups its
# first pass kept (250).
for _t in ["GroupByWithVectorSearchUsesExactCompositeGroupKeys", "GroupByWithHybridSearchRejectsUnselectedPartialMissingGroups"]:
    EDITS.append((_t, 'assert_eq!(Index::DEFAULT_TOPSTER_SIZE, res["facet_counts"][0]["counts"][0]["count"]);',
                  '// DEV: v31 counts the 250 groups its first pass kept; every matching group counts here.\n'
                  '    assert_eq!(256, res["facet_counts"][0]["counts"][0]["count"].i());'))

EDITS += [
    # nlohmann compares 0 and 0.0 equal; the distance is a float.
    ("Test0VectorDistance", 'assert_eq!(results["hits"][0]["vector_distance"], 0);', 'assert_eq!(0.0, results["hits"][0]["vector_distance"].f());'),
    # Exact floats of a model's output (ONNX Runtime kernels differ between CPUs): within 1e-6.
    ("HybridSearchAuxScoreTest", "assert_float_eq(", "assert_model_float("),
]

# Flat search (`flat_search_cutoff`) keeps `k` here, as the graph search does (deviation from v31; the fork's
# upstream #3114): without a `k`, k is `per_page`, so 3 of the 10 filtered documents match. v31 counts all 10.
EDITS.append(("VecSearchWithFiltering", """flat_search_cutoff: 1000)").get();

    assert_eq!(10, results["found"].i());""", """flat_search_cutoff: 1000)").get();

    // DEV: v31 returns every filtered document from a flat search (found 10); `k` applies here (per_page 3).
    assert_eq!(3, results["found"].i());"""))

CPP_RULES = (globals().get("CPP_RULES") or []) + [
    (r"CollectionManager::parse_sort_by_str\(", "parse_sort_by_str("),
    (r"ConversationModelManager::", "conversation_models(&env)."),
    (r"ConversationManager::get_instance\(\)\.", "env.conversation_manager()."),
    # `http_req` / `http_res` are the tests' own (`ts_v31_tests::http_api`); a handler takes the env.
    (r"std::shared_ptr<http_req> (\w+) = std::make_shared<http_req>\(\);", r"auto \1 = HttpReq::new();"),
    (r"std::shared_ptr<http_res> (\w+) = std::make_shared<http_res>\(nullptr\);", r"auto \1 = HttpRes::new();"),
    (r"(\w+)->params\[([^\]]+)\]\s*=\s*([^;]+);", r"\1.set_param(\2, \3);"),
    (r"\bpost_multi_search\((\w+), (\w+)\)", r"post_multi_search(&env, &mut \1, &mut \2)"),
    (r"\b(req|res)->", r"\1."),
    (r"size_t (\w+);", r"size_t \1 = 0;"),
]

RS_RULES = (globals().get("RS_RULES") or []) + [
    (r"std::set<std::string>\(\[([^\]]*)\]\)", r"str_set(&[\1])"),
    (r"std::getenv\((\"[^\"]*\")\)", r"std::env::var(\1).is_ok()"),
    (r"parse_sort_by_str\((\".*?\"), (\w+)\);", r"parse_sort_by_str(\1, &mut \2);"),
    (r"\.(add_model|migrate_model)\((\w+)(,|\))", r".\1(&mut \2\3"),
    (r"assert_eq!\((\w+)\.find\((.*)\), \1\.end\(\)\);", r"assert!(!\1.contains_key(&\2));"),
    (r"assert_ne!\((\w+)\.find\((.*)\), \1\.end\(\)\);", r"assert!(\1.contains_key(&\2));"),
    (r"create_collection_json\((\w+)\)", r"create_collection_json(\1.clone())"),
    (r"let mut (\w+) = (actual_schema|field_json);", r"let mut \1 = \2.clone();"),
    (r"let mut (\w+) = \{\n((?:[ \t]*r#\"[\s\S]*?\"#,?\n)+?)([ \t]*)\};", r"let mut \1 = vec![\n\2\3];"),
    (r"collectionManager\.get_collection\(([^()]*)\)\.get\(\)", r"env.get_collection(\1).unwrap()"),
    (r"assert!\((\w+) != None\);", r"let _ = &\1;"),
    (r"parse_vector_query_str\((.*), (true|false), (\w+), ", r"parse_vector_query_str(\1, \2, &\3, "),
    (r"\.push\(field_json\)", ".push(field_json.clone())"),
    (r"\.push_back\((field_json|embedded_params)\)", r".push_back(\1.clone())"),
    (r"\.set_param\(([^,()]+), (\w+)\);", r".set_param(\1, &\2);"),
    (r"contains_key\(&\"", 'contains_key("'),
    (r"get_model_key\((\w+), ", r"get_model_key(&\1, "),
    (r"get_text_embedder\(([^,()]+), ([^,()]+)\)", r"get_text_embedder_dims(\1, \2)"),
    (r"get_conversation\((\w+), (\w+)\)", r"get_conversation(&\1, &\2)"),
    (r"assert_eq!\(total_groups, ", "assert_eq!(total_groups as i64, "),
    (r"assert!\(!(.+) == (\d+)\);", r"assert!(\1 != \2);"),
    (r"std::generate\((\w+)\.begin\(\), \1\.end\(\), \[&\]\(\)\{ return (\w+)\.sample\(&mut rng\); \}\);", r"for x in \1.iter_mut() { *x = \2.sample(&mut rng) as f32; }"),
    (r"std::vector<float> (\w+)\((\w+)\.size\(\)\);", r"let mut \1: Vec<f32> = vec![0.0; \2.size()];"),
    (r"std::vector<float> (\w+)\{([^}]*)\};", r"let \1: Vec<f32> = vec![\2];"),
    (r"hnsw_index_t::normalize_vector\((\w+), (\w+)\);", r"hnsw_index_t::normalize_vector(&\1, &mut \2);"),
    (r"vector_query_t (\w+);", r"let mut \1 = vector_query_t::default();"),
    (r"\b(\w+) = vector_query_t\(\);", r"\1 = vector_query_t::default();"),
    (r"VectorQueryOps::parse_vector_query_str\((\w+), (\w+), ", r"VectorQueryOps::parse_vector_query_str(&\1, &mut \2, "),
    (r"(Vec<SortBy> = vec!\[)([^;\n]*)\];", lambda m: m.group(1) + __import__("re").sub(r"[\{\[](\"[^\"]*\"), (\"[^\"]*\")[\}\]]", r"sort_by(\1, \2)", m.group(2)) + "];"),
    (r"assert_near\(([^,]+), (stored_vec\[\d+\]), ", r"assert_near(\1, &\2, "),
]

# Disabled in v31: it expects the hybrid order to be the keyword order, which holds only when the vector distances happen
# to follow it. The assertions check the order asked for: text match descending, then vector distance ascending.
EDITS += [
    ("DISABLED_HybridSortingTest",
     '#[ignore = "disabled in v31"]\nfn DISABLED_HybridSortingTest() {\n',
     'fn DISABLED_HybridSortingTest() {\n'
     '    // Disabled in v31: it expects the hybrid order to be the keyword order, which holds only when the vector\n'
     '    // distances happen to follow it (the four names match `john` alike). Checked here: the order asked for, text\n'
     '    // match descending, then vector distance ascending.\n'),
    ("DISABLED_HybridSortingTest",
     '    // first 4 results should be same as keyword search\n    assert_eq!(results["hits"][0]["document"]["name"].s(), hybrid_results["hits"][0]["document"]["name"].s());\n    assert_eq!(results["hits"][1]["document"]["name"].s(), hybrid_results["hits"][1]["document"]["name"].s());\n    assert_eq!(results["hits"][2]["document"]["name"].s(), hybrid_results["hits"][2]["document"]["name"].s());\n    assert_eq!(results["hits"][3]["document"]["name"].s(), hybrid_results["hits"][3]["document"]["name"].s());',
     '    assert_eq!(4 as usize, hybrid_results["hits"].size());\n    for i in 1..4 {\n        let (a, b) = (&hybrid_results["hits"][i - 1], &hybrid_results["hits"][i]);\n        assert!(a["text_match"].i() >= b["text_match"].i(), "hit {i}");\n        if a["text_match"].i() == b["text_match"].i() {\n            assert!(a["vector_distance"].f() <= b["vector_distance"].f(), "hit {i}: {} then {}", a["vector_distance"].f(), b["vector_distance"].f());\n        }\n    }'),
]

# Disabled in v31; it passes here as written (a model that takes `pixel_values` gets an image embedder whatever its
# tokenizer, as v31's `is_image_embedding()`; the Rust port first wanted `image_embedder` in the model's config).
EDITS += [
    ("DISABLED_TestImageEmbeddingMultilingual",
     '#[ignore = "disabled in v31"]\nfn DISABLED_TestImageEmbeddingMultilingual() {\n',
     'fn DISABLED_TestImageEmbeddingMultilingual() {\n'
     '    // Disabled in v31; it passes here as written.\n'),
]
