"""Hand edits of the natural_language_search_model_test draft: (test, old, new), or (test, None, port) for a whole test."""

# v31's statics become calls on the test's own model (`nlsm`, made by `setup()`).
CPP_RULES = [
    (r"NaturalLanguageSearchModel::", "nlsm."),
]
RS_RULES = [
    (r"(?s)for\(const char\* (\w+) : (\[.*?\])\) \{", r"for \1 in \2 {"),
    (r"nlsm\.generate_search_params\(([^,()]+), ([^,()]+), ([^,()]+)\)", r"nlsm.generate_search_params(&\1, &\2, \3.clone())"),
    (r"nlsm\.validate_model\((\w+)\)", r"nlsm.validate_model(\1.clone())"),
    # nlohmann's `==` compares a float with an integer by value.
    (r'(\["(?:temperature|topP)"\]), (\d+)\)', r"\1, \2.0)"),
]
EDITS = []
