"""Hand edits of the geo_filtering_old_test draft: (test, old, new), or (test, None, port) for a whole test."""

CPP_RULES = []
RS_RULES = [
    (r"json!\(\{(-?[\d.]+), (-?[\d.]+)\}\)", r"json!([\1, \2])"),
]
EDITS = []
