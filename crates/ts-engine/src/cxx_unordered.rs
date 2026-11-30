//! The iteration order of libstdc++'s `std::unordered_map<std::string, T>`, which v31 shows wherever it walks
//! one (the fields `flatten_doc` finds, in the order they join the schema; the `.flat` list).
//!
//! libstdc++ keeps every node on one singly linked list; a bucket points at the node before its first node. A
//! node going into an empty bucket goes to the front of the list, else right after its bucket's head. The
//! table starts with 13 buckets on the first insert and grows by `_Prime_rehash_policy` (max load factor 1,
//! growth factor 2, primes from `__prime_list`), re-threading the list in its order (bits/hashtable.h
//! `_M_insert_bucket_begin`, `_M_rehash_aux`; src/c++11/hashtable_c++0x.cc `_M_next_bkt`, `_M_need_rehash`).
//! Keys hash with `std::hash<std::string>`: `_Hash_bytes(data, len, 0xc70f6907)` (libsupc++/hash_bytes.cc).
//! The prime table was read from v31 rc25's own binary (`std::__detail::__prime_list`).

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

/// `std::__detail::__prime_list` from index 6 on (`lower_bound(__prime_list + 6, …)`), up to 2^32.
const PRIMES_FROM_6: &[u64] = &[
    17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 103, 109, 113, 127, 137, 139, 149, 157,
    167, 179, 193, 199, 211, 227, 241, 257, 277, 293, 313, 337, 359, 383, 409, 439, 467, 503, 541, 577, 619, 661, 709,
    761, 823, 887, 953, 1031, 1109, 1193, 1289, 1381, 1493, 1613, 1741, 1879, 2029, 2179, 2357, 2549, 2753, 2971, 3209,
    3469, 3739, 4027, 4349, 4703, 5087, 5503, 5953, 6427, 6949, 7517, 8123, 8783, 9497, 10273, 11113, 12011, 12983,
    14033, 15173, 16411, 17749, 19183, 20753, 22447, 24281, 26267, 28411, 30727, 33223, 35933, 38873, 42043, 45481,
    49201, 53201, 57557, 62233, 67307, 72817, 78779, 85229, 92203, 99733, 107897, 116731, 126271, 136607, 147793,
    159871, 172933, 187091, 202409, 218971, 236897, 256279, 277261, 299951, 324503, 351061, 379787, 410857, 444487,
    480881, 520241, 562841, 608903, 658753, 712697, 771049, 834181, 902483, 976369, 1056323, 1142821, 1236397, 1337629,
    1447153, 1565659, 1693859, 1832561, 1982627, 2144977, 2320627, 2510653, 2716249, 2938679, 3179303, 3439651,
    3721303, 4026031, 4355707, 4712381, 5098259, 5515729, 5967347, 6456007, 6984629, 7556579, 8175383, 8844859,
    9569143, 10352717, 11200489, 12117689, 13109983, 14183539, 15345007, 16601593, 17961079, 19431899, 21023161,
    22744717, 24607243, 26622317, 28802401, 31160981, 33712729, 36473443, 39460231, 42691603, 46187573, 49969847,
    54061849, 58488943, 63278561, 68460391, 74066549, 80131819, 86693767, 93793069, 101473717, 109783337, 118773397,
    128499677, 139022417, 150406843, 162723577, 176048909, 190465427, 206062531, 222936881, 241193053, 260944219,
    282312799, 305431229, 330442829, 357502601, 386778277, 418451333, 452718089, 489790921, 529899637, 573292817,
    620239453, 671030513, 725980837, 785430967, 849749479, 919334987, 994618837, 1076067617, 1164186217, 1259520799,
    1362662261, 1474249943, 1594975441, 1725587117, 1866894511, 2019773507, 2185171673, 2364114217, 2557710269,
    2767159799, 2993761039, 3238918481, 3504151727, 3791104843, 4101556399, 4294967291,
];

/// `_Prime_rehash_policy::_M_next_bkt`'s table for small counts.
const FAST_BKT: [u64; 14] = [2, 2, 2, 3, 5, 5, 7, 7, 11, 11, 11, 11, 13, 13];

fn shift_mix(v: u64) -> u64 {
    v ^ (v >> 47)
}

/// libstdc++ `std::_Hash_bytes` for 64-bit `size_t`.
pub fn hash_bytes(data: &[u8], seed: u64) -> u64 {
    const MUL: u64 = (0xc6a4_a793u64 << 32) + 0x5bd1_e995;
    let aligned = data.len() & !7;
    let mut hash = seed ^ (data.len() as u64).wrapping_mul(MUL);
    let (chunks, _) = data[..aligned].as_chunks::<8>();
    for chunk in chunks {
        let d = shift_mix(u64::from_le_bytes(*chunk).wrapping_mul(MUL)).wrapping_mul(MUL);
        hash ^= d;
        hash = hash.wrapping_mul(MUL);
    }
    let rest = &data[aligned..];
    if !rest.is_empty() {
        // `load_bytes`: the tail's bytes, last one most significant.
        let d = rest.iter().rev().fold(0u64, |acc, &b| (acc << 8) + u64::from(b));
        hash ^= d;
        hash = hash.wrapping_mul(MUL);
    }
    shift_mix(shift_mix(hash).wrapping_mul(MUL))
}

/// `std::hash<std::string>`.
pub fn std_hash(s: &str) -> u64 {
    hash_bytes(s.as_bytes(), 0xc70f_6907)
}

/// "Before the first node" (libstdc++ `_M_before_begin`).
const BEFORE_BEGIN: usize = usize::MAX;

/// The hash libstdc++'s `std::hash<K>` gives a key: `_Hash_bytes` for a string, the value itself for an integer.
pub trait CxxHash {
    fn cxx_hash(&self) -> u64;
}

impl CxxHash for String {
    fn cxx_hash(&self) -> u64 {
        std_hash(self)
    }
}

impl CxxHash for u64 {
    fn cxx_hash(&self) -> u64 {
        *self
    }
}

impl CxxHash for u32 {
    fn cxx_hash(&self) -> u64 {
        u64::from(*self)
    }
}

#[derive(Clone)]
struct Node<K, V> {
    key: K,
    value: V,
    hash: u64,
    next: Option<usize>,
}

/// A default-constructed `std::unordered_map<K, V>` (no bucket hint) as far as insertion, erasure, lookup and
/// iteration order go. A clone keeps the order, as libstdc++'s copy does (`_M_assign` copies the bucket count and
/// the list in its order).
#[derive(Clone)]
pub struct CxxHashMap<K, V> {
    /// Node slots; an erased node's slot is reused.
    nodes: Vec<Option<Node<K, V>>>,
    free: Vec<usize>,
    index: HashMap<K, usize>,
    first: Option<usize>,
    /// The node before each bucket's first node (`BEFORE_BEGIN` for the list's head).
    buckets: Vec<Option<usize>>,
    next_resize: u64,
}

/// `std::unordered_map<std::string, V>`.
pub type CxxUnorderedMap<V> = CxxHashMap<String, V>;

impl<K: std::fmt::Debug, V: std::fmt::Debug> std::fmt::Debug for CxxHashMap<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut m = f.debug_map();
        let mut p = self.first;
        while let Some(i) = p {
            let n = self.nodes[i].as_ref().expect("linked nodes are live");
            m.entry(&n.key, &n.value);
            p = n.next;
        }
        m.finish()
    }
}

impl<K, V> Default for CxxHashMap<K, V> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            free: Vec::new(),
            index: HashMap::new(),
            first: None,
            buckets: vec![None],
            next_resize: 0,
        }
    }
}

impl<K: CxxHash + Hash + Eq + Clone, V> CxxHashMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub fn contains_key<Q: ?Sized + Hash + Eq>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.index.contains_key(key)
    }

    pub fn get<Q: ?Sized + Hash + Eq>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.index.get(key).map(|&i| &self.node(i).value)
    }

    pub fn get_mut<Q: ?Sized + Hash + Eq>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        let i = *self.index.get(key)?;
        Some(&mut self.nodes[i].as_mut().expect("live node").value)
    }

    fn node(&self, i: usize) -> &Node<K, V> {
        self.nodes[i].as_ref().expect("live node")
    }

    fn node_mut(&mut self, i: usize) -> &mut Node<K, V> {
        self.nodes[i].as_mut().expect("live node")
    }

    fn next_of(&self, at: usize) -> Option<usize> {
        if at == BEFORE_BEGIN { self.first } else { self.node(at).next }
    }

    fn set_next(&mut self, at: usize, to: Option<usize>) {
        if at == BEFORE_BEGIN {
            self.first = to;
        } else {
            self.node_mut(at).next = to;
        }
    }

    /// `_Prime_rehash_policy::_M_next_bkt`.
    fn next_bkt(&mut self, n: u64) -> u64 {
        if (n as usize) < FAST_BKT.len() {
            if n == 0 {
                return 1;
            }
            let b = FAST_BKT[n as usize];
            self.next_resize = b;
            return b;
        }
        let i = PRIMES_FROM_6.partition_point(|&p| p < n);
        let b = PRIMES_FROM_6[i.min(PRIMES_FROM_6.len() - 1)];
        self.next_resize = b;
        b
    }

    /// `_Prime_rehash_policy::_M_need_rehash` for one insertion.
    fn need_rehash(&mut self) -> Option<u64> {
        let n_bkt = self.buckets.len() as u64;
        let n = self.len() as u64 + 1;
        if n <= self.next_resize {
            return None;
        }
        let min_bkts = n.max(if self.next_resize == 0 { 11 } else { 0 });
        if min_bkts >= n_bkt {
            return Some(self.next_bkt((min_bkts + 1).max(n_bkt * 2)));
        }
        self.next_resize = n_bkt;
        None
    }

    /// `_M_rehash_aux` (unique keys): the list re-threaded into `n` buckets, in its order.
    fn rehash(&mut self, n: u64) {
        let mut buckets: Vec<Option<usize>> = vec![None; n as usize];
        let mut p = self.first;
        self.first = None;
        let mut bbegin_bkt = 0usize;
        while let Some(i) = p {
            let next = self.node(i).next;
            let bkt = (self.node(i).hash % n) as usize;
            match buckets[bkt] {
                None => {
                    let first = self.first;
                    self.node_mut(i).next = first;
                    self.first = Some(i);
                    buckets[bkt] = Some(BEFORE_BEGIN);
                    if first.is_some() {
                        buckets[bbegin_bkt] = Some(i);
                    }
                    bbegin_bkt = bkt;
                }
                Some(before) => {
                    let after = self.next_of(before);
                    self.node_mut(i).next = after;
                    self.set_next(before, Some(i));
                }
            }
            p = next;
        }
        self.buckets = buckets;
    }

    /// `map[key] = value`: a new key is inserted as libstdc++ inserts it; an existing one keeps its place.
    pub fn insert(&mut self, key: K, value: V) {
        if let Some(&i) = self.index.get(&key) {
            self.node_mut(i).value = value;
            return;
        }
        if let Some(n) = self.need_rehash() {
            self.rehash(n);
        }
        let hash = key.cxx_hash();
        let node = Node { key: key.clone(), value, hash, next: None };
        let i = match self.free.pop() {
            Some(i) => {
                self.nodes[i] = Some(node);
                i
            }
            None => {
                self.nodes.push(Some(node));
                self.nodes.len() - 1
            }
        };
        self.index.insert(key, i);
        let n_bkt = self.buckets.len() as u64;
        let bkt = (hash % n_bkt) as usize;
        match self.buckets[bkt] {
            Some(before) => {
                let after = self.next_of(before);
                self.node_mut(i).next = after;
                self.set_next(before, Some(i));
            }
            None => {
                let first = self.first;
                self.node_mut(i).next = first;
                self.first = Some(i);
                if let Some(nx) = first {
                    let nb = (self.node(nx).hash % n_bkt) as usize;
                    self.buckets[nb] = Some(i);
                }
                self.buckets[bkt] = Some(BEFORE_BEGIN);
            }
        }
    }

    /// `map.erase(key)` (`_M_erase(bkt, prev, n)`, `_M_remove_bucket_begin`).
    pub fn remove<Q: ?Sized + Hash + Eq>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        let i = self.index.remove(key)?;
        let n_bkt = self.buckets.len() as u64;
        let bkt = (self.node(i).hash % n_bkt) as usize;
        let head = self.buckets[bkt].expect("a live node's bucket has a head");
        let mut prev = head;
        while self.next_of(prev) != Some(i) {
            prev = self.next_of(prev).expect("the node is on its bucket's chain");
        }
        let next = self.node(i).next;
        let next_bkt = next.map(|nx| (self.node(nx).hash % n_bkt) as usize);
        if prev == head {
            if next_bkt != Some(bkt) {
                if let Some(nb) = next_bkt {
                    self.buckets[nb] = self.buckets[bkt];
                }
                self.buckets[bkt] = None;
            }
        } else if let Some(nb) = next_bkt
            && nb != bkt
        {
            self.buckets[nb] = Some(prev);
        }
        self.set_next(prev, next);
        let node = self.nodes[i].take().expect("live node");
        self.free.push(i);
        Some(node.value)
    }

    /// The entries in libstdc++'s iteration order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> + '_ {
        let mut p = self.first;
        std::iter::from_fn(move || {
            let i = p?;
            let n = self.node(i);
            p = n.next;
            Some((&n.key, &n.value))
        })
    }

    /// The entries in libstdc++'s iteration order.
    pub fn into_ordered(mut self) -> Vec<(K, V)> {
        let mut order = Vec::with_capacity(self.len());
        let mut p = self.first;
        while let Some(i) = p {
            order.push(i);
            p = self.node(i).next;
        }
        order.into_iter().map(|i| self.nodes[i].take().map(|n| (n.key, n.value)).expect("each node once")).collect()
    }

    /// `map.clear()`: libstdc++ keeps its buckets (and so the rehash threshold).
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.free.clear();
        self.index.clear();
        self.first = None;
        self.buckets.fill(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values printed by a program built with g++ 10 / libstdc++ (the `typesense-build:22.04-gcc10`
    // image): `std::hash<std::string>` and the iteration order of an `unordered_map` filled in this order.

    #[test]
    fn hash_matches_libstdcxx() {
        assert_eq!(std_hash(""), 6142509188972423790);
        assert_eq!(std_hash("a"), 4993892634952068459);
        assert_eq!(std_hash("abcdefgh"), 8664279048047335611);
        assert_eq!(std_hash("abcdefghi"), 13036955925923793583);
        assert_eq!(std_hash("address.city"), 1430444864289334752);
        assert_eq!(std_hash("address.zip"), 16560336926329884753);
    }

    fn order(keys: &[String]) -> Vec<String> {
        let mut m = CxxUnorderedMap::new();
        for k in keys {
            m.insert(k.clone(), ());
        }
        m.into_ordered().into_iter().map(|(k, ())| k).collect()
    }

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(std::string::ToString::to_string).collect()
    }

    fn keys<K: CxxHash + Hash + Eq + Clone + ToString, V>(m: &CxxHashMap<K, V>) -> String {
        m.iter().map(|(k, _)| k.to_string()).collect::<Vec<_>>().join(" ")
    }

    // Printed by `erase.cpp` (inserts, erasures, `clear`; string and uint64_t keys) built with g++ 10.
    #[test]
    fn erase_and_integer_keys_match_libstdcxx() {
        let mut m: CxxUnorderedMap<i32> = CxxHashMap::new();
        for i in 0..20 {
            m.insert(format!("k{i}"), i);
        }
        assert_eq!(keys(&m), "k19 k18 k16 k15 k13 k0 k2 k14 k12 k5 k9 k1 k6 k3 k4 k7 k17 k8 k10 k11");
        for i in [3, 7, 0, 19, 12] {
            assert!(m.remove(&format!("k{i}")).is_some());
        }
        assert_eq!(keys(&m), "k18 k16 k15 k13 k2 k14 k5 k9 k1 k6 k4 k17 k8 k10 k11");
        for i in [7, 30, 31] {
            m.insert(format!("k{i}"), i);
        }
        assert_eq!(keys(&m), "k30 k18 k16 k15 k13 k2 k14 k5 k9 k31 k1 k6 k7 k4 k17 k8 k10 k11");
        m.clear();
        for i in [5, 1, 9] {
            m.insert(format!("k{i}"), i);
        }
        assert_eq!(keys(&m), "k9 k1 k5");

        let mut u: CxxHashMap<u64, ()> = CxxHashMap::new();
        for i in 0..30 {
            u.insert(i, ());
        }
        assert_eq!(keys(&u), "29 12 11 10 9 8 7 6 5 4 3 2 1 0 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28");
        for i in [0, 13, 26, 5] {
            u.remove(&i);
        }
        assert_eq!(keys(&u), "29 12 11 10 9 8 7 6 4 3 2 1 14 15 16 17 18 19 20 21 22 23 24 25 27 28");
        u.insert(100, ());
        u.insert(13, ());
        assert_eq!(keys(&u), "13 100 29 12 11 10 9 8 7 6 4 3 2 1 14 15 16 17 18 19 20 21 22 23 24 25 27 28");

        let mut e: CxxUnorderedMap<()> = CxxHashMap::new();
        for k in ["test_0.0.0.1", ".*_0.0.0.1", ".*_0.0.0.2", "test1_.*"] {
            e.insert(k.to_string(), ());
        }
        assert_eq!(keys(&e), "test1_.* .*_0.0.0.2 .*_0.0.0.1 test_0.0.0.1");
        e.remove(".*_0.0.0.1");
        assert_eq!(keys(&e), "test1_.* .*_0.0.0.2 test_0.0.0.1");
    }

    #[test]
    fn iteration_order_matches_libstdcxx() {
        assert_eq!(order(&strs(&["address.city", "address.zip"])), strs(&["address.zip", "address.city"]));
        assert_eq!(order(&strs(&["a.b", "a.c", "a.d", "a.e"])), strs(&["a.d", "a.c", "a.e", "a.b"]));
        // 40 keys: two rehashes (13 → 29 → 59 buckets).
        let many: Vec<String> = (0..40).map(|i| format!("field_{i}")).collect();
        let want = "field_38 field_35 field_34 field_31 field_29 field_9 field_1 field_28 field_30 field_7 field_33 field_10 \
                    field_32 field_18 field_5 field_14 field_12 field_2 field_36 field_0 field_22 field_8 field_19 field_6 \
                    field_37 field_15 field_26 field_13 field_39 field_16 field_4 field_24 field_27 field_11 field_17 field_3 \
                    field_20 field_21 field_23 field_25";
        assert_eq!(order(&many), want.split_whitespace().map(str::to_string).collect::<Vec<_>>());
    }
}
