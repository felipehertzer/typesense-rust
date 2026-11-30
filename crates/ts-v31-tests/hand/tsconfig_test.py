"""Hand edits of the tsconfig_test draft: (test, old, new), or (test, None, port) for a whole test."""

CPP_RULES = [
    (r"(?m)^\s*RestoreMaxQueryLengthEnv restore;\n", ""),
    (r"(?m)^\s*SCOPED_TRACE\([^;]*\);\n", ""),
    (r"ConfigImpl (\w+);", r"auto \1 = ConfigImpl::new();"),
    (r"cmdline::parser (\w+);", r"auto \1 = Parser::default();"),
    (r'const std::string ini_path = "/tmp/typesense_write_priority_config.ini";',
     r'auto ini_path = test_file("typesense_write_priority_config.ini");'),
    (r"std::ofstream\((\w+)\) << ([^;]+);", r"std::fs::write(&\1, \2).unwrap();"),
    (r"\(char\*\)", ""),
    (r"std::vector<char\*> (\w+) = get_argv\(", r"auto \1 = get_argv("),
]
RS_RULES = [
    # Argument lists that mix literals and built strings.
    (r"strs\(&\[([^\[\]]*?format!\([^\[\]]*?)\]\)", r"svec![\1]"),
    (r"(\w+) = vec!\[([^\[\]]*?format!)", r"\1 = svec![\2"),
    (r"get_argv\((\w+)\)", r"get_argv(&\1)"),
    (r"(\w+)\.data\(\)", r"&\1"),
    (r"init_cmdline_options\((\w+),", r"init_cmdline_options(&mut \1,"),
    (r"load_config_(file|cmd_args)\((\w+)\)", r"load_config_\1(&\2)"),
    (r"std::numeric_limits<uint64_t>::max\(\)", "u64::MAX"),
    (r"nlohmann::json\(([^()]*)\)", r"json!(\1)"),
    (r"json!\((\d{10,})\)", r"json!(\1i64)"),
    (r"for (\w+) in \{([^{}]*)\}\.iter\(\)", r"for \1 in [\2]"),
    (r"\*\(([\w.()]+?)\.begin\(\)\)", r"*\1.iter().next().unwrap()"),
]
EDITS = []
