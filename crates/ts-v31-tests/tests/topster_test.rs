//! v31 `test/topster_test.cpp`, ported (see `src/lib.rs`): v31's `Topster<KV>` is the engine's top-k
//! (`ts_search::rank::top_k` over `Scored`, whose order is `KV::is_greater`), fed the best result per key as the
//! text search keeps it (`TextResults::best`).

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use std::collections::HashMap;
use ts_search::rank::{Scored, top_k};
use ts_v31_tests::*;

/// v31 `Topster<KV>(capacity)`: `add` keeps a key's best `KV`, `sort` orders the best `capacity`.
struct Topster {
    capacity: usize,
    best: HashMap<u32, Scored>,
    sorted: Vec<Scored>,
}

impl Topster {
    fn new(capacity: usize) -> Self {
        Topster { capacity, best: HashMap::new(), sorted: Vec::new() }
    }

    /// v31 `KV(query_index, key, distinct_key, match_score_index, scores)`, added.
    fn add(&mut self, key: u64, scores: [i64; 3]) {
        let s = Scored { scores, seq_id: key as u32, match_score_index: 0 };
        let e = self.best.entry(s.seq_id).or_insert(s);
        if s > *e {
            *e = s;
        }
    }

    fn sort(&mut self) {
        let best = &self.best;
        self.sorted = top_k(best.keys().copied(), self.capacity, |id| best[&id]);
    }

    fn size(&self) -> usize {
        self.sorted.len()
    }

    fn getKeyAt(&self, i: usize) -> u64 {
        u64::from(self.sorted[i].seq_id)
    }

    fn match_score(&self, i: usize) -> i64 {
        let s = &self.sorted[i];
        s.scores[s.match_score_index as usize]
    }
}
#[test]
fn MaxIntValues() {
    // (query_index, key, match_score, primary_attr, secondary_attr)
    let data: [(u16, u64, i64, i64, i64); 14] = [
        (0, 1, 11, 20, 30),
        (0, 1, 12, 20, 32),
        (0, 2, 4, 20, 30),
        (2, 3, 7, 20, 30),
        (0, 4, 14, 20, 30),
        (1, 5, 9, 20, 30),
        (1, 5, 10, 20, 32),
        (1, 5, 9, 20, 30),
        (0, 6, 6, 20, 30),
        (2, 7, 6, 22, 30),
        (2, 7, 6, 22, 30),
        (1, 8, 9, 20, 30),
        (0, 9, 8, 20, 30),
        (3, 10, 5, 20, 30),
    ];

    let mut topster = Topster::new(5);
    for (_, key, match_score, primary, secondary) in data {
        topster.add(key, [match_score, primary, secondary]);
    }
    topster.sort();
    let ids: Vec<u64> = vec![4, 1, 5, 8, 9];
    for i in 0..topster.size() {
        assert_eq!(ids[i], topster.getKeyAt(i));
        if ids[i] == 1 {
            assert_eq!(12, topster.match_score(i));
        }
        if ids[i] == 5 {
            assert_eq!(10, topster.match_score(i));
        }
    }
}

#[test]
fn StableSorting() {
    // the positions of the documents in a top 1000 are the same in a top 250, 500 and 750
    let records: Vec<(u64, i64)> = std::fs::read_to_string(fixture("test/resources/record_values.txt"))
        .unwrap()
        .lines()
        .map(|l| {
            let parts: Vec<&str> = l.split(',').map(str::trim).collect();
            (parts[0].parse::<i64>().unwrap() as u64, parts[1].parse::<i64>().unwrap())
        })
        .collect();
    let mut topster1K = Topster::new(1000);
    for (key, score) in &records {
        topster1K.add(*key, [*score, 0, 0]);
    }
    topster1K.sort();
    let record_ids: Vec<u64> = (0..topster1K.size()).map(|i| topster1K.getKeyAt(i)).collect();
    for size in [250, 500, 750] {
        let mut t = Topster::new(size);
        for (key, score) in &records {
            t.add(*key, [*score, 0, 0]);
        }
        t.sort();
        for i in 0..t.size() {
            assert_eq!(record_ids[i], t.getKeyAt(i));
        }
    }
}

#[test]
fn MaxFloatValues() {
    let data: [(u16, u64, i64, f32, i64); 12] = [
        (0, 1, 11, 1.09, 30),
        (0, 2, 11, -20.0, 30),
        (2, 3, 11, -20.0, 30),
        (0, 4, 11, 7.812, 30),
        (0, 4, 11, 7.912, 30),
        (1, 5, 11, 0.0, 34),
        (0, 6, 11, -22.0, 30),
        (2, 7, 11, -22.0, 30),
        (1, 8, 11, -9.998, 30),
        (1, 8, 11, -9.998, 30),
        (0, 9, 11, -9.999, 30),
        (3, 10, 11, -20.0, 30),
    ];
    let mut topster = Topster::new(5);
    for (_, key, match_score, primary, secondary) in data {
        topster.add(key, [match_score, ts_index::float_to_int64(primary), secondary]);
    }
    topster.sort();
    let ids: Vec<u64> = vec![4, 1, 5, 8, 9];
    for i in 0..topster.size() {
        assert_eq!(ids[i], topster.getKeyAt(i));
    }
}
