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
