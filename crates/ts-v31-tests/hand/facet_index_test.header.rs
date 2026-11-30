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
