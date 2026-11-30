"""Hand edits of the stopwords_manager_test draft: (test, old, new), or (test, None, port) for a whole test."""

HANDLERS = "put_upsert_stopword|del_stopword"

CPP_RULES = [
    (r"std::shared_ptr<http_req> (\w+) = std::make_shared<http_req>\(\);", r"auto \1 = HttpReq::new();"),
    (r"std::shared_ptr<http_res> (\w+) = std::make_shared<http_res>\(nullptr\);", r"auto \1 = HttpRes::new();"),
    (r"(?m)^(\s*)(\w+) = std::make_shared<http_req>\(\);", r"\1\2 = HttpReq::new();"),
    (r"(?m)^(\s*)(\w+) = std::make_shared<http_res>\(nullptr\);", r"\1\2 = HttpRes::new();"),
    (r"(\w+)->params\[([^\]]+)\]\s*=\s*([^;]+);", r"\1.set_param(\2, \3);"),
    (r"\b(" + HANDLERS + r")\((\w+), (\w+)\)", r"\1(&env, &mut \2, &mut \3)"),
    (r"(\w+)->", r"\1."),
    (r"stopword_struct_t (\w+);", r"auto \1 = ts_engine::stopwords::StopwordSet::default();"),
    # The manager's sets live in the collection manager's store: its `dispose`/`init` around a restart are the restart's.
    (r"\n[ \t]*stopwordsManager\.(?:dispose|init)\([^;]*\);", ""),
]
RS_RULES = [
    (r"get_stopword\(([^,()]+), (\w+)\)", r"get_stopword(\1, &mut \2)"),
    # `x.find(k) != x.end()` / `== x.end()` on a map or a set.
    (r"([\w.\[\]\"-]+?)\.find\(([^()]*)\) != \1\.end\(\)", r"\1.contains_key_or(\2)"),
    (r"([\w.\[\]\"-]+?)\.find\(([^()]*)\) == \1\.end\(\)", r"!\1.contains_key_or(\2)"),
]
EDITS = []
