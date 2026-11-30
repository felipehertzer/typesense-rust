"""Hand edits of the collection_all_fields_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

EDITS += [
    # `std::string doc_json = R"(…)";` then reassigned: one string type throughout.
    ("IndexDocsWithoutSchema", '}"#.to_string();', '}"#;'),
    # `std::string("updated ") + std::to_string(StringUtils::hash_wy(…))`.
    ("ShouldBeAbleToUpdateSchemaDetectedDocs", 'json!("updated " + (hash_wy(&i_str)).to_string())', 'json!(format!("updated {}", hash_wy(&i_str)))'),
    ("ShouldBeAbleToUpdateSchemaDetectedDocs", 'json!("upserted " + (hash_wy(&i_str)).to_string())', 'json!(format!("upserted {}", hash_wy(&i_str)))'),
]
# `fields_json.emplace_back(all_field)` copies in C++.
EDITS.append(("JsonFieldsToFieldsConversion", "fields_json.emplace_back(all_field);", "fields_json.emplace_back(all_field.clone());"))

# Disabled in v31 (which fails it): the Rust server keeps a rejected document's keys out of the schema (deviation); the
# counts include the `int_2` the test's own first document adds.
EDITS += [
    ("DISABLED_SchemaUpdateShouldBeAtomicForAllFields",
     '#[ignore = "disabled in v31"]\nfn DISABLED_SchemaUpdateShouldBeAtomicForAllFields() {\n',
     'fn DISABLED_SchemaUpdateShouldBeAtomicForAllFields() {\n'
     '    // Disabled in v31, which fails it: a rejected document leaves its new keys in the schema. The Rust server keeps\n'
     '    // them out (deviation, engine test `a_rejected_document_adds_no_field_to_the_schema`). The test\'s counts leave\n'
     '    // out the `int_2` its own first document adds; the counts below include it.\n'),
    ("DISABLED_SchemaUpdateShouldBeAtomicForAllFields",
     '    assert_eq!(2 as usize, coll1.get_fields().size());\n    assert_eq!(1 as usize, coll1.get_sort_fields().size());\n    assert_eq!(0 as usize, coll1._get_index()._get_search_index().size());\n    assert_eq!(1 as usize, coll1._get_index()._get_numerical_index().size());\n\n    env.drop_collection("coll1");',
     '    assert_eq!(3 as usize, coll1.get_fields().size());\n    assert_eq!(2 as usize, coll1.get_sort_fields().size());\n    assert_eq!(0 as usize, coll1._get_index()._get_search_index().size());\n    assert_eq!(2 as usize, coll1._get_index()._get_numerical_index().size());\n\n    env.drop_collection("coll1");'),
    ("DISABLED_SchemaUpdateShouldBeAtomicForAllFields",
     '    assert_eq!(1 as usize, coll1.get_fields().size());\n    assert_eq!(0 as usize, coll1.get_sort_fields().size());\n    assert_eq!(0 as usize, coll1._get_index()._get_search_index().size());\n    assert_eq!(0 as usize, coll1._get_index()._get_numerical_index().size());',
     '    // `.*` and the first document\'s `int_2`; nothing from the rejected one.\n    assert_eq!(2 as usize, coll1.get_fields().size());\n    assert_eq!(1 as usize, coll1.get_sort_fields().size());\n    assert_eq!(0 as usize, coll1._get_index()._get_search_index().size());\n    assert_eq!(1 as usize, coll1._get_index()._get_numerical_index().size());'),
]

# typesense#2653 (the pull request edits these tests the same way for `auto`; here `string*` too): a field declared
# `auto` or `string*` by its own name is replaced by the field a document resolves it to, not listed twice.
_DEV2653 = "// DEV typesense#2653: the declared `auto`/`string*` field is replaced by its resolved one (v31 lists both).\n    "
EDITS += [
    ("NormalFieldWithAutoType",
     'assert_eq!("city", schema[2].name);\n    assert_eq!(field_types::STRING, schema[2].type_);',
     _DEV2653 + 'assert_eq!(3 as usize, schema.size());\n    assert_eq!("city", schema[0].name);\n    assert_eq!(field_types::STRING, schema[0].type_);'),
    ("NormalFieldWithAutoType",
     'assert_eq!("publication_year", schema[3].name);\n    assert_eq!(field_types::INT64, schema[3].type_);',
     'assert_eq!("publication_year", schema[1].name);\n    assert_eq!(field_types::INT64, schema[1].type_);\n    assert_eq!("title", schema[2].name);\n    assert_eq!(field_types::STRING, schema[2].type_);'),
    ("AutoAndStringStarFieldsShouldAcceptNullValues",
     'assert_eq!(8 as usize, schema.size());\n\n    assert_eq!("bar_one", schema[4].name);\n    assert_eq!(field_types::STRING, schema[4].type_);\n\n    assert_eq!("baz_one", schema[5].name);\n    assert_eq!(field_types::BOOL, schema[5].type_);\n\n    assert_eq!("buzz", schema[6].name);\n    assert_eq!(field_types::INT64, schema[6].type_);\n\n    assert_eq!("foo", schema[7].name);\n    assert_eq!(field_types::STRING_ARRAY, schema[7].type_);',
     _DEV2653 + 'assert_eq!(6 as usize, schema.size());\n\n    assert_eq!("bar_one", schema[2].name);\n    assert_eq!(field_types::STRING, schema[2].type_);\n\n    assert_eq!("baz_one", schema[3].name);\n    assert_eq!(field_types::BOOL, schema[3].type_);\n\n    assert_eq!("buzz", schema[4].name);\n    assert_eq!(field_types::INT64, schema[4].type_);\n\n    assert_eq!("foo", schema[5].name);\n    assert_eq!(field_types::STRING_ARRAY, schema[5].type_);'),
    ("SearchStringifiedField",
     'assert_eq!("department", schema[4].name);\n    assert_eq!(field_types::STRING, schema[4].type_);',
     _DEV2653 + 'assert_eq!(4 as usize, schema.size());\n    assert_eq!("department", schema[3].name);\n    assert_eq!(field_types::STRING, schema[3].type_);'),
]
