"""Hand edits of the collection_schema_change_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

def _block(tests, why):
    for t in tests:
        EDITS.append((t, f"#[test]\nfn {t}() {{", f"#[test]\n#[ignore = \"blocked: {why}\"]\nfn {t}() {{"))

EDITS += [
    # `auto& vec_index = …->_get_vector_index();` is a live reference in C++; the harness hands out a copy.
    ("EmbeddingFieldAlterDropTest", "    assert!(schema_change_op.ok(), \"{}\", schema_change_op.error());\n    assert_eq!(0 as usize, vec_index.size());",
     "    assert!(schema_change_op.ok(), \"{}\", schema_change_op.error());\n    vec_index = coll._get_index()._get_vector_index();\n    assert_eq!(0 as usize, vec_index.size());"),
]
# `ASSERT_TRUE(coll != nullptr)`: `get()` already panicked on a failed create.
EDITS.append(("DropObjectFieldWithSimilarPrefix", "assert!(coll != None);", "// `coll != nullptr`: `get()` above fails on a failed create."))

# typesense#2653 (the pull request edits AddNewFieldsToCollection the same way; here `string*` and alter too): a field
# declared `auto` or `string*` by its own name is replaced by the field a document resolves it to, not listed twice.
EDITS += [
    ("AddNewFieldsToCollection", "assert_eq!(12 as usize, coll1.get_fields().size());",
     "// DEV typesense#2653: the resolved `auto` field replaces its declaration (v31 lists both).\n    assert_eq!(11 as usize, coll1.get_fields().size());"),
    ("AddNewFieldsToCollection", 'assert_eq!(12 as usize, collection_meta["fields"].size());',
     'assert_eq!(11 as usize, collection_meta["fields"].size());'),
] + [
    (t,
     "assert_eq!(2 as usize, coll1.get_fields().size());\n    assert_eq!(1 as usize, coll1.get_dynamic_fields().size());",
     "// DEV typesense#2653: the resolved field replaces its `string*`/`auto` declaration (v31 lists both).\n    assert_eq!(1 as usize, coll1.get_fields().size());\n    assert_eq!(0 as usize, coll1.get_dynamic_fields().size());")
    for t in ["ChangeFromStringStarToAutoField", "ChangeFromPrimitiveToDynamicField", "ChangeFromPrimitiveToAutoField"]
]
