"""Hand edits of the collection_faceting_test draft: (test, old, new), or (test, None, port) for a whole test."""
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
    ("FhashInt64MapTest", None, """
#[test]
#[ignore = "n/a: v31 facet_index_t internals (fhash int64 map); see not_applicable.tsv"]
fn FhashInt64MapTest() {}
"""),
]
EDITS += [
    ("FacetParseTest", """    mixed_facets_ptr.clear();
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

# Intentional deviation (crates/ts-search/src/text.rs): prefix candidates of equal frequency are ordered
# by term. For `color:b` (no default sorting field, so a term ranks by its document count) the candidates are `blue`
# (22 documents) and four terms of 11: v31 keeps `barrel`, `baikal`, `ball` in the pop order of its trie walk's heap,
# here `baikal`, `ball`, `banana`, so `banana yellow` is a fifth value (`barrel blue` comes with `blue`).
EDITS += [
    ("FacetQueryTest", """    assert_eq!(4 as usize, results["facet_counts"][0]["counts"].size()); // 4 is default candidate size""",
     """    // Deviation: candidates of equal frequency in term order (v31: its trie walk's heap order), see the hand file.
    assert_eq!(5 as usize, results["facet_counts"][0]["counts"].size());"""),
]
