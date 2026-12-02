//! Per-document columns indexed by seq_id: sort values (v31 `sort_index`), string sort keys (v31
//! `str_sort_index`) and reference helper values (v31 `reference_index`). Sequence ids are dense, so the
//! numeric columns are plain vectors.

use crate::cow::{CowVec, SeqMap};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// No value.
const NONE: i64 = i64::MIN;

/// Seq ids a `SortColumn` bound covers.
pub const BOUND_BLOCK: usize = 4096;

/// A block without a value: its highest is the lowest there is and its lowest the highest.
const NO_BOUND: (i64, i64) = (NONE, i64::MAX);

/// v31 `sort_index` for one field: seq_id → value (floats via `float_to_int64`, bools 0/1). A missing value
/// is `i64::MIN`, the value sorting treats as missing.
#[derive(Debug, Clone)]
pub struct SortColumn {
    vals: CowVec<i64>,
    /// For each `BOUND_BLOCK` seq ids, the highest and lowest value set in them. They only widen: a value removed or
    /// lowered leaves them as they were, still bounds, so a search that skips a block by them skips nothing it needs.
    bounds: CowVec<(i64, i64)>,
    count: usize,
}

impl Default for SortColumn {
    fn default() -> Self {
        SortColumn { vals: CowVec::new(NONE), bounds: CowVec::new(NO_BOUND), count: 0 }
    }
}

impl SortColumn {
    pub fn get(&self, seq_id: u32) -> Option<i64> {
        self.vals.get(seq_id as usize).copied().filter(|v| *v != NONE)
    }

    pub fn set(&mut self, seq_id: u32, v: i64) {
        let slot = self.vals.get_mut(seq_id as usize);
        let was = *slot != NONE;
        *slot = v;
        match (was, v != NONE) {
            (false, true) => self.count += 1,
            (true, false) => self.count -= 1,
            _ => {}
        }
        if v != NONE {
            let b = self.bounds.get_mut(seq_id as usize / BOUND_BLOCK);
            *b = (b.0.max(v), b.1.min(v));
        }
    }

    /// The highest and lowest value of block `block` (seq ids `block * BOUND_BLOCK` on), or None when it has none:
    /// every value in it is within them.
    pub fn block_bound(&self, block: usize) -> Option<(i64, i64)> {
        self.bounds.get(block).copied().filter(|b| b.0 != NONE)
    }

    pub fn remove(&mut self, seq_id: u32) {
        if self.get(seq_id).is_some() {
            *self.vals.get_mut(seq_id as usize) = NONE;
            self.count -= 1;
        }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn shrink_to_fit(&mut self) {}

    pub fn heap_bytes(&self) -> usize {
        self.vals.heap_bytes() + self.bounds.heap_bytes()
    }

    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        crate::persist::put_i64s(w, &self.vals.to_vec())
    }

    /// The bounds are not saved: they are read off the values, exact again after a restart.
    pub fn load(r: &mut dyn std::io::Read) -> std::io::Result<Self> {
        let vals = crate::persist::get_i64s(r)?;
        let count = vals.iter().filter(|v| **v != NONE).count();
        let bounds = vals
            .chunks(BOUND_BLOCK)
            .map(|block| block.iter().filter(|v| **v != NONE).fold(NO_BOUND, |(hi, lo), v| (hi.max(*v), lo.min(*v))))
            .collect();
        Ok(Self { vals: CowVec::from_vec(vals, NONE), bounds: CowVec::from_vec(bounds, NO_BOUND), count })
    }
}

const MULTI: i64 = i64::MIN + 1;

#[derive(Debug, Clone)]
pub struct RefColumn {
    single: CowVec<i64>,
    multi: SeqMap<i64>,
}

impl Default for RefColumn {
    fn default() -> Self {
        RefColumn { single: CowVec::new(NONE), multi: SeqMap::default() }
    }
}

impl RefColumn {
    pub fn get(&self, seq_id: u32) -> &[i64] {
        match self.single.get(seq_id as usize) {
            None | Some(&NONE) => &[],
            Some(&MULTI) => self.multi.get(seq_id).unwrap_or(&[]),
            Some(v) => std::slice::from_ref(v),
        }
    }

    pub fn push(&mut self, seq_id: u32, v: i64) {
        let slot = self.single.get_mut(seq_id as usize);
        match *slot {
            NONE => *slot = v,
            MULTI => {
                let mut vals = self.multi.get(seq_id).unwrap_or(&[]).to_vec();
                vals.push(v);
                self.multi.insert(seq_id, &vals);
            }
            first => {
                *slot = MULTI;
                self.multi.insert(seq_id, &[first, v]);
            }
        }
    }

    pub fn remove(&mut self, seq_id: u32) {
        match self.single.get(seq_id as usize) {
            None | Some(&NONE) => {}
            Some(&x) => {
                if x == MULTI {
                    self.multi.remove(seq_id);
                }
                *self.single.get_mut(seq_id as usize) = NONE;
            }
        }
    }

    pub fn shrink_to_fit(&mut self) {
        self.multi.shrink_to_fit();
    }

    pub fn heap_bytes(&self) -> usize {
        self.single.heap_bytes() + self.multi.heap_bytes()
    }

    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::persist::*;
        put_i64s(w, &self.single.to_vec())?;
        let multi = self.multi.sorted();
        put_u64(w, multi.len() as u64)?;
        for (seq, vals) in multi {
            put_u32(w, seq)?;
            put_i64s(w, vals)?;
        }
        Ok(())
    }

    pub fn load(r: &mut dyn std::io::Read) -> std::io::Result<Self> {
        use crate::persist::*;
        let single = get_i64s(r)?;
        let n = get_len(r)?;
        let mut multi = SeqMap::default();
        for _ in 0..n {
            let seq = get_u32(r)?;
            multi.insert(seq, &get_i64s(r)?);
        }
        multi.shrink_to_fit();
        Ok(Self { single: CowVec::from_vec(single, NONE), multi })
    }
}

impl SortColumn {
    /// The documents with a value and their values, ascending.
    pub fn entries(&self) -> Vec<(u32, i64)> {
        self.vals.iter().enumerate().filter(|(_, v)| **v != NONE).map(|(i, v)| (i as u32, *v)).collect()
    }
}

/// v31 `object_array_reference_index`: (seq_id, object index) → referenced seq_id, kept by document as
/// `RefColumn` keeps its values: a document with one entry, at index 0, in a dense column; the others with their
/// values by object index (`NONE` where an object has no reference).
#[derive(Debug, Clone)]
pub struct PairColumn {
    single: CowVec<i64>,
    multi: SeqMap<i64>,
}

impl Default for PairColumn {
    fn default() -> Self {
        PairColumn { single: CowVec::new(NONE), multi: SeqMap::default() }
    }
}

impl PairColumn {
    pub fn shrink_to_fit(&mut self) {
        self.multi.shrink_to_fit();
    }

    pub fn heap_bytes(&self) -> usize {
        self.single.heap_bytes() + self.multi.heap_bytes()
    }

    /// The document's values by object index.
    fn doc(&self, seq: u32) -> &[i64] {
        match self.single.get(seq as usize) {
            None | Some(&NONE) => &[],
            Some(&MULTI) => self.multi.get(seq).unwrap_or(&[]),
            Some(v) => std::slice::from_ref(v),
        }
    }

    fn set_doc(&mut self, seq: u32, mut vals: Vec<i64>) {
        while vals.last() == Some(&NONE) {
            vals.pop();
        }
        let was_multi = self.single.get(seq as usize) == Some(&MULTI);
        match vals.len() {
            0 if self.single.get(seq as usize).is_none_or(|v| *v == NONE) => return,
            0 => *self.single.get_mut(seq as usize) = NONE,
            1 if vals[0] != MULTI => *self.single.get_mut(seq as usize) = vals[0],
            _ => {
                *self.single.get_mut(seq as usize) = MULTI;
                self.multi.insert(seq, &vals);
                return;
            }
        }
        if was_multi {
            self.multi.remove(seq);
        }
    }

    pub fn get(&self, k: &(u32, u32)) -> Option<&i64> {
        self.doc(k.0).get(k.1 as usize).filter(|v| **v != NONE)
    }

    pub fn insert(&mut self, k: (u32, u32), v: i64) {
        let mut vals = self.doc(k.0).to_vec();
        let i = k.1 as usize;
        if vals.len() <= i {
            vals.resize(i + 1, NONE);
        }
        vals[i] = v;
        self.set_doc(k.0, vals);
    }

    pub fn remove(&mut self, k: &(u32, u32)) {
        let mut vals = self.doc(k.0).to_vec();
        if let Some(v) = vals.get_mut(k.1 as usize)
            && *v != NONE
        {
            *v = NONE;
            self.set_doc(k.0, vals);
        }
    }

    /// Every entry, keys ascending.
    pub fn sorted(&self) -> Vec<((u32, u32), i64)> {
        let mut out = Vec::new();
        for (seq, v) in self.single.iter().enumerate() {
            if *v == NONE {
                continue;
            }
            for (idx, r) in self.doc(seq as u32).iter().enumerate().filter(|(_, r)| **r != NONE) {
                out.push(((seq as u32, idx as u32), *r));
            }
        }
        out
    }

    pub fn len(&self) -> usize {
        self.single
            .iter()
            .enumerate()
            .filter(|(_, v)| **v != NONE)
            .map(|(seq, _)| self.doc(seq as u32).iter().filter(|r| **r != NONE).count())
            .sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranks(keys: &[(u32, &str)]) -> Vec<i64> {
        let mut c = StrSortColumn::default();
        for (seq, k) in keys {
            c.set(*seq, k.as_bytes());
        }
        keys.iter().map(|(seq, _)| c.rank(*seq)).collect()
    }

    #[test]
    fn ranks_like_the_adi_tree() {
        // Plain order; equal keys share a rank.
        assert_eq!(ranks(&[(0, "b"), (1, "a"), (2, "c"), (3, "a")]), vec![3, 1, 4, 1]);
        // A prefix key counts once for the longer keys after it ("ab" ×2 is one step before "abc").
        assert_eq!(ranks(&[(0, "ab"), (1, "ab"), (2, "abc"), (3, "b")]), vec![1, 1, 2, 4]);
        // Non-ASCII bytes are negative as `char`: "\u{e4}ndere" (0xC3) before "the", and before the end of "a".
        assert_eq!(ranks(&[(0, "the"), (1, "\u{e4}ndere"), (2, "a"), (3, "a\u{e4}")]), vec![4, 1, 3, 2]);
        // Not indexed: empty keys and unknown ids.
        let mut c = StrSortColumn::default();
        c.set(1, b"");
        assert_eq!(c.rank(1), STR_RANK_NOT_FOUND);
        c.set(2, b"x");
        c.remove(2);
        assert_eq!(c.rank(2), STR_RANK_NOT_FOUND);
    }

    #[test]
    fn sort_and_reference_columns() {
        let mut s = SortColumn::default();
        s.set(4, -7);
        assert_eq!((s.get(4), s.get(3), s.get(99)), (Some(-7), None, None));
        s.remove(4);
        assert!(s.is_empty());

        let mut r = RefColumn::default();
        r.push(2, 10);
        r.push(5, 11);
        r.push(5, 4_294_967_295);
        r.push(5, 12);
        assert_eq!((r.get(2), r.get(5), r.get(3)), (&[10][..], &[11, 4_294_967_295, 12][..], &[][..]));
        r.remove(5);
        r.remove(2);
        assert_eq!((r.get(2), r.get(5)), (&[][..], &[][..]));
    }

    #[test]
    fn object_reference_pairs() {
        let mut c = PairColumn::default();
        c.insert((5, 0), 10);
        c.insert((7, 2), 12);
        c.insert((7, 0), 11);
        c.insert((9, 0), 4_294_967_295);
        assert_eq!(
            (c.get(&(5, 0)), c.get(&(7, 1)), c.get(&(7, 2)), c.get(&(6, 0))),
            (Some(&10), None, Some(&12), None)
        );
        assert_eq!(c.sorted(), vec![((5, 0), 10), ((7, 0), 11), ((7, 2), 12), ((9, 0), 4_294_967_295)]);
        let before = c.clone();
        c.remove(&(7, 2));
        c.remove(&(5, 0));
        assert_eq!(c.sorted(), vec![((7, 0), 11), ((9, 0), 4_294_967_295)]);
        assert_eq!((c.len(), before.len()), (2, 4));
        c.remove(&(7, 0));
        c.remove(&(9, 0));
        assert!(c.is_empty());
    }
}

/// v31 `adi_tree_t` (src/adi_tree.cpp) for one string field: each document's sort key and its rank.
///
/// The tree orders keys as v31's trie does: byte by byte as signed `char`, with the end of a key as `'\0'`,
/// so bytes from 0x80 (any non-ASCII UTF-8) sort before the end of a key and before ASCII. `rank` follows
/// `rank_aggregate`: 1 + the documents whose key sorts before, except that a shorter key that is a prefix of
/// this one counts once however many documents have it. Ranks are computed for all documents together the
/// first time one is asked after a change.
#[derive(Debug, Default, Clone)]
pub struct StrSortColumn {
    keys: SeqMap<u8>,
    ranks: OnceLock<Arc<HashMap<u32, i64>>>,
}

/// v31 `adi_tree_t::NOT_FOUND`.
pub const STR_RANK_NOT_FOUND: i64 = i64::MAX;

/// The trie's order: signed bytes, the end of a key being `'\0'`.
fn adi_cmp(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
    let at = |s: &[u8], i: usize| s.get(i).map_or(0i8, |c| *c as i8);
    let mut i = 0;
    loop {
        let (x, y) = (at(a, i), at(b, i));
        if x != y || (i >= a.len() && i >= b.len()) {
            return x.cmp(&y);
        }
        i += 1;
    }
}

impl StrSortColumn {
    pub fn heap_bytes(&self) -> usize {
        self.keys.heap_bytes()
    }

    /// v31 `adi_tree_t::index`: an empty key is not indexed.
    pub fn set(&mut self, seq_id: u32, key: &[u8]) {
        if key.is_empty() {
            return;
        }
        self.keys.insert(seq_id, key);
        self.ranks = OnceLock::new();
    }

    pub fn remove(&mut self, seq_id: u32) {
        if self.keys.remove(seq_id).is_some() {
            self.ranks = OnceLock::new();
        }
    }

    pub fn get(&self, seq_id: u32) -> Option<&[u8]> {
        self.keys.get(seq_id)
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// v31 `adi_tree_t::rank`: `STR_RANK_NOT_FOUND` for a document without a key.
    pub fn rank(&self, seq_id: u32) -> i64 {
        self.ranks.get_or_init(|| Arc::new(self.compute_ranks())).get(&seq_id).copied().unwrap_or(STR_RANK_NOT_FOUND)
    }

    fn compute_ranks(&self) -> HashMap<u32, i64> {
        let mut counts: HashMap<&[u8], i64> = HashMap::new();
        for k in self.keys.values() {
            *counts.entry(k).or_default() += 1;
        }
        let mut distinct: Vec<&[u8]> = counts.keys().copied().collect();
        distinct.sort_by(|a, b| adi_cmp(a, b));
        let mut key_rank: HashMap<&[u8], i64> = HashMap::with_capacity(distinct.len());
        let mut before = 0i64;
        for k in &distinct {
            // A shorter key that is a prefix of this one sorts before it when the next byte is positive; it
            // counted all its documents in `before`, the trie counts it once.
            let mut prefixes = 0i64;
            for len in 1..k.len() {
                if (k[len] as i8) > 0
                    && let Some(c) = counts.get(&k[..len])
                {
                    prefixes += c - 1;
                }
            }
            key_rank.insert(k, before - prefixes + 1);
            before += counts[k];
        }
        self.keys.sorted().into_iter().map(|(seq, k)| (seq, key_rank[k])).collect()
    }

    pub fn shrink_to_fit(&mut self) {
        self.keys.shrink_to_fit();
    }

    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        let v = self.keys.sorted();
        crate::persist::put_u64(w, v.len() as u64)?;
        for (seq, k) in v {
            crate::persist::put_u32(w, seq)?;
            crate::persist::put_bytes(w, k)?;
        }
        Ok(())
    }

    pub fn load(r: &mut dyn std::io::Read) -> std::io::Result<Self> {
        let mut c = Self::default();
        for _ in 0..crate::persist::get_len(r)? {
            let seq = crate::persist::get_u32(r)?;
            c.keys.insert(seq, &crate::persist::get_bytes(r)?);
        }
        c.keys.shrink_to_fit();
        Ok(c)
    }
}
