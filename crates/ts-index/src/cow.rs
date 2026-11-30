//! Containers shared between index versions: a clone copies the pointers to their chunks, and a
//! write copies only the chunk it changes, when another version still holds it. A write batch makes the next version
//! from a clone of the current one, so searches keep reading theirs while it runs.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};
use std::sync::Arc;

/// Entries per chunk.
const CHUNK: usize = 1024;

/// A vector by index in chunks; entries never written read as `fill`.
#[derive(Debug, Clone)]
pub struct CowVec<T: Clone> {
    chunks: Vec<Arc<[T]>>,
    len: usize,
    fill: T,
}

impl<T: Clone> CowVec<T> {
    pub fn new(fill: T) -> Self {
        CowVec { chunks: Vec::new(), len: 0, fill }
    }

    pub fn from_vec(v: Vec<T>, fill: T) -> Self {
        let len = v.len();
        let mut chunks = Vec::with_capacity(len.div_ceil(CHUNK));
        for c in v.chunks(CHUNK) {
            let mut c = c.to_vec();
            c.resize(CHUNK, fill.clone());
            chunks.push(Arc::from(c));
        }
        CowVec { chunks, len, fill }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        (i < self.len).then(|| &self.chunks[i / CHUNK][i % CHUNK])
    }

    /// The entry at `i`, the vector grown with `fill` up to it first.
    pub fn get_mut(&mut self, i: usize) -> &mut T {
        if i >= self.len {
            let need = (i + 1).div_ceil(CHUNK);
            while self.chunks.len() < need {
                self.chunks.push(Arc::from(vec![self.fill.clone(); CHUNK]));
            }
            self.len = i + 1;
        }
        let chunk = &mut self.chunks[i / CHUNK];
        if Arc::get_mut(chunk).is_none() {
            *chunk = Arc::from(chunk.to_vec());
        }
        &mut Arc::get_mut(chunk).expect("unique after the copy")[i % CHUNK]
    }

    pub fn set(&mut self, i: usize, v: T) {
        *self.get_mut(i) = v;
    }

    pub fn push(&mut self, v: T) {
        let i = self.len;
        self.set(i, v);
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        self.chunks.iter().flat_map(|c| c.iter()).take(self.len)
    }

    pub fn to_vec(&self) -> Vec<T> {
        self.iter().cloned().collect()
    }

    pub fn heap_bytes(&self) -> usize {
        self.chunks.len() * (CHUNK * std::mem::size_of::<T>() + 16)
    }
}

/// A `SeqMap` bucket: its keys ascending, where each key's values end in `vals`, and every value in key order. An
/// entry costs its key, its end and its values: a box per entry (a 24-byte pair and an allocation, rounded up)
/// took ~10 GB's facets and reference columns at 8.85M documents to twice that.
#[derive(Debug, Clone)]
struct Slices<T> {
    keys: Vec<u32>,
    ends: Vec<u32>,
    vals: Vec<T>,
}

impl<T> Default for Slices<T> {
    fn default() -> Self {
        Slices { keys: Vec::new(), ends: Vec::new(), vals: Vec::new() }
    }
}

impl<T> Slices<T> {
    fn range(&self, i: usize) -> std::ops::Range<usize> {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        start..self.ends[i] as usize
    }

    fn slice(&self, i: usize) -> &[T] {
        &self.vals[self.range(i)]
    }

    /// Moves the ends of the entries from `i` on by `delta` values.
    fn shift(&mut self, i: usize, delta: isize) {
        for e in &mut self.ends[i..] {
            *e = (*e as isize + delta) as u32;
        }
    }
}

/// A map from sequence id to a slice of values, in buckets of `CHUNK` consecutive ids (`Slices`), each shared
/// between index versions until written.
#[derive(Debug, Clone)]
pub struct SeqMap<T: Clone> {
    buckets: Vec<Option<Arc<Slices<T>>>>,
    len: usize,
}

impl<T: Clone> Default for SeqMap<T> {
    fn default() -> Self {
        SeqMap { buckets: Vec::new(), len: 0 }
    }
}

impl<T: Clone> SeqMap<T> {
    fn bucket(&self, k: u32) -> Option<&Slices<T>> {
        self.buckets.get(k as usize / CHUNK)?.as_deref()
    }

    pub fn get(&self, k: u32) -> Option<&[T]> {
        let b = self.bucket(k)?;
        b.keys.binary_search(&k).ok().map(|i| b.slice(i))
    }

    fn bucket_mut(&mut self, k: u32) -> &mut Slices<T> {
        let b = k as usize / CHUNK;
        if self.buckets.len() <= b {
            self.buckets.resize(b + 1, None);
        }
        Arc::make_mut(self.buckets[b].get_or_insert_with(Default::default))
    }

    /// Sets `k`'s values (an empty slice is kept as an entry).
    pub fn insert(&mut self, k: u32, v: &[T]) {
        let b = self.bucket_mut(k);
        match b.keys.binary_search(&k) {
            Ok(i) => {
                let r = b.range(i);
                let delta = v.len() as isize - r.len() as isize;
                b.vals.splice(r, v.iter().cloned());
                b.shift(i, delta);
            }
            Err(i) => {
                let at = if i == 0 { 0 } else { b.ends[i - 1] as usize };
                b.vals.splice(at..at, v.iter().cloned());
                b.keys.insert(i, k);
                b.ends.insert(i, at as u32);
                b.shift(i, v.len() as isize);
                self.len += 1;
            }
        }
    }

    pub fn remove(&mut self, k: u32) -> Option<Vec<T>> {
        let i = self.bucket(k)?.keys.binary_search(&k).ok()?;
        let b = self.bucket_mut(k);
        let r = b.range(i);
        let n = r.len() as isize;
        let v: Vec<T> = b.vals.drain(r).collect();
        b.keys.remove(i);
        b.ends.remove(i);
        b.shift(i, -n);
        if b.keys.is_empty() {
            self.buckets[k as usize / CHUNK] = None;
        }
        self.len -= 1;
        Some(v)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// A reader for keys asked in ascending order (`SeqCursor::get`).
    pub fn cursor(&self) -> SeqCursor<'_, T> {
        SeqCursor { map: self, bucket: usize::MAX, pos: 0 }
    }

    /// Every entry, keys ascending.
    pub fn sorted(&self) -> Vec<(u32, &[T])> {
        self.buckets.iter().flatten().flat_map(|b| (0..b.keys.len()).map(move |i| (b.keys[i], b.slice(i)))).collect()
    }

    pub fn values(&self) -> impl Iterator<Item = &[T]> + '_ {
        self.buckets.iter().flatten().flat_map(|b| (0..b.keys.len()).map(move |i| b.slice(i)))
    }

    /// Releases the buckets' spare capacity (a bulk load grows them a value at a time); a bucket another version
    /// shares is left as it is.
    pub fn shrink_to_fit(&mut self) {
        for b in self.buckets.iter_mut().flatten() {
            if let Some(b) = Arc::get_mut(b) {
                b.keys.shrink_to_fit();
                b.ends.shrink_to_fit();
                b.vals.shrink_to_fit();
            }
        }
    }

    /// Heap bytes held, the values included.
    pub fn heap_bytes(&self) -> usize {
        self.buckets.len() * 8
            + self
                .buckets
                .iter()
                .flatten()
                .map(|b| {
                    16 + 72
                        + b.keys.capacity() * 4
                        + b.ends.capacity() * 4
                        + b.vals.capacity() * std::mem::size_of::<T>()
                })
                .sum::<usize>()
    }
}

/// `SeqMap::get` for keys in ascending order: each lookup starts where the last one ended, so a walk over the
/// documents of a result reads each bucket once instead of searching it per document. A key below the last one
/// is still found (searched from the bucket's start).
pub struct SeqCursor<'a, T: Clone> {
    map: &'a SeqMap<T>,
    bucket: usize,
    pos: usize,
}

impl<'a, T: Clone> SeqCursor<'a, T> {
    pub fn get(&mut self, k: u32) -> Option<&'a [T]> {
        let b = k as usize / CHUNK;
        let s: &'a Slices<T> = self.map.buckets.get(b)?.as_deref()?;
        let keys = &s.keys;
        if b != self.bucket || keys.get(self.pos.wrapping_sub(1)).is_some_and(|&e| e >= k) {
            self.bucket = b;
            self.pos = 0;
        }
        // The next entries first (a dense walk), else a search of the rest of the bucket.
        if keys.get(self.pos).is_some_and(|&e| e < k) {
            self.pos += 1;
            if keys.get(self.pos).is_some_and(|&e| e < k) {
                self.pos += keys[self.pos..].partition_point(|&e| e < k);
            }
        }
        match keys.get(self.pos) {
            Some(&e) if e == k => {
                self.pos += 1;
                Some(s.slice(self.pos - 1))
            }
            _ => None,
        }
    }
}

/// Strings by index in chunks of `CHUNK`, each chunk one buffer and where each of its strings ends: a string costs
/// its bytes and 4 (an `Arc<str>` each cost a 16-byte pointer, a 16-byte header and the allocator's rounding).
#[derive(Debug, Clone, Default)]
pub struct CowStrs {
    chunks: Vec<Arc<StrChunk>>,
    len: usize,
}

#[derive(Debug, Clone, Default)]
struct StrChunk {
    text: String,
    ends: Vec<u32>,
}

impl StrChunk {
    fn range(&self, j: usize) -> std::ops::Range<usize> {
        let start = if j == 0 { 0 } else { self.ends[j - 1] as usize };
        start..self.ends[j] as usize
    }
}

impl CowStrs {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, i: usize) -> Option<&str> {
        if i >= self.len {
            return None;
        }
        let c = &self.chunks[i / CHUNK];
        Some(&c.text[c.range(i % CHUNK)])
    }

    pub fn push(&mut self, v: &str) {
        if self.len.is_multiple_of(CHUNK) {
            self.chunks.push(Arc::default());
        }
        let c = Arc::make_mut(self.chunks.last_mut().expect("a chunk"));
        c.text.push_str(v);
        c.ends.push(c.text.len() as u32);
        self.len += 1;
    }

    /// Sets the string at `i`; entries before it never set read as "".
    pub fn set(&mut self, i: usize, v: &str) {
        while self.len < i {
            self.push("");
        }
        if i == self.len {
            self.push(v);
            return;
        }
        let c = Arc::make_mut(&mut self.chunks[i / CHUNK]);
        let j = i % CHUNK;
        let r = c.range(j);
        let delta = v.len() as i64 - r.len() as i64;
        c.text.replace_range(r, v);
        for e in &mut c.ends[j..] {
            *e = (*e as i64 + delta) as u32;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> + '_ {
        self.chunks.iter().flat_map(|c| (0..c.ends.len()).map(move |j| &c.text[c.range(j)]))
    }

    /// Releases the chunks' spare capacity (those another version shares are left as they are).
    pub fn shrink_to_fit(&mut self) {
        for c in &mut self.chunks {
            if let Some(c) = Arc::get_mut(c) {
                c.text.shrink_to_fit();
                c.ends.shrink_to_fit();
            }
        }
    }

    pub fn heap_bytes(&self) -> usize {
        self.chunks.capacity() * 8
            + self.chunks.iter().map(|c| 16 + 48 + c.text.capacity() + c.ends.capacity() * 4).sum::<usize>()
    }
}

/// Ids keyed by the strings they stand for, which live in a `CowStrs` (an id's string is at its index): the table
/// holds only the ids (open addressing, 4 bytes a slot), hashing and comparing through the strings. In buckets by
/// hash that double as `HashBuckets`' do, so a write copies one small bucket of a shared table. An id's entry goes
/// before its string changes, and comes after its string is set.
#[derive(Debug, Clone, Default)]
pub struct IdTable {
    buckets: Vec<Arc<IdBucket>>,
    len: usize,
}

#[derive(Debug, Clone)]
struct IdBucket {
    /// A power of two of slots: an id, `ID_EMPTY` or `ID_GONE`.
    slots: Box<[u32]>,
    /// Slots not empty (ids and removed ones).
    used: usize,
}

const ID_EMPTY: u32 = u32::MAX;
const ID_GONE: u32 = u32::MAX - 1;

fn str_hash(s: &str) -> u64 {
    rustc_hash::FxBuildHasher.hash_one(s)
}

impl IdBucket {
    fn with_slots(n: usize) -> Self {
        IdBucket { slots: vec![ID_EMPTY; n.next_power_of_two().max(8)].into_boxed_slice(), used: 0 }
    }

    /// The slot holding the id `eq` accepts among those of hash `h`.
    fn find(&self, h: u64, eq: impl Fn(u32) -> bool) -> Option<usize> {
        let mask = self.slots.len() - 1;
        let mut i = h as usize & mask;
        loop {
            match self.slots[i] {
                ID_EMPTY => return None,
                ID_GONE => {}
                id if eq(id) => return Some(i),
                _ => {}
            }
            i = (i + 1) & mask;
        }
    }

    /// Puts `id` (not in the bucket) in a free slot of its probe sequence.
    fn put(&mut self, h: u64, id: u32) {
        let mask = self.slots.len() - 1;
        let mut i = h as usize & mask;
        while self.slots[i] != ID_EMPTY && self.slots[i] != ID_GONE {
            i = (i + 1) & mask;
        }
        if self.slots[i] == ID_EMPTY {
            self.used += 1;
        }
        self.slots[i] = id;
    }

    fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.slots.iter().copied().filter(|&id| id != ID_EMPTY && id != ID_GONE)
    }
}

impl IdTable {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, s: &str, strs: &CowStrs) -> Option<u32> {
        if self.buckets.is_empty() {
            return None;
        }
        let h = str_hash(s);
        let b = &self.buckets[(h >> (u64::BITS - self.buckets.len().trailing_zeros())) as usize];
        b.find(h, |id| strs.get(id as usize) == Some(s)).map(|i| b.slots[i])
    }

    fn bucket_of(&self, h: u64) -> usize {
        (h >> (u64::BITS - self.buckets.len().trailing_zeros())) as usize
    }

    /// `n` buckets (a power of two) holding the ids of `ids`.
    fn rebuild(&mut self, n: usize, ids: Vec<u32>, strs: &CowStrs) {
        let mut per: Vec<Vec<(u64, u32)>> = vec![Vec::new(); n];
        let shift = u64::BITS - n.trailing_zeros();
        for id in ids {
            let h = str_hash(strs.get(id as usize).unwrap_or(""));
            per[(h >> shift) as usize].push((h, id));
        }
        self.buckets = per
            .into_iter()
            .map(|entries| {
                let mut b = IdBucket::with_slots(entries.len() * 2);
                for (h, id) in entries {
                    b.put(h, id);
                }
                Arc::new(b)
            })
            .collect();
    }

    /// A table of `ids` (each a distinct string of `strs`).
    pub fn build(ids: impl Iterator<Item = u32>, strs: &CowStrs) -> Self {
        let ids: Vec<u32> = ids.collect();
        let mut t = IdTable { buckets: Vec::new(), len: ids.len() };
        let n = (ids.len() / BUCKET_LOAD).next_power_of_two().max(HASH_BUCKETS);
        t.rebuild(n, ids, strs);
        t
    }

    /// Adds `id`, whose string `strs` holds already and no other id has.
    pub fn insert(&mut self, id: u32, strs: &CowStrs) {
        if self.buckets.is_empty() || self.len >= self.buckets.len() * BUCKET_LOAD {
            let n = if self.buckets.is_empty() { HASH_BUCKETS } else { self.buckets.len() * 2 };
            let ids: Vec<u32> = self.buckets.iter().flat_map(|b| b.ids()).collect();
            self.rebuild(n, ids, strs);
        }
        let h = str_hash(strs.get(id as usize).unwrap_or(""));
        let bi = self.bucket_of(h);
        let b = Arc::make_mut(&mut self.buckets[bi]);
        if (b.used + 1) * 4 > b.slots.len() * 3 {
            // Mostly full of ids or removed slots: rebuilt with room for twice its ids.
            let live: Vec<u32> = b.ids().collect();
            let mut nb = IdBucket::with_slots((live.len() + 1) * 2);
            for x in live {
                nb.put(str_hash(strs.get(x as usize).unwrap_or("")), x);
            }
            *b = nb;
        }
        b.put(h, id);
        self.len += 1;
    }

    /// Removes the id of `s` (while `strs` still holds it); the id.
    pub fn remove(&mut self, s: &str, strs: &CowStrs) -> Option<u32> {
        if self.buckets.is_empty() {
            return None;
        }
        let h = str_hash(s);
        let bi = self.bucket_of(h);
        let i = self.buckets[bi].find(h, |id| strs.get(id as usize) == Some(s))?;
        let b = Arc::make_mut(&mut self.buckets[bi]);
        let id = std::mem::replace(&mut b.slots[i], ID_GONE);
        self.len -= 1;
        Some(id)
    }

    pub fn heap_bytes(&self) -> usize {
        self.buckets.capacity() * 8 + self.buckets.iter().map(|b| 16 + 32 + b.slots.len() * 4).sum::<usize>()
    }
}

/// A hash map in buckets by key hash, for maps keyed by something other than a sequence id. The buckets double
/// when they average `BUCKET_LOAD` entries, so a write copies a few small buckets however large the map grows (a
/// fixed number of buckets made each bucket, and so each write, grow with the map).
#[derive(Debug, Clone)]
pub struct HashBuckets<K: Clone + Eq + Hash, V: Clone> {
    buckets: Vec<Arc<HashMap<K, V>>>,
    len: usize,
}

/// Buckets of a `HashBuckets` when its first entry comes (a power of two).
const HASH_BUCKETS: usize = 256;

/// Entries per bucket, on average, before the buckets double.
const BUCKET_LOAD: usize = 64;

impl<K: Clone + Eq + Hash, V: Clone> Default for HashBuckets<K, V> {
    fn default() -> Self {
        HashBuckets { buckets: Vec::new(), len: 0 }
    }
}

/// The bucket of `k` among `n` (a power of two): the hash's top bits, which FxHash mixes best.
fn bucket_of<Q: Hash + ?Sized>(k: &Q, n: usize) -> usize {
    let h = rustc_hash::FxBuildHasher.hash_one(k);
    (h >> (u64::BITS - n.trailing_zeros())) as usize
}

impl<K: Clone + Eq + Hash, V: Clone> HashBuckets<K, V> {
    pub fn get<Q>(&self, k: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        if self.buckets.is_empty() {
            return None;
        }
        self.buckets[bucket_of(k, self.buckets.len())].get(k)
    }

    fn bucket_mut(&mut self, b: usize) -> &mut HashMap<K, V> {
        Arc::make_mut(&mut self.buckets[b])
    }

    /// Twice the buckets (the first ones when there are none), the entries moved to theirs.
    fn grow(&mut self) {
        let n = if self.buckets.is_empty() { HASH_BUCKETS } else { self.buckets.len() * 2 };
        let mut next: Vec<HashMap<K, V>> = (0..n).map(|_| HashMap::new()).collect();
        for (k, v) in self.iter() {
            next[bucket_of(k, n)].insert(k.clone(), v.clone());
        }
        self.buckets = next.into_iter().map(Arc::new).collect();
    }

    pub fn insert(&mut self, k: K, v: V) -> Option<V> {
        if self.buckets.is_empty() || self.len >= self.buckets.len() * BUCKET_LOAD {
            self.grow();
        }
        let b = bucket_of(&k, self.buckets.len());
        let old = self.bucket_mut(b).insert(k, v);
        if old.is_none() {
            self.len += 1;
        }
        old
    }

    pub fn remove<Q>(&mut self, k: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        if self.buckets.is_empty() {
            return None;
        }
        let b = bucket_of(k, self.buckets.len());
        if !self.buckets[b].contains_key(k) {
            return None;
        }
        let old = self.bucket_mut(b).remove(k);
        if old.is_some() {
            self.len -= 1;
        }
        old
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> + '_ {
        self.buckets.iter().flat_map(|m| m.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cursor answers what `get` answers, for keys in ascending order (dense, sparse, repeated) and out of it.
    #[test]
    fn a_seq_cursor_gets_what_get_gets() {
        let mut m: SeqMap<u32> = SeqMap::default();
        let mut rnd = crate::xorshift(0x5EC0_C0DEu64);
        for _ in 0..6000 {
            let k = rnd(20_000) as u32;
            m.insert(k, &[k * 3]);
        }
        for step in [1u32, 2, 7, 300, 5000] {
            let mut c = m.cursor();
            let mut k = 0u32;
            while k < 21_000 {
                assert_eq!(c.get(k), m.get(k), "step {step} key {k}");
                assert_eq!(c.get(k), m.get(k), "asked again {k}");
                k += step;
            }
        }
        let mut c = m.cursor();
        for _ in 0..3000 {
            let k = rnd(21_000) as u32;
            assert_eq!(c.get(k), m.get(k), "random {k}");
        }
    }

    /// The flat buckets give what a map of boxed slices gives through inserts (new keys, replaced values longer,
    /// shorter, empty), removals and a clone taken midway, which keeps its own entries; `sorted`, `values` and
    /// `len` agree, and a shrink changes nothing read.
    #[test]
    fn a_seq_map_of_slices_reads_as_a_map_of_boxes() {
        use std::collections::BTreeMap;
        let mut m: SeqMap<u32> = SeqMap::default();
        let mut model: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut rnd = crate::xorshift(0xB0C5_11CEu64);
        type Model = BTreeMap<u32, Vec<u32>>;
        let mut frozen: Option<(SeqMap<u32>, Model)> = None;
        for step in 0..20_000 {
            let k = rnd(5_000) as u32;
            if rnd(4) == 0 {
                assert_eq!(m.remove(k), model.remove(&k), "remove {k}");
            } else {
                let v: Vec<u32> = (0..rnd(6) as u32).map(|i| k ^ i).collect();
                m.insert(k, &v);
                model.insert(k, v);
            }
            if step == 9_000 {
                frozen = Some((m.clone(), model.clone()));
            }
        }
        let check = |m: &SeqMap<u32>, model: &Model| {
            assert_eq!(m.len(), model.len());
            for k in 0..5_100 {
                assert_eq!(m.get(k), model.get(&k).map(Vec::as_slice), "get {k}");
            }
            let sorted: Vec<(u32, Vec<u32>)> = m.sorted().into_iter().map(|(k, v)| (k, v.to_vec())).collect();
            assert_eq!(sorted, model.iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>());
            assert_eq!(
                m.values().map(<[u32]>::to_vec).collect::<Vec<_>>(),
                model.values().cloned().collect::<Vec<_>>()
            );
        };
        check(&m, &model);
        let (old, old_model) = frozen.expect("taken");
        check(&old, &old_model);
        m.shrink_to_fit();
        check(&m, &model);
    }

    /// Strings set, replaced (longer, shorter, emptied), pushed past chunk ends and read back as a vector of
    /// strings would; a clone taken midway keeps its own.
    #[test]
    fn cow_strs_read_as_a_vector_of_strings() {
        let mut a = CowStrs::default();
        let mut model: Vec<String> = Vec::new();
        let mut rnd = crate::xorshift(0x57A5_0001u64);
        let mut frozen = None;
        for step in 0..12_000 {
            let i = rnd(model.len() as u64 + 3) as usize;
            let n = step.to_string();
            let v: String = "é-x".repeat(rnd(4) as usize) + &n[..(rnd(3) as usize).min(n.len())];
            while model.len() < i {
                model.push(String::new());
            }
            if i == model.len() {
                model.push(v.clone());
            } else {
                model[i] = v.clone();
            }
            a.set(i, &v);
            if step == 5_000 {
                frozen = Some((a.clone(), model.clone()));
            }
        }
        let check = |a: &CowStrs, m: &Vec<String>| {
            assert_eq!(a.len(), m.len());
            for (i, v) in m.iter().enumerate() {
                assert_eq!(a.get(i), Some(v.as_str()), "{i}");
            }
            assert_eq!(a.get(m.len()), None);
            assert_eq!(a.iter().collect::<Vec<_>>(), m.iter().map(String::as_str).collect::<Vec<_>>());
        };
        check(&a, &model);
        let (b, bm) = frozen.expect("taken");
        check(&b, &bm);
        a.shrink_to_fit();
        check(&a, &model);
    }

    /// The id table finds what a map from string to id finds through adds and removals (ids reused, many
    /// removals, growth past several bucket doublings), and a clone keeps its own entries.
    #[test]
    fn an_id_table_finds_what_a_string_map_finds() {
        let mut strs = CowStrs::default();
        let mut t = IdTable::default();
        let mut model: HashMap<String, u32> = HashMap::new();
        let mut free: Vec<u32> = Vec::new();
        let mut rnd = crate::xorshift(0x1D7A_B1E5u64);
        let mut frozen = None;
        for step in 0..60_000 {
            let v = format!("v{}", rnd(40_000));
            match model.get(&v).copied() {
                Some(id) if rnd(3) == 0 => {
                    assert_eq!(t.remove(&v, &strs), Some(id));
                    strs.set(id as usize, "");
                    model.remove(&v);
                    free.push(id);
                }
                Some(id) => assert_eq!(t.get(&v, &strs), Some(id)),
                None => {
                    assert_eq!(t.get(&v, &strs), None);
                    let id = free.pop().unwrap_or(strs.len() as u32);
                    strs.set(id as usize, &v);
                    t.insert(id, &strs);
                    model.insert(v, id);
                }
            }
            if step == 30_000 {
                frozen = Some((t.clone(), strs.clone(), model.clone()));
            }
        }
        let check = |t: &IdTable, strs: &CowStrs, model: &HashMap<String, u32>| {
            assert_eq!(t.len(), model.len());
            for n in 0..40_000 {
                let v = format!("v{n}");
                assert_eq!(t.get(&v, strs), model.get(&v).copied(), "{v}");
            }
        };
        check(&t, &strs, &model);
        let (ft, fs, fm) = frozen.expect("taken");
        check(&ft, &fs, &fm);
        let built = IdTable::build(model.values().copied(), &strs);
        check(&built, &strs, &model);
    }

    #[test]
    fn a_clone_keeps_its_values_when_the_original_changes() {
        let mut a = CowVec::from_vec((0..3000i64).collect(), -1);
        let snapshot = a.clone();
        a.set(5, 50);
        a.set(5000, 7);
        assert_eq!((snapshot.get(5), snapshot.get(5000), snapshot.len()), (Some(&5), None, 3000));
        assert_eq!((a.get(5), a.get(4000), a.get(5000), a.len()), (Some(&50), Some(&-1), Some(&7), 5001));
        assert!(Arc::ptr_eq(&a.chunks[1], &snapshot.chunks[1]), "untouched chunks stay shared");

        let mut m: SeqMap<i64> = SeqMap::default();
        m.insert(3, &[30]);
        m.insert(70_000, &[1]);
        let before = m.clone();
        m.remove(3);
        m.insert(4, &[40, 41]);
        assert_eq!((before.get(3), before.get(4), before.len()), (Some(&[30][..]), None, 2));
        assert_eq!(m.sorted(), vec![(4, &[40, 41][..]), (70_000, &[1][..])]);

        let mut h: HashBuckets<Box<str>, u32> = HashBuckets::default();
        h.insert("a".into(), 1);
        let before = h.clone();
        h.insert("b".into(), 2);
        h.remove("a");
        assert_eq!(
            (before.get("a"), before.get("b"), h.get("a"), h.get("b"), h.len()),
            (Some(&1), None, None, Some(&2), 1)
        );
    }

    #[test]
    fn hash_buckets_grow_and_a_write_copies_one_small_bucket() {
        let mut h: HashBuckets<String, u32> = HashBuckets::default();
        let n = HASH_BUCKETS * BUCKET_LOAD * 5;
        for i in 0..n as u32 {
            h.insert(format!("v{i}"), i);
        }
        assert_eq!(h.len(), n);
        assert!(h.buckets.len() >= n / BUCKET_LOAD, "{} buckets for {n} entries", h.buckets.len());
        assert!(h.buckets.iter().all(|b| b.len() <= BUCKET_LOAD * 4), "no bucket holds a large share");
        assert!((0..n as u32).all(|i| h.get(format!("v{i}").as_str()) == Some(&i)));
        let snapshot = h.clone();
        h.insert("new".into(), 7);
        h.remove("v3");
        let copied = h.buckets.iter().zip(&snapshot.buckets).filter(|(a, b)| !Arc::ptr_eq(a, b)).count();
        assert!(copied <= 2, "{copied} buckets copied by two writes");
        assert_eq!(
            (snapshot.get("new"), snapshot.get("v3"), h.get("new"), h.get("v3")),
            (None, Some(&3), Some(&7), None)
        );
    }
}
