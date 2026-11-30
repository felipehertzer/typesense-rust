//! v31 `test/facet_index_test.cpp`, ported (see `src/lib.rs`): v31's `facet_index_t` field is the engine's
//! `ts_index::facets::FacetField` (value ids per document; a value's count is `occurrences`, which is also the
//! count v31's ordered multiset keeps).

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_index::facets::FacetField;

/// v31 `insert(field, fvalue_to_seq_ids, …)` of one value for `seq_ids`.
fn insert_batch(findex: &mut FacetField, fvalue: &str, seq_ids: &[u32]) {
    for &s in seq_ids {
        findex.insert(s, &[fvalue.to_string()]);
    }
}
#[test]
fn FacetValueDeletionString() {
    let mut findex = FacetField::default();
    let v: String = "nike".to_string();
    insert_batch(&mut findex, &v, &[0, 1, 2]);
    assert_eq!(3, findex.occurrences(&v));

    findex.remove(0);
    findex.remove(1);
    assert_eq!(1, findex.occurrences(&v));

    findex.remove(2);
    assert_eq!(0, findex.occurrences(&v));
    assert_eq!(0, findex.num_values());
}

#[test]
fn FacetValueDeletionOfLongString() {
    let mut findex = FacetField::default();
    let v: String = "a".repeat(300)[..255].to_string();
    insert_batch(&mut findex, &v, &[0, 1, 2]);
    assert_eq!(3, findex.occurrences(&v));

    findex.remove(0);
    findex.remove(1);
    assert_eq!(1, findex.occurrences(&v));

    findex.remove(2);
    assert_eq!(0, findex.occurrences(&v));
    assert_eq!(0, findex.num_values());
}

#[test]
fn FacetValueDeletionFloat() {
    let mut findex = FacetField::default();
    let v: String = "99.95".to_string();
    insert_batch(&mut findex, &v, &[0, 1, 2]);
    assert_eq!(3, findex.occurrences(&v));

    findex.remove(0);
    findex.remove(1);
    assert_eq!(1, findex.occurrences(&v));

    findex.remove(2);
    assert_eq!(0, findex.occurrences(&v));
    assert_eq!(0, findex.num_values());
}

#[test]
fn FacetCountIteratorSurvivesRepeatedUpdatesAndReorders() {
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
}
