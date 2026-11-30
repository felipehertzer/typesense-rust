"""Hand edits of the numeric_range_trie_test draft."""
EDITS = []

CPP_RULES = [
    (r"auto (\w+) = new NumericTrie\([^)]*\);\s*std::unique_ptr<NumericTrie> \w+\(\1\);", r"auto \1 = NumericTrie::new();"),
    (r"uint32_t\* ids = nullptr;", "std::vector<uint32_t> ids;"),
    (r"\btrie->", "trie."),
    (r"\n[ \t]*std::unique_ptr<uint32_t\[\]> \w+\(ids\);", ""),
    (r"\breset\(ids, ids_length\);", "reset(&mut ids, &mut ids_length);"),
]

import re as _re

def _pairs(m):
    rows = _re.findall(r"[\[{]\s*(-?\w+)\s*,\s*(\w+)\s*[\]}]", m.group(2))
    return "let mut " + m.group(1) + ": Vec<(i64, u32)> = vec![" + ", ".join(f"({a}, {b})" for a, b in rows) + "];"

RS_RULES = [
    (r"(?s)std::vector<std::pair<u?int(?:32|64)_t, uint32_t>> (\w+) = \{(.*?)\n\s*\};", _pairs),
    (r"let mut ids: Vec<i64> = vec!\[\];", "let mut ids: Vec<u32> = vec![];"),
    (r"(?s)pairs = vec!\[\s*((?:strs\(&\[[^\]]*\]\),?\s*)+)\];", lambda m: "pairs = vec![" + ", ".join("(" + a + ", " + b + ")" for a, b in _re.findall(r"strs\(&\[(-?\w+), (\w+)\]\)", m.group(1))) + "];"),
    (r"for i in 0\.\.ids_length \{", "for i in 0..ids_length as usize {"),
    (r"\n[ \t]*ids_guard\.reset\(ids\);", ""),
    (r"let mut ids_length = 0;", "let mut ids_length = 0u32;"),
    (r"let mut expected: Vec<i64> =", "let mut expected: Vec<u32> ="),
    (r"expected = vec!\[\];", "expected = Vec::<u32>::new();"),
    (r"assert_eq!\(expected\.size\(\), ids_length\)", "assert_eq!(expected.size() as u32, ids_length)"),
    (r"\btrie\.search_equal_to\(([^,()]+), ids, ids_length\)", r"trie.search_equal_to_ids(\1, &mut ids, &mut ids_length)"),
    (r"\btrie\.(search_range|search_greater_than|search_less_than)\((.*), ids, ids_length\)", r"trie.\1(\2, &mut ids, &mut ids_length)"),
    (r"\btrie\.(insert|remove)\(pair\.first, pair\.second\)", r"trie.\1(pair.0 as i64, pair.1)"),
]
