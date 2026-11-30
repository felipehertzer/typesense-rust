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
#[test]
fn BasicOps() {
    let mut tree = Tree::default();
    // operations on fresh tree
    assert_eq!(STR_RANK_NOT_FOUND, tree.rank(100));
    tree.remove(100);
    tree.index(100, "f");
    assert_eq!(1, tree.rank(100));
    tree.index(101, "e");
    assert_eq!(2, tree.rank(100));
    assert_eq!(1, tree.rank(101));
    tree.remove(101);
    assert_eq!(1, tree.rank(100));
    tree.remove(100);
    assert_eq!(STR_RANK_NOT_FOUND, tree.rank(100));
    assert_eq!(STR_RANK_NOT_FOUND, tree.rank(101));
}

#[test]
fn OverlappedString() {
    let mut tree = Tree::default();
    tree.index(1, "t");
    tree.index(2, "to");
    assert_eq!(2, tree.rank(2));
    assert_eq!(1, tree.rank(1));
    tree.remove(1);
    tree.remove(2);
    assert_eq!(STR_RANK_NOT_FOUND, tree.rank(2));
    assert_eq!(STR_RANK_NOT_FOUND, tree.rank(1));
}

#[test]
fn OrderInsertedStrings() {
    let mut tree = Tree::default();
    for (id, key) in [(1, "alpha"), (2, "beta"), (3, "foo"), (4, "ant"), (5, "foobar"), (6, "buzz")] {
        tree.index(id, key);
    }
    // alpha, ant, beta, buzz, foo, foobar
    assert_eq!(1, tree.rank(1));
    assert_eq!(3, tree.rank(2));
    assert_eq!(5, tree.rank(3));
    assert_eq!(2, tree.rank(4));
    assert_eq!(6, tree.rank(5));
    assert_eq!(4, tree.rank(6));
    // remove "foo"
    tree.remove(3);
    assert_eq!(5, tree.rank(5));
    // remove "foobar"
    tree.remove(5);
    assert_eq!(4, tree.rank(6));
    // remove "alpha"
    tree.remove(1);
    assert_eq!(1, tree.rank(4));
    assert_eq!(2, tree.rank(2));
    assert_eq!(3, tree.rank(6));
}

#[test]
fn InsertDuplicateAndDelete() {
    let mut tree = Tree::default();
    tree.index(100, "map");
    tree.index(101, "map");
    tree.remove(100);
    tree.remove(101);
    assert_eq!(STR_RANK_NOT_FOUND, tree.rank(100));
    assert_eq!(STR_RANK_NOT_FOUND, tree.rank(101));
    // `get_root() == nullptr`: nothing left
    assert!(tree.0.is_empty());
}

#[test]
fn InsertDeleteManyElements() {
    let mut tree = Tree::default();
    let num_elements = u16::MAX as u32 + 100;
    for i in 0..num_elements {
        tree.index(i, "key");
    }
    for i in 0..num_elements {
        tree.remove(i);
    }
    assert!(tree.0.is_empty());
}
