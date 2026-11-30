"""Hand edits of the collection_optimized_faceting_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

EDITS += [
    ("FacetParseTest", """    std::vector<facet*> mixed_facets_ptr;
    for f in mixed_facets.iter() {
        mixed_facets_ptr.push_back(&f);
    }

    std::sort(mixed_facets_ptr.begin(), mixed_facets_ptr.end(), [](const facet* f1, const facet* f2) {
        return f1.field_name < f2.field_name;
    });
""", """    let mut mixed_facets_ptr: Vec<&Facet> = mixed_facets.iter().collect();
    mixed_facets_ptr.sort_by(|f1, f2| f1.field_name.cmp(&f2.field_name));
"""),
]

# Intentional deviation from v31: every `facet_strategy` counts like `exhaustive`. v31's `top_values` (the value
# index) keeps stats sum/avg/total_values for the top values only, breaks ties at the `max_facet_values` cut in
# insertion order, and samples only values held by more than 300 documents.
DEV = "// Deviation: `top_values` counts like `exhaustive` here (v31's value index).\n    "
EDITS += [
    ("FacetCounts", '''    assert_float_eq(7.812, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(0, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(9.9989996, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(7.812, results["facet_counts"][0]["stats"]["sum"].f());''',
     DEV + '''assert_float_eq(4.880199885368347, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(0, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(9.99899959564209, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(24.400999426841736, results["facet_counts"][0]["stats"]["sum"].f());'''),
    ("StringFacetsCountListOrderTest", '''    assert_eq!("The Shawshank Redemption", results["facet_counts"][0]["counts"][1]["value"].s());''',
     DEV + '''assert_eq!("The Godfather", results["facet_counts"][0]["counts"][1]["value"].s());'''),
    ("ValueIndexStatsMinMax", '''    assert_eq!("9.3", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("9.2", results["facet_counts"][0]["counts"][1]["value"].s());''',
     DEV + '''assert_eq!("9", results["facet_counts"][0]["counts"][0]["value"].s());
    assert_eq!("9.3", results["facet_counts"][0]["counts"][1]["value"].s());'''),
    ("ValueIndexStatsMinMax", '''    assert_float_eq(9.25, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(8.800000190734863, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(9.300000190734863, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(18.5, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(2, results["facet_counts"][0]["stats"]["total_values"].i());''',
     DEV + '''assert_float_eq(9.039999961853027, results["facet_counts"][0]["stats"]["avg"].f());
    assert_float_eq(8.800000190734863, results["facet_counts"][0]["stats"]["min"].f());
    assert_float_eq(9.300000190734863, results["facet_counts"][0]["stats"]["max"].f());
    assert_float_eq(45.19999980926514, results["facet_counts"][0]["stats"]["sum"].f());
    assert_float_eq(5, results["facet_counts"][0]["stats"]["total_values"].i());'''),
    ("SampleFacetCounts", '''    assert!((res["facet_counts"][0]["counts"][1]["count"].i()) >= (200));''',
     DEV + '''// Every 20th match sampled and scaled: 9 blue samples (255 blue documents in all; v31 estimates only values
    // held by more than 300 documents).
    assert_eq!(180, res["facet_counts"][0]["counts"][1]["count"].i());'''),
]
# The slope case of `SampleFacetCounts` needs no edit: a wildcard search without filter counts exactly under
# `top_values`, as v31 reads its value index's own counts (crates/ts-engine/src/facets.rs `uses_value_index`).

# Intentional deviation (crates/ts-search/src/text.rs): prefix candidates of equal frequency are ordered
# by term. For `color:b` (no default sorting field, so a term ranks by its document count) the candidates are `blue`
# (22 documents) and four terms of 11: v31 keeps `barrel`, `baikal`, `ball` in the pop order of its trie walk's heap,
# here `baikal`, `ball`, `banana`, so `banana yellow` is a fifth value (`barrel blue` comes with `blue`).
EDITS += [
    ("FacetQueryTest", """    assert_eq!(4 as usize, results["facet_counts"][0]["counts"].size()); // 4 is default candidate size""",
     """    // Deviation: candidates of equal frequency in term order (v31: its trie walk's heap order), see the hand file.
    assert_eq!(5 as usize, results["facet_counts"][0]["counts"].size());"""),
]
