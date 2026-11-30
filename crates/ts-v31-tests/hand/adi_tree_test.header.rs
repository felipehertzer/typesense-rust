//! v31 `test/adi_tree_test.cpp`, ported (see `src/lib.rs`): v31's `adi_tree_t` (string sort ranks) is
//! `ts_index::columns::StrSortColumn`.

#![allow(non_snake_case, unused_mut, unused_variables, clippy::all)]

use ts_index::columns::{STR_RANK_NOT_FOUND, StrSortColumn};

/// `adi_tree_t` with v31's names.
#[derive(Default)]
struct Tree(StrSortColumn);

impl Tree {
    fn index(&mut self, id: u32, key: &str) {
        self.0.set(id, key.as_bytes());
    }
    fn remove(&mut self, id: u32) {
        self.0.remove(id);
    }
    fn rank(&self, id: u32) -> i64 {
        self.0.rank(id)
    }
}
