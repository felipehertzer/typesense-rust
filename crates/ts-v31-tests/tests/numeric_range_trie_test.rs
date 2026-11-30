//! v31 `test/numeric_range_trie_test.cpp`, ported (see `src/lib.rs`): v31's `NumericTrie` is the Rust numeric
//! index `ts_index::numeric::NumField` (one per numeric field), searched by value or range.

#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    dead_code,
    clippy::all
)]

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
#[test]
fn SearchRange() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut trie = NumericTrie::new();
    let mut pairs: Vec<(i64, u32)> = vec![
        (-0x03010101, 1),
        (-0x01010101, 5),
        (-32768, 43),
        (-24576, 35),
        (-16384, 32),
        (-8192, 8),
        (8192, 49),
        (16384, 56),
        (24576, 58),
        (32768, 91),
        (0x01010101, 53),
        (0x03010101, 12),
    ];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    let mut ids: Vec<u32> = vec![];
    let mut ids_length = 0u32;

    trie.search_range(32768, true, -32768, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, true, 32768, true, &mut ids, &mut ids_length);

    let mut expected: Vec<u32> = vec![8, 32, 35, 43, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, true, 32768, false, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43, 49, 56, 58];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, true, 0x01000000, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, true, 0x0101010101, true, &mut ids, &mut ids_length);

    expected = vec![8, 12, 32, 35, 43, 49, 53, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, true, 0, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, true, 0, false, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, false, 32768, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-0x01000000, true, 32768, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-0x0101010101, true, 32768, true, &mut ids, &mut ids_length);

    expected = vec![1, 5, 8, 32, 35, 43, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-0x01000000, true, 0x01000000, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-1, true, 32768, true, &mut ids, &mut ids_length);

    expected = vec![49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-1, false, 32768, true, &mut ids, &mut ids_length);

    expected = vec![49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-1, true, 0, true, &mut ids, &mut ids_length);
    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_range(-1, false, 0, false, &mut ids, &mut ids_length);
    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_range(8192, true, 32768, true, &mut ids, &mut ids_length);

    expected = vec![49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(8192, true, 0x01000000, true, &mut ids, &mut ids_length);

    expected = vec![49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(16384, true, 16384, true, &mut ids, &mut ids_length);

    assert_eq!(1, ids_length);
    assert_eq!(56, ids[0]);

    reset(&mut ids, &mut ids_length);
    trie.search_range(16384, true, 16384, false, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_range(16384, false, 16384, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_range(16383, true, 16383, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_range(8193, true, 16383, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, true, -8192, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-0x0101010101, true, -8192, true, &mut ids, &mut ids_length);

    expected = vec![1, 5, 8, 32, 35, 43];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(32768, true, 0x0101010101, true, &mut ids, &mut ids_length);

    expected = vec![12, 53, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
}

#[test]
fn SearchGreaterThan() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut trie = NumericTrie::new();
    let mut pairs: Vec<(i64, u32)> =
        vec![(-32768, 43), (-24576, 35), (-16384, 32), (-8192, 8), (8192, 49), (16384, 56), (24576, 58), (32768, 91)];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    let mut ids: Vec<u32> = vec![];
    let mut ids_length = 0u32;

    trie.search_greater_than(0, true, &mut ids, &mut ids_length);

    let mut expected: Vec<u32> = vec![49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(-1, false, &mut ids, &mut ids_length);

    expected = vec![49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(-1, true, &mut ids, &mut ids_length);

    expected = vec![49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(-24576, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(-32768, false, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(8192, true, &mut ids, &mut ids_length);

    expected = vec![49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(8192, false, &mut ids, &mut ids_length);

    expected = vec![56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(1000000, false, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(-0x01000000, false, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);

    pairs = vec![(0x01010101, 53), (0x03010101, 12)];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    trie.search_greater_than(0x01010101, true, &mut ids, &mut ids_length);

    expected = vec![12, 53];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);

    trie.search_greater_than(0x0101010101, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);
}

#[test]
fn SearchLessThan() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut trie = NumericTrie::new();
    let mut pairs: Vec<(i64, u32)> =
        vec![(-32768, 8), (-24576, 32), (-16384, 35), (-8192, 43), (8192, 49), (16384, 56), (24576, 58), (32768, 91)];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    let mut ids: Vec<u32> = vec![];
    let mut ids_length = 0u32;

    trie.search_less_than(0, true, &mut ids, &mut ids_length);

    let mut expected: Vec<u32> = vec![8, 32, 35, 43];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(0, false, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(-1, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(-16384, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(-16384, false, &mut ids, &mut ids_length);

    expected = vec![8, 32];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(8192, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43, 49];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(8192, false, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(-0x01000000, false, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(0x01000000, true, &mut ids, &mut ids_length);

    expected = vec![8, 32, 35, 43, 49, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);

    pairs = vec![(0x01010101, 53), (0x03010101, 12)];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    trie.search_less_than(0x01010101010, true, &mut ids, &mut ids_length);

    expected = vec![8, 12, 32, 35, 43, 49, 53, 56, 58, 91];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);

    pairs = vec![(-0x03010101, 1), (-0x01010101, 5)];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    trie.search_less_than(-0x01010101, true, &mut ids, &mut ids_length);

    expected = vec![1, 5];
    assert_eq!(expected.size() as u32, ids_length);
    for i in 0..expected.size() {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);

    trie.search_less_than(-0x0101010101, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);
}

#[test]
fn SearchEqualTo() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut trie = NumericTrie::new();
    let mut pairs: Vec<(i64, u32)> = vec![
        (-8192, 8),
        (-16384, 32),
        (-24576, 35),
        (-32769, 41),
        (-32768, 43),
        (-32767, 45),
        (8192, 49),
        (16384, 56),
        (24576, 58),
        (32768, 91),
        (0x01010101, 68),
        (0x0100000000, 68),
    ];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    let mut ids: Vec<u32> = vec![];
    let mut ids_length = 0u32;

    trie.search_equal_to_ids(0, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    reset(&mut ids, &mut ids_length);
    trie.search_equal_to_ids(-32768, &mut ids, &mut ids_length);

    assert_eq!(1, ids_length);
    assert_eq!(43, ids[0]);

    reset(&mut ids, &mut ids_length);
    trie.search_equal_to_ids(24576, &mut ids, &mut ids_length);

    assert_eq!(1, ids_length);
    assert_eq!(58, ids[0]);

    reset(&mut ids, &mut ids_length);
    trie.search_equal_to_ids(0x01010101, &mut ids, &mut ids_length);

    assert_eq!(1, ids_length);
    assert_eq!(68, ids[0]);

    reset(&mut ids, &mut ids_length);
    trie.search_equal_to_ids(0x0101010101, &mut ids, &mut ids_length);
    assert_eq!(0, ids_length);
}

#[test]
fn IterateSearchEqualTo() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut trie = NumericTrie::new();
    let mut pairs: Vec<(i64, u32)> = vec![
        (-8192, 8),
        (-16384, 32),
        (-24576, 35),
        (-32769, 41),
        (-32768, 43),
        (-32767, 45),
        (8192, 49),
        (16384, 56),
        (24576, 58),
        (24576, 60),
        (32768, 91),
    ];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    let mut ids: Vec<u32> = vec![];
    let mut ids_length = 0u32;

    let mut iterator = trie.search_equal_to(0);
    assert_eq!(false, iterator.is_valid);

    iterator = trie.search_equal_to(0x202020);
    assert_eq!(false, iterator.is_valid);

    iterator = trie.search_equal_to(-32768);
    assert_eq!(true, iterator.is_valid);
    assert_eq!(43, iterator.seq_id);

    iterator.next();
    assert_eq!(false, iterator.is_valid);

    iterator = trie.search_equal_to(24576);
    assert_eq!(true, iterator.is_valid);
    assert_eq!(58, iterator.seq_id);

    iterator.next();
    assert_eq!(true, iterator.is_valid);
    assert_eq!(60, iterator.seq_id);

    iterator.next();
    assert_eq!(false, iterator.is_valid);

    iterator.reset();
    assert_eq!(true, iterator.is_valid);
    assert_eq!(58, iterator.seq_id);

    iterator.skip_to(4);
    assert_eq!(true, iterator.is_valid);
    assert_eq!(58, iterator.seq_id);

    iterator.skip_to(59);
    assert_eq!(true, iterator.is_valid);
    assert_eq!(60, iterator.seq_id);

    iterator.skip_to(66);
    assert_eq!(false, iterator.is_valid);
}

#[test]
fn MultivalueData() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut trie = NumericTrie::new();
    let mut pairs: Vec<(i64, u32)> = vec![
        (-0x202020, 32),
        (-32768, 5),
        (-32768, 8),
        (-24576, 32),
        (-16384, 35),
        (-8192, 43),
        (0, 43),
        (0, 49),
        (1, 8),
        (256, 91),
        (8192, 49),
        (16384, 56),
        (24576, 58),
        (32768, 91),
        (0x202020, 35),
    ];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    let mut ids: Vec<u32> = vec![];
    let mut ids_length = 0u32;

    trie.search_less_than(0, false, &mut ids, &mut ids_length);

    let mut expected: Vec<u32> = vec![5, 8, 32, 35, 43];

    assert_eq!(5, ids_length);
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(-16380, false, &mut ids, &mut ids_length);

    assert_eq!(4, ids_length);

    expected = vec![5, 8, 32, 35];
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(16384, false, &mut ids, &mut ids_length);

    assert_eq!(7, ids_length);

    expected = vec![5, 8, 32, 35, 43, 49, 91];
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(0, true, &mut ids, &mut ids_length);

    assert_eq!(7, ids_length);

    expected = vec![8, 35, 43, 49, 56, 58, 91];
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(256, true, &mut ids, &mut ids_length);

    assert_eq!(5, ids_length);

    expected = vec![35, 49, 56, 58, 91];
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_greater_than(-32768, true, &mut ids, &mut ids_length);

    assert_eq!(9, ids_length);

    expected = vec![5, 8, 32, 35, 43, 49, 56, 58, 91];
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_range(-32768, true, 0, true, &mut ids, &mut ids_length);

    assert_eq!(6, ids_length);

    expected = vec![5, 8, 32, 35, 43, 49];
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
}

#[test]
fn Remove() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut trie = NumericTrie::new();
    let mut pairs: Vec<(i64, u32)> = vec![
        (-0x202020, 32),
        (-32768, 5),
        (-32768, 8),
        (-24576, 32),
        (-16384, 35),
        (-8192, 43),
        (0, 2),
        (0, 49),
        (1, 8),
        (256, 91),
        (8192, 49),
        (16384, 56),
        (24576, 58),
        (32768, 91),
        (0x202020, 35),
        (0x01010101, 68),
    ];

    for pair in pairs.iter() {
        trie.insert(pair.0 as i64, pair.1);
    }

    let mut ids: Vec<u32> = vec![];
    let mut ids_length = 0u32;

    trie.search_less_than(0, false, &mut ids, &mut ids_length);

    let mut expected: Vec<u32> = vec![5, 8, 32, 35, 43];

    assert_eq!(5, ids_length);
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    trie.remove(-24576, 32);
    trie.remove(-0x202020, 32);

    reset(&mut ids, &mut ids_length);
    trie.search_less_than(0, false, &mut ids, &mut ids_length);

    expected = vec![5, 8, 35, 43];
    assert_eq!(4, ids_length);
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    reset(&mut ids, &mut ids_length);
    trie.search_equal_to_ids(0, &mut ids, &mut ids_length);

    expected = vec![2, 49];
    assert_eq!(2, ids_length);
    for i in 0..ids_length as usize {
        assert_eq!(expected[i], ids[i]);
    }

    trie.remove(0, 2);

    reset(&mut ids, &mut ids_length);
    trie.search_equal_to_ids(0, &mut ids, &mut ids_length);

    assert_eq!(1, ids_length);
    assert_eq!(49, ids[0]);

    reset(&mut ids, &mut ids_length);

    trie.remove(0x0101010101, 68);

    trie.search_equal_to_ids(16843009, &mut ids, &mut ids_length);

    assert_eq!(1, ids_length);
    assert_eq!(68, ids[0]);

    reset(&mut ids, &mut ids_length);
}

#[test]
fn EmptyTrieOperations() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut trie = NumericTrie::new();

    let mut ids: Vec<u32> = vec![];
    let mut ids_length = 0u32;

    trie.search_range(-32768, true, 32768, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_range(-32768, true, -1, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_range(1, true, 32768, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_greater_than(0, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_greater_than(15, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_greater_than(-15, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_less_than(0, false, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_less_than(-15, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_less_than(15, true, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.search_equal_to_ids(15, &mut ids, &mut ids_length);

    assert_eq!(0, ids_length);

    trie.remove(15, 0);
    trie.remove(-15, 0);
}

#[test]
fn Integration() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let infile = fixture_lines("test/numeric_array_documents.jsonl");
    let mut fields: Vec<F> = vec![
        field!("name", field_types::STRING, false),
        field!("rating", field_types::FLOAT, false),
        field!("age", field_types::INT32, false, false, true, "", -1, -1, false, 0, 0, cosine, "", Value::Null, true), // Setting range index true.
        field!("years", field_types::INT32_ARRAY, false),
        field!(
            "timestamps",
            field_types::INT64_ARRAY,
            false,
            false,
            true,
            "",
            -1,
            -1,
            false,
            0,
            0,
            cosine,
            "",
            Value::Null,
            true
        ),
        field!("tags", field_types::STRING_ARRAY, true),
    ];

    let mut sort_fields: Vec<SortBy> = vec![sort_by("age", "DESC")];

    // ensure that default_sorting_field is a non-array numerical field
    let mut coll_op = env.create_collection("coll_array_fields", 4, &fields, "years");
    assert_eq!(false, coll_op.ok());
    assert_eq!("Default sorting field `years` is not a sortable type.", coll_op.error());

    // let's try again properly
    coll_op = env.create_collection("coll_array_fields", 4, &fields, "age");
    let coll_array_fields = coll_op.get();

    let mut json_line = String::new();

    for json_line in infile.iter() {
        let mut add_op = coll_array_fields.add(&json_line);
        assert!(add_op.ok(), "{}", add_op.error());
    }

    query_fields = strs(&["name"]);
    let mut facets: Vec<String> = vec![];
    // Searching on an int32 field
    let mut results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "age:>24",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    let mut ids: Vec<String> = strs(&["3", "1", "4"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    // searching on an int64 array field - also ensure that padded space causes no issues
    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "timestamps : > 475205222",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(4 as usize, results["hits"].size());

    ids = strs(&["1", "4", "0", "2"]);

    for i in 0..results["hits"].size() {
        let mut result = results["hits"][i].clone();
        let mut result_id = (result["document"]["id"]).s();
        let mut id = (ids[i]).to_string();
        assert_eq!(id, result_id);
    }

    results = search!(
        coll_array_fields,
        "Jeremy",
        query_fields,
        "rating: [7.812 .. 9.999, 1.05 .. 1.09]",
        facets,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [false]
    )
    .get();
    assert_eq!(3 as usize, results["hits"].size());

    let mut coll_json = coll_array_fields.get_summary_json();
    assert!(coll_json["fields"][2]["range_index"].b());
    assert!(coll_json["fields"][4]["range_index"].b());
}
