"""Hand edits of the facet_index_test draft: ported over `ts_index::facets::FacetField`; the high-cardinality
cut-off is n/a (not_applicable.tsv)."""
EDITS = []

def _port(name, body):
    EDITS.append((name, None, "#[test]\nfn " + name + "() {\n" + body.strip("\n") + "\n}\n"))

for name, value in [("FacetValueDeletionString", '"nike".to_string()'),
                    ("FacetValueDeletionOfLongString", '"a".repeat(300)[..255].to_string()'),
                    ("FacetValueDeletionFloat", '"99.95".to_string()')]:
    _port(name, f'''
    let mut findex = FacetField::default();
    let v: String = {value};
    insert_batch(&mut findex, &v, &[0, 1, 2]);
    assert_eq!(3, findex.occurrences(&v));

    findex.remove(0);
    findex.remove(1);
    assert_eq!(1, findex.occurrences(&v));

    findex.remove(2);
    assert_eq!(0, findex.occurrences(&v));
    assert_eq!(0, findex.num_values());
''')

_port("FacetCountIteratorSurvivesRepeatedUpdatesAndReorders", r'''
    let mut findex = FacetField::default();
    insert_batch(&mut findex, "adidas", &[0, 1]);
    insert_batch(&mut findex, "nike", &[2]);
    assert_eq!(2, findex.occurrences("adidas"));
    assert_eq!(1, findex.occurrences("nike"));

    // Reinserting the same facet value.
    insert_batch(&mut findex, "nike", &[3, 4, 5]);
    assert_eq!(4, findex.occurrences("nike"));

    findex.remove(2);
    assert_eq!(3, findex.occurrences("nike"));

    findex.remove(0);
    assert_eq!(1, findex.occurrences("adidas"));

    insert_batch(&mut findex, "adidas", &[6, 7]);
    assert_eq!(3, findex.occurrences("adidas"));
''')
