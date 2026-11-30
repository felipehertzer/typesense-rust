"""Hand edits of the vector_query_ops_test draft."""
EDITS = []

CPP_RULES = [
    (r"vector_query_t (\w+);", r"auto \1 = vector_query_t::default();"),
]

RS_RULES = [
    # No collection (`nullptr`): the parse alone.
    (r"parse_vector_query_str\((\"[^\"]*\"), vector_query, (true|false), None, ", r"parse_vector_query_str(\1, &mut vector_query, \2, (), "),
    (r"assert_eq!\(fvs\[i\], vector_query\.values\[i\]\);", "assert_eq!(fvs[i] as f32, vector_query.values[i]);"),
]
