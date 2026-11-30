//! The iteration order of `spp::sparse_hash_map<std::string, V>` (include/sparsepp.h), which v31 shows where it
//! lists one (the stemming dictionaries and their words).
//!
//! Open addressing over a power-of-two table: a key's first bucket is `mix(std::hash<std::string>(key)) &
//! (buckets - 1)` (`sh_hashtable_settings::hash`, `Mixer<size_t, 8>`), then `+1, +2, +3…` (`JUMP_` =
//! `num_probes`). An erased bucket stays taken for lookups and is reused by an insert. The table starts at 32
//! buckets and doubles (`min_buckets`) when the taken buckets, erased ones included, would pass half of them
//! (`HT_OCCUPANCY_PCT` 50); it shrinks after erasures below a fifth (`HT_EMPTY_PCT` 20), never under 32. A
//! resize re-inserts the entries in bucket order. Iteration is bucket order.

use crate::cxx_unordered::std_hash;

const MIN_BUCKETS: usize = 4;
const DEFAULT_STARTING_BUCKETS: usize = 32;
const ENLARGE: f32 = 0.5;
const SHRINK: f32 = 0.2;

/// `Mixer<size_t, 8>`.
fn mix(mut h: u64) -> u64 {
    h ^= h >> 33;
    h ^= h >> 17;
    h ^ (h >> 7)
}

fn spp_hash(key: &str) -> u64 {
    mix(std_hash(key))
}

enum Slot<V> {
    Empty,
    Erased,
    Full(String, V),
}

/// A `spp::sparse_hash_map<std::string, V>` as far as insertion, erasure, lookup and iteration order go.
pub struct SppHashMap<V> {
    slots: Vec<Slot<V>>,
    num_nonempty: usize,
    num_deleted: usize,
    consider_shrink: bool,
}

impl<V> Default for SppHashMap<V> {
    fn default() -> Self {
        Self::with_buckets(DEFAULT_STARTING_BUCKETS)
    }
}

/// `sh_hashtable_settings::min_buckets`.
fn min_buckets(num_elts: usize, wanted: usize) -> usize {
    let mut sz = MIN_BUCKETS;
    while sz < wanted || num_elts >= (sz as f32 * ENLARGE) as usize {
        sz *= 2;
    }
    sz
}

impl<V> SppHashMap<V> {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_buckets(n: usize) -> Self {
        Self { slots: (0..n).map(|_| Slot::Empty).collect(), num_nonempty: 0, num_deleted: 0, consider_shrink: false }
    }

    pub fn len(&self) -> usize {
        self.num_nonempty
    }

    pub fn is_empty(&self) -> bool {
        self.num_nonempty == 0
    }

    fn mask(&self) -> usize {
        self.slots.len() - 1
    }

    /// `_find_position`: the key's bucket, or where it would go (the first erased bucket on the way, else the
    /// empty one that ends the probe).
    fn find_position(&self, key: &str) -> Result<usize, (usize, bool)> {
        let mask = self.mask();
        let mut b = (spp_hash(key) as usize) & mask;
        let mut probes = 0;
        let mut erased: Option<usize> = None;
        loop {
            match &self.slots[b] {
                Slot::Empty => return Err(erased.map_or((b, false), |e| (e, true))),
                Slot::Full(k, _) if k == key => return Ok(b),
                Slot::Erased if erased.is_none() => erased = Some(b),
                _ => {}
            }
            probes += 1;
            b = (b + probes) & mask;
        }
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        match self.find_position(key) {
            Ok(b) => match &self.slots[b] {
                Slot::Full(_, v) => Some(v),
                _ => None,
            },
            Err(_) => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        match self.find_position(key) {
            Ok(b) => match &mut self.slots[b] {
                Slot::Full(_, v) => Some(v),
                _ => None,
            },
            Err(_) => None,
        }
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.find_position(key).is_ok()
    }

    /// The table rebuilt with `n` buckets, the entries moved in bucket order (`_move_from`).
    fn move_to(&mut self, n: usize) {
        let old = std::mem::replace(self, Self::with_buckets(n));
        self.consider_shrink = false;
        let mask = n - 1;
        for slot in old.slots {
            if let Slot::Full(k, v) = slot {
                let mut b = (spp_hash(&k) as usize) & mask;
                let mut probes = 0;
                while !matches!(self.slots[b], Slot::Empty) {
                    probes += 1;
                    b = (b + probes) & mask;
                }
                self.slots[b] = Slot::Full(k, v);
                self.num_nonempty += 1;
            }
        }
    }

    /// `_maybe_shrink`.
    fn maybe_shrink(&mut self) -> bool {
        let n = self.slots.len();
        let shrink_threshold = (n as f32 * SHRINK) as usize;
        let mut done = false;
        if shrink_threshold > 0 && self.num_nonempty < shrink_threshold && n > DEFAULT_STARTING_BUCKETS {
            let mut sz = n / 2;
            while sz > DEFAULT_STARTING_BUCKETS && self.num_nonempty < (sz as f32 * SHRINK) as usize {
                sz /= 2;
            }
            self.move_to(sz);
            done = true;
        }
        self.consider_shrink = false;
        done
    }

    /// `_resize_delta(delta)`: room for `delta` more entries.
    fn resize_delta(&mut self, delta: usize) -> bool {
        let mut did = false;
        if self.consider_shrink && self.maybe_shrink() {
            did = true;
        }
        let occupied = self.num_nonempty + self.num_deleted;
        let n = self.slots.len();
        if n >= MIN_BUCKETS && occupied + delta <= (n as f32 * ENLARGE) as usize {
            return did;
        }
        let needed = min_buckets(occupied + delta, 0);
        if needed <= n {
            return did;
        }
        let mut resize_to = min_buckets(occupied + delta, n);
        if resize_to < needed {
            let target = (resize_to as f32 * 2.0 * SHRINK) as usize;
            if self.num_nonempty + delta >= target {
                resize_to *= 2;
            }
        }
        let n_new = min_buckets(self.num_nonempty, resize_to);
        self.move_to(n_new);
        true
    }

    fn insert_at(&mut self, b: usize, erased: bool, key: String, value: V) {
        if erased {
            self.num_deleted -= 1;
        }
        self.slots[b] = Slot::Full(key, value);
        self.num_nonempty += 1;
    }

    /// `emplace(key, value)` / `insert`: the table may grow first (even when the key is there); an existing
    /// key keeps its value. Whether it was inserted.
    pub fn emplace(&mut self, key: String, value: V) -> bool {
        self.resize_delta(1);
        match self.find_position(&key) {
            Ok(_) => false,
            Err((b, erased)) => {
                self.insert_at(b, erased, key, value);
                true
            }
        }
    }

    /// `map[key]` (`find_or_insert`): the table grows only when the key is new.
    pub fn get_or_insert_with(&mut self, key: &str, make: impl FnOnce() -> V) -> &mut V {
        let b = match self.find_position(key) {
            Ok(b) => b,
            Err((b, erased)) => {
                if self.resize_delta(1) {
                    match self.find_position(key) {
                        Err((nb, ne)) => {
                            self.insert_at(nb, ne, key.to_string(), make());
                            nb
                        }
                        Ok(nb) => nb,
                    }
                } else {
                    self.insert_at(b, erased, key.to_string(), make());
                    b
                }
            }
        };
        match &mut self.slots[b] {
            Slot::Full(_, v) => v,
            _ => unreachable!("a full bucket"),
        }
    }

    /// `erase(key)`: the bucket stays taken until the next resize.
    pub fn remove(&mut self, key: &str) -> Option<V> {
        let b = self.find_position(key).ok()?;
        match std::mem::replace(&mut self.slots[b], Slot::Erased) {
            Slot::Full(_, v) => {
                self.num_nonempty -= 1;
                self.num_deleted += 1;
                self.consider_shrink = true;
                Some(v)
            }
            _ => None,
        }
    }

    /// `clear()`: back to 32 buckets when anything was ever there.
    pub fn clear(&mut self) {
        if self.num_nonempty != 0 || self.num_deleted != 0 {
            *self = Self::with_buckets(DEFAULT_STARTING_BUCKETS);
        }
        self.num_deleted = 0;
        self.consider_shrink = false;
    }

    /// The entries in bucket order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &V)> + '_ {
        self.slots.iter().filter_map(|s| match s {
            Slot::Full(k, v) => Some((k, v)),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys<V>(m: &SppHashMap<V>) -> String {
        m.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(" ")
    }

    // Printed by `spp.cpp` (v31's include/sparsepp.h, g++ 10).
    #[test]
    fn order_matches_sparsepp() {
        let mut m: SppHashMap<i32> = SppHashMap::new();
        for i in 0..40 {
            m.emplace(format!("w{i}"), i);
        }
        assert_eq!(keys(&m), include_str!("../tests/data/spp_w40.txt").trim());
        for i in [3, 7, 0, 39, 12, 25] {
            m.remove(&format!("w{i}"));
        }
        assert_eq!(keys(&m), include_str!("../tests/data/spp_w40_erased.txt").trim());
        for i in [7, 50, 51] {
            m.emplace(format!("w{i}"), i);
        }
        assert_eq!(keys(&m), include_str!("../tests/data/spp_w40_reinserted.txt").trim());
        let mut d: SppHashMap<SppHashMap<String>> = SppHashMap::new();
        for name in ["set1", "set2", "stems", "en", "words"] {
            d.get_or_insert_with(name, SppHashMap::new);
        }
        assert_eq!(keys(&d), include_str!("../tests/data/spp_sets.txt").trim());
        d.remove("set2");
        d.get_or_insert_with("set3", SppHashMap::new);
        assert_eq!(keys(&d), include_str!("../tests/data/spp_sets_after.txt").trim());
        m.clear();
        for w in ["people", "qualities", "mangoes", "geese", "children"] {
            m.emplace(w.to_string(), 0);
        }
        assert_eq!(keys(&m), include_str!("../tests/data/spp_words.txt").trim());
    }
}
