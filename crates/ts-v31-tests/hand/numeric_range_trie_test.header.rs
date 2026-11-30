//! v31 `test/numeric_range_trie_test.cpp`, ported (see `src/lib.rs`): v31's `NumericTrie` is the Rust numeric
//! index `ts_index::numeric::NumField` (one per numeric field), searched by value or range.

#![allow(non_snake_case, unused_mut, unused_variables, unused_assignments, unused_parens, noop_method_call, dead_code, clippy::all)]

use std::ops::Bound;
use ts_index::numeric::NumField;
use ts_v31_tests::*;

/// `NumericTrie` with v31's names: ids come back sorted, as v31's.
#[derive(Default)]
struct NumericTrie(NumField);

/// `NumericTrie::iterator_t` of `search_equal_to(value)`.
struct NumIter {
    ids: Vec<u32>,
    at: usize,
    is_valid: bool,
    seq_id: u32,
}

impl NumIter {
    fn new(ids: Vec<u32>) -> Self {
        let mut it = NumIter { ids, at: 0, is_valid: false, seq_id: 0 };
        it.reset();
        it
    }
    fn next(&mut self) {
        self.at += 1;
        self.sync();
    }
    fn reset(&mut self) {
        self.at = 0;
        self.sync();
    }
    /// `skip_to(id)`: the first id at or past `id`.
    fn skip_to(&mut self, id: u32) {
        while self.at < self.ids.len() && self.ids[self.at] < id {
            self.at += 1;
        }
        self.sync();
    }
    fn sync(&mut self) {
        self.is_valid = self.at < self.ids.len();
        if self.is_valid {
            self.seq_id = self.ids[self.at];
        }
    }
}

impl NumericTrie {
    fn new() -> Self {
        Self::default()
    }
    fn insert(&mut self, value: i64, seq_id: u32) {
        self.0.insert(value, seq_id);
    }
    fn remove(&mut self, value: i64, seq_id: u32) {
        self.0.remove(value, seq_id);
    }
    fn out(r: ts_engine::RoaringBitmap, ids: &mut Vec<u32>, ids_length: &mut u32) {
        *ids = r.iter().collect();
        *ids_length = ids.len() as u32;
    }
    fn search_range(&self, lo: i64, lo_incl: bool, hi: i64, hi_incl: bool, ids: &mut Vec<u32>, ids_length: &mut u32) {
        let lo = if lo_incl { Bound::Included(lo) } else { Bound::Excluded(lo) };
        let hi = if hi_incl { Bound::Included(hi) } else { Bound::Excluded(hi) };
        Self::out(self.0.range(lo, hi), ids, ids_length);
    }
    fn search_greater_than(&self, v: i64, incl: bool, ids: &mut Vec<u32>, ids_length: &mut u32) {
        let lo = if incl { Bound::Included(v) } else { Bound::Excluded(v) };
        Self::out(self.0.range(lo, Bound::Unbounded), ids, ids_length);
    }
    fn search_less_than(&self, v: i64, incl: bool, ids: &mut Vec<u32>, ids_length: &mut u32) {
        let hi = if incl { Bound::Included(v) } else { Bound::Excluded(v) };
        Self::out(self.0.range(Bound::Unbounded, hi), ids, ids_length);
    }
    fn search_equal_to_ids(&self, v: i64, ids: &mut Vec<u32>, ids_length: &mut u32) {
        Self::out(self.0.get(v), ids, ids_length);
    }
    fn search_equal_to(&self, v: i64) -> NumIter {
        NumIter::new(self.0.get(v).iter().collect())
    }
}

/// The test's `reset(ids, ids_length)`.
fn reset(ids: &mut Vec<u32>, ids_length: &mut u32) {
    ids.clear();
    *ids_length = 0;
}
