"""Hand edits of the collection_specific_more_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

# The fixture's `StemmerManager`: the manager's stemming dictionaries (`env.stemmer_manager()`); its `init` and
# `dispose` around a restart are the manager's own.
CPP_RULES = [
    (r"Config::get_instance\(\)\.set_enable_search_analytics\((\w+)\);", r"env.set_search_analytics(\1);"),
    (r"\n[ \t]*stemmerManager\.(?:dispose|init)\([^;]*\);", ""),
    (r"\bstemmerManager\.", "env.stemmer_manager()."),
]

# The C++ passes the lines and the out-parameter by reference.
RS_RULES = [
    (r"upsert_stemming_dictionary\(([^,()]+), (\w+)\)", r"upsert_stemming_dictionary(\1, &\2)"),
    (r"get_stemming_dictionary\(([^,()]+), (\w+)\)", r"get_stemming_dictionary(\1, &mut \2)"),
    (r"get_stemming_dictionaries\((\w+)\)", r"get_stemming_dictionaries(&mut \1)"),
]

def _block(tests, why):
    for t in tests:
        EDITS.append((t, f"#[test]\nfn {t}() {{", f"#[test]\n#[ignore = \"blocked: {why}\"]\nfn {t}() {{"))

# typesense#2672: a phrase on a stemmed field is stemmed as the field stems (v31 finds nothing).
EDITS += [("StemmingPhraseSearch", """    assert_eq!(0 as usize, results["hits"].size());""",
           """    // Deviation (typesense#2672): a phrase's words are stemmed as the field stems, so it matches all three; v31
    // found none, not even the title that reads "Achievements of".
    assert_eq!(3 as usize, results["hits"].size());""")]

EDITS += [("SearchCutoffTest", 'assert!(coll_op.get()["search_cutoff"]);', 'assert_eq!(coll_op.get()["search_cutoff"], true);')]

def _port(name, body):
    EDITS.append((name, None, "#[test]\nfn " + name + "() {\n" + body.strip("\n") + "\n}\n"))

_port("FieldWeightNormalization", r'''
    let env = Env::new();
    let fields = vec![field!("title", field_types::STRING, false), field!("brand", field_types::STRING, false), field!("type", field_types::STRING, false)];
    let coll1 = env.create_collection("coll1", 1, &fields, "").get();
    // v31 `search_field_t(name, str_name, weight, num_typos, prefix, infix)`.
    let sf = |name: &str, weight: i64| ts_search::text::SearchField {
        name: name.into(), str_name: name.into(), weight, num_typos: 2, prefix: true, is_array: false,
        locale: String::new(), infix: ts_query::params::Enable::Off, infix_index: false,
    };
    let process = |raw: Vec<ts_search::text::SearchField>, query_by_weights: &[u32]| -> Vec<(String, i64)> {
        ts_engine::search::weigh_fields(raw, query_by_weights).into_iter().map(|f| (f.name, f.weight)).collect()
    };

    let weighted = process(vec![sf("title", 110), sf("brand", 25), sf("type", 55)], &[110, 25, 55]);
    assert_eq!(3, weighted.len());
    assert_eq!(("title".to_string(), 15), weighted[0]);
    assert_eq!(("type".to_string(), 14), weighted[1]);
    assert_eq!(("brand".to_string(), 13), weighted[2]);

    // same weights
    let weighted = process(vec![sf("title", 15), sf("brand", 15), sf("type", 15)], &[15, 15, 15]);
    assert_eq!(vec![("title".to_string(), 15), ("brand".to_string(), 15), ("type".to_string(), 15)], weighted);

    // same weights large
    let weighted = process(vec![sf("title", 800), sf("brand", 800), sf("type", 800)], &[800, 800, 800]);
    assert_eq!(vec![("title".to_string(), 15), ("brand".to_string(), 15), ("type".to_string(), 15)], weighted);

    // weights desc ordered but exceed max weight
    let weighted = process(vec![sf("title", 603), sf("brand", 602), sf("type", 601)], &[603, 602, 601]);
    assert_eq!(vec![("title".to_string(), 15), ("brand".to_string(), 14), ("type".to_string(), 13)], weighted);

    // number of fields > 15 (must cap least important fields to weight 0)
    let raw: Vec<_> = (0..17).map(|i| sf(&format!("field{}", 17 - i), 17 - i)).collect();
    let weights: Vec<u32> = (0..17).map(|i| 17 - i as u32).collect();
    let weighted = process(raw, &weights);
    assert_eq!(("field3".to_string(), 1), weighted[14]);
    assert_eq!(("field2".to_string(), 0), weighted[15]);
    assert_eq!(("field1".to_string(), 0), weighted[16]);

    // when weights are not given
    let raw: Vec<_> = (0..17).map(|i| sf(&format!("field{}", 17 - i), 0)).collect();
    let weighted = process(raw, &[]);
    assert_eq!(("field3".to_string(), 1), weighted[14]);
    assert_eq!(("field2".to_string(), 0), weighted[15]);
    assert_eq!(("field1".to_string(), 0), weighted[16]);

    env.drop_collection("coll1");
''')

_port("CopyDocHelper", r'''
    let src = parse(r#"{"baz": {"name": "John"}, "foo.bar": 12345}"#);
    let dst = ts_search::highlight::copy_highlight_doc(["foo.bar", "baz", "not-found"], true, src.as_object().unwrap());
    assert_eq!(2, dst.len());
    assert!(dst.contains_key("baz"));
    assert!(dst.contains_key("foo.bar"));

    // when both nested & flattened forms are present, copy only flat form for collection without nesting enabled
    let src = parse(r#"{"baz": {"name": "John"}, "baz.name": "John"}"#);
    let dst = ts_search::highlight::copy_highlight_doc(["baz.name"], false, src.as_object().unwrap());
    assert_eq!(1, dst.len());
    assert!(dst.contains_key("baz.name"));
''')

_port("PopulateIncludeExcludeFields", r'''
    let env = Env::new();
    let schema_json = parse(r#"{
        "name": "Products",
        "fields": [
            {"name": "product_id", "type": "string"},
            {"name": "product_name", "type": "string", "infix": true},
            {"name": "product_description", "type": "string"},
            {"name": "product_embedding", "type":"float[]", "embed":{"from": ["product_description"], "model_config": {"model_name": "ts/e5-small"}}},
            {"name": "rating", "type": "int32"}
        ]
    }"#);
    env.set_model_dir(test_models_dir());
    let collection_create_op = env.create_collection_json(schema_json.clone());
    assert!(collection_create_op.ok(), "{}", collection_create_op.error());
    for doc in [
        r#"{"product_id": "product_a", "product_name": "shampoo", "product_description": "Our new moisturizing shampoo is perfect for those with dry or damaged hair.", "rating": "2"}"#,
        r#"{"product_id": "product_b", "product_name": "soap", "product_description": "Introducing our all-natural, organic soap bar made with essential oils and botanical ingredients.", "rating": "4"}"#,
    ] {
        let add_op = collection_create_op.get().add(doc);
        assert!(add_op.ok(), "{}", add_op.error());
    }
    let products_coll = collection_create_op.get();
    let schema = products_coll.c.schema();
    let output_include_fields = ts_engine::prune::expand(&strs(&["product_*"]), &schema.fields, schema.enable_nested_fields, false);
    for item in ["product_id", "product_name", "product_description", "product_embedding"] {
        assert!(output_include_fields.contains(item), "{item}");
    }
''')

EDITS.append(("MixedFieldUnicodeHighlight", """    std::vector<std::pair<std::string, std::string>> orders = {
        {"field1,field2", "true"}, ["field2,field1", "true"],
        ["field2", "true"], ["field1,field2", "false"]
    };""", """    let orders = [("field1,field2", "true"), ("field2,field1", "true"), ("field2", "true"), ("field1,field2", "false")];"""))
EDITS.append(("MixedFieldUnicodeHighlight", "(order.first).into()", "(order.0).into()"))
EDITS.append(("MixedFieldUnicodeHighlight", "(order.second).into()", "(order.1).into()"))

EDITS.append(("StoreFalseNonOptionalFieldSurvivesRestart", "    assert!(coll != None);\n", ""))

EDITS.append(("IgnoreUnresolvedDollarQueryByFields", "if op.ok() { result = parse(&output); }", "if op.ok() { *result = parse(&output); }"))
EDITS.append(("IgnoreUnresolvedDollarQueryByFields", "for hit in result[\"hits\"].iter() {values.push_back(hit[\"document\"][\"id\"].s()); }",
              "for hit in result[\"hits\"].as_array().unwrap() {values.push(hit[\"document\"][\"id\"].s()); }"))
EDITS.append(("IgnoreUnresolvedDollarQueryByFields", "if (validation).to_string() != \"default\" { params[\"validate_field_names\"] = validation; }",
              "if *validation != \"default\" { params.insert(\"validate_field_names\".to_string(), validation.to_string()); }"))

EDITS.append(("NestedFieldSingleTokenSnippetTruncation", "std::transform(token_str.begin(), token_str.end(), token_str.begin(), ::tolower);", "token_str = token_str.to_lowercase();"))
EDITS.append(("NestedFieldSingleTokenSnippetTruncation", "assert!((snippet_len) < (full_desc_len * 0.2));", "assert!((snippet_len as f64) < (full_desc_len as f64 * 0.2));"))
EDITS.append(("NestedFieldSingleTokenSnippetTruncation", """        let mut full_desc_end = (full_description.substr(std::max(0, full_desc_len - 100))).to_string();
        let mut snippet_end = (snippet.substr(std::max(0, snippet_len - 100))).to_string();
        if snippet_end == full_desc_end && snippet_len > full_desc_len * 0.5 {
            FAIL() << "Snippet ends with same text as full description and is > 50% of full length. "
                   << "This definitively indicates the bug. Snippet length: " << snippet_len 
                   << ", Full length: " << full_desc_len << ". Snippet: " << snippet;
        }""", """        let full_desc_end = &full_description[full_desc_len.saturating_sub(100)..];
        let snippet_end = &snippet[snippet_len.saturating_sub(100)..];
        if snippet_end == full_desc_end && (snippet_len as f64) > full_desc_len as f64 * 0.5 {
            panic!("Snippet ends with same text as full description and is > 50% of full length. This definitively indicates the bug. Snippet length: {snippet_len}, Full length: {full_desc_len}. Snippet: {snippet}");
        }"""))

EDITS.append(("ConjunctiveNumericNotEqualsShouldMatchExpectedResults", "for (let mut i = 0; i < 4000; i++, doc_id++) {", "for i in 0..4000i64 {"))
EDITS.append(("ConjunctiveNumericNotEqualsShouldMatchExpectedResults", """        doc["product_store"] = json!(i);
        doc["product_publish_date_timestamp"] = json!(1770866200i64);
        assert!(coll.add(doc.dump()).ok());
    }""", """        doc["product_store"] = json!(i);
        doc["product_publish_date_timestamp"] = json!(1770866200i64);
        assert!(coll.add(doc.dump()).ok());
        doc_id += 1;
    }"""))
EDITS.append(("ConjunctiveNumericNotEqualsShouldMatchExpectedResults", "if value < 4000 {", "if *value < 4000 {"))
EDITS.append(("ConjunctiveNumericNotEqualsShouldMatchExpectedResults", "doc[\"id\"] = json!((doc_id++).to_string());", "doc[\"id\"] = json!((doc_id).to_string()); doc_id += 1;"))

EDITS.append(("NestedFieldSingleTokenSnippetTruncation", 'doc1["experiences"].push_back(exp1);', 'doc1["experiences"].push_back(exp1.clone());'))
EDITS.append(("IgnoreUnresolvedDollarQueryByFields", "let mut params = base;", "let mut params = base.clone();"))
EDITS.append(("IgnoreUnresolvedDollarQueryByFields", "let mut params = prefix_params;", "let mut params = prefix_params.clone();"))
EDITS.append(("ConjunctiveNumericNotEqualsShouldMatchExpectedResults", 'assert_eq!(expected_found, res_obj["found"].i());', 'assert_eq!(expected_found as i64, res_obj["found"].i());'))
EDITS.append(("HighlightTokenSettingsAndFacetPrefixes", '"collection_indexed", "collection_separator"].iter() {', '"collection_indexed", "collection_separator"] {'))

_port("HighlightSkippedSymbolsAndTypoBoundaries", r"""
    let env = Env::new();
    let schema = parse(r#"{"name":"highlight_boundaries","fields":[
        {"name":"field1","type":"string","stem":true},
        {"name":"text","type":"string","facet":true}]}"#);
    let created = env.create_collection_json(schema.clone());
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    // (text, query, token, marked)
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        ("Kü-che, next", "Küche", "Kü-che", "<mark>Kü-che</mark>, next"),
        ("hello Kü---che, next", "Küche", "Kü---che", "hello <mark>Kü---che</mark>, next"),
        ("K-üche", "Küche", "K-üche", "<mark>K-üche</mark>"),
        ("Kü-che", "Kü", "Kü", "<mark>Kü</mark>-che"),
        ("a中-che", "a中", "a中", "<mark>a中</mark>-che"),
        ("a𐐀-che", "a𐐀", "a𐐀", "<mark>a𐐀</mark>-che"),
        ("samsun", "smsu", "samsun", "<mark>samsun</mark>"),
        ("samsung", "smsu", "samsung", "<mark>samsung</mark>"),
        ("samsungx", "smsu", "sams", "<mark>sams</mark>ungx"),
        ("samsuné", "smsu", "samsuné", "<mark>samsuné</mark>"),
        ("samsun中", "smsu", "samsun中", "<mark>samsun中</mark>"),
        ("samsun😀", "smsu", "samsun😀", "<mark>samsun😀</mark>"),
    ];
    for (i, (text, query, token, marked)) in cases.into_iter().enumerate() {
        let doc = json!({"id": i.to_string(), "field1": "Something", "text": text});
        assert!(collection.add(doc.dump()).ok());
        let mut params = params(&[("collection", "highlight_boundaries"), ("q", query), ("query_by", "field1,text"),
                                  ("filter_by", &format!("id:={i}")), ("highlight_full_fields", "text"), ("num_typos", "2")]);
        let embedded = json!({});
        let mut result_json = String::new();
        let search = env.do_search_into(&mut params, &embedded, &mut result_json);
        assert!(search.ok(), "{}", search.error());
        let result = parse(&result_json);
        assert_eq!(1, result["hits"].size(), "{text}");
        let hit = result["hits"][0].clone();
        assert_eq!(1, hit["highlights"].size(), "{text}");
        for highlight in [hit["highlight"]["text"].clone(), hit["highlights"][0].clone()] {
            assert_eq!(json!([token]), highlight["matched_tokens"], "{text}");
            assert_eq!(marked, highlight["snippet"], "{text}");
            assert_eq!(marked, highlight["value"], "{text}");
        }
    }
""")
