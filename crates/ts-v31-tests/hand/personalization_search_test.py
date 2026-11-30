"""Hand edits of the draft: (test, old, new), or (test, None, port) for a whole test.

The static `PersonalizationModelManager::…` and `PersonalizationModel::…` are the test server's
(`env.personalization_manager()`, `personalization_model(&env)`); `test/resources/models.tar.gz` is
`get_onnx_model_archive()`."""

CPP_RULES = [
    (r"PersonalizationModelManager::", "env.personalization_manager()."),
    (r"PersonalizationModel (\w+)\((\w+)\);", r"auto \1 = personalization_model(&env).load(\2);"),
    (r"PersonalizationModel::", "personalization_model(&env)."),
    (r"EmbedderManager::get_model_dir\(\)", "env.get_model_dir()"),
    (r"std::string archive_name = \"test/resources/models.tar.gz\";\s*std::ifstream archive_file\(archive_name, std::ios::binary\);\s*"
     r"std::string model_data\(\(std::istreambuf_iterator<char>\(archive_file\)\), std::istreambuf_iterator<char>\(\)\);\s*archive_file\.close\(\);",
     "auto model_data = get_onnx_model_archive();"),
    # Unused random generators.
    (r"\n[ \t]*std::random_device rd;\n[ \t]*std::mt19937 gen\(rd\(\)\);\n[ \t]*std::uniform_real_distribution<float> dis\([^;]*\);", ""),
]

# Shared by the personalization tests: the archive is bytes; the model calls take slices; model floats.
_COMMON_RS = [
    (r"\(get_(\w*)onnx_model_archive\(\)\)\.to_string\(\)", r"get_\1onnx_model_archive()"),
    (r"\badd_model\((\w+), ", r"add_model(&mut \1, "),
    (r"\badd_model\(&mut (\w+), ([^,()]+), (true|false)\)", r'add_model(&mut \1, \2, \3, "")'),
    (r"\bembedding_res_t (\w+) = ", r"let \1 = "),
    (r"\bstd::vector<embedding_res_t> (\w+) = ", r"let \1 = "),
    (r"\.((?:batch_)?embed_\w+)\((\w+), (\w+)\)", r".\1(&\2, &\3)"),
    (r"\.((?:batch_)?embed_\w+)\((\w+)\)", r".\1(&\2)"),
    (r"assert_float_eq\(&([^,]+), ", r"assert_model_float(\1, "),
    (r"get_document_from_store\(([\w.]+\(\)), (\w+)\)", r"get_document_from_store(\1, &mut \2, false)"),
]

RS_RULES = _COMMON_RS + [
    (r"vector_query_t (\w+);", r"let mut \1 = vector_query_t::default();"),
    (r"(?m)^(\s+)(personalization_(?!n_events)\w+),$", r"\1&\2,"),
    (r"(?m)^(\s+)vector_query,\n(\s+)filter_query,\n(\s+)is_wildcard_query\n", r"\1&mut vector_query,\n\2&mut filter_query,\n\3&mut is_wildcard_query\n"),
]
EDITS = []
