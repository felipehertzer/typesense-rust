//! The iteration order of v31's `tsl::htrie_map<char, T>` (include/tsl/htrie_hash.h, array-hash/array_hash.h),
//! which v31 shows wherever it walks a collection's `search_schema` (the natural-language search schema prompt).
//!
//! A hat-trie: the root starts as one hash node; a hash node is an array hash of 32 buckets
//! (`HASH_NODE_DEFAULT_INIT_BUCKETS_COUNT`) with a max load factor of 8 (`HASH_NODE_DEFAULT_MAX_LOAD_FACTOR`),
//! growing ×4 (`power_of_two_growth_policy<4>`) when an insert finds it at its threshold, its entries moved in
//! iteration order. A key's bucket is `std::hash<std::string_view>` (`_Hash_bytes`, v31 builds with C++17) of the
//! part of the key below the node, masked by the bucket count; a bucket keeps its keys in insertion order, an erase
//! closes the gap. A hash node reaching 16,384 keys (`DEFAULT_BURST_THRESHOLD`) bursts into a trie node on the next
//! insert: a key ending there becomes the trie node's value, the others move (in iteration order) into one hash node
//! per first byte, sized `ceil((count + 16) / 8)`. Iteration is depth first: a trie node's value, then its children
//! by byte; a hash node's buckets by index.

use crate::cxx_unordered::hash_bytes;

const INIT_BUCKETS: usize = 32;
const MAX_LOAD_FACTOR: f32 = 8.0;
const GROWTH_FACTOR: usize = 4;
const BURST_THRESHOLD: usize = 16_384;

/// `std::hash<std::string_view>`.
fn str_hash(key: &[u8]) -> u64 {
    hash_bytes(key, 0xc70f_6907)
}

struct HashNode<V> {
    buckets: Vec<Vec<(Vec<u8>, V)>>,
    len: usize,
    threshold: usize,
}

impl<V> HashNode<V> {
    /// `array_hash(bucket_count)` then `max_load_factor(8)`: the count rounded up to a power of two.
    fn with_buckets(count: usize) -> Self {
        let count = count.max(1).next_power_of_two();
        let mut buckets = Vec::with_capacity(count);
        buckets.resize_with(count, Vec::new);
        HashNode { buckets, len: 0, threshold: (count as f32 * MAX_LOAD_FACTOR) as usize }
    }

    fn bucket_of(&self, key: &[u8]) -> usize {
        (str_hash(key) as usize) & (self.buckets.len() - 1)
    }

    fn find(&self, key: &[u8]) -> Option<&V> {
        self.buckets[self.bucket_of(key)].iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn find_mut(&mut self, key: &[u8]) -> Option<&mut V> {
        let b = self.bucket_of(key);
        self.buckets[b].iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `array_hash::emplace`: nothing when the key is there; else grow if at the threshold, then append.
    fn emplace(&mut self, key: Vec<u8>, value: V) -> bool {
        if self.find(&key).is_some() {
            return false;
        }
        if self.len >= self.threshold {
            self.rehash(self.buckets.len() * GROWTH_FACTOR);
        }
        let b = self.bucket_of(&key);
        self.buckets[b].push((key, value));
        self.len += 1;
        true
    }

    /// `rehash_impl`: the entries, in iteration order, appended to their new buckets.
    fn rehash(&mut self, count: usize) {
        let old = std::mem::take(&mut self.buckets);
        let mut grown = HashNode::with_buckets(count);
        for (k, v) in old.into_iter().flatten() {
            let b = grown.bucket_of(&k);
            grown.buckets[b].push((k, v));
        }
        grown.len = self.len;
        *self = grown;
    }

    fn remove(&mut self, key: &[u8]) -> Option<V> {
        let b = self.bucket_of(key);
        let i = self.buckets[b].iter().position(|(k, _)| k == key)?;
        self.len -= 1;
        Some(self.buckets[b].remove(i).1)
    }
}

struct TrieNode<V> {
    value: Option<V>,
    children: Vec<Option<Node<V>>>,
}

impl<V> TrieNode<V> {
    fn new() -> Self {
        let mut children = Vec::with_capacity(256);
        children.resize_with(256, || None);
        TrieNode { value: None, children }
    }

    fn is_empty(&self) -> bool {
        self.value.is_none() && self.children.iter().all(Option::is_none)
    }
}

enum Node<V> {
    Hash(HashNode<V>),
    Trie(Box<TrieNode<V>>),
}

/// `tsl::htrie_map<char, V>` as far as insertion, erasure, lookup and iteration order go.
pub struct HtrieMap<V> {
    root: Option<Node<V>>,
    len: usize,
}

impl<V> Default for HtrieMap<V> {
    fn default() -> Self {
        HtrieMap { root: None, len: 0 }
    }
}

impl<V> HtrieMap<V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `emplace`: the value goes in unless the key is there (the old value kept).
    pub fn emplace(&mut self, key: &str, value: V) -> bool {
        let root = self.root.get_or_insert_with(|| Node::Hash(HashNode::with_buckets(INIT_BUCKETS)));
        let inserted = insert(root, key.as_bytes(), value);
        if inserted {
            self.len += 1;
        }
        inserted
    }

    /// `operator[] = value`: replaces the value of a key that is there, else inserts.
    pub fn insert_or_assign(&mut self, key: &str, value: V) {
        if let Some(v) = self.get_mut(key) {
            *v = value;
        } else {
            self.emplace(key, value);
        }
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        let mut node = self.root.as_ref()?;
        let mut rest = key.as_bytes();
        loop {
            match node {
                Node::Hash(h) => return h.find(rest),
                Node::Trie(t) => match rest.split_first() {
                    None => return t.value.as_ref(),
                    Some((&c, tail)) => {
                        node = t.children[c as usize].as_ref()?;
                        rest = tail;
                    }
                },
            }
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        let mut node = self.root.as_mut()?;
        let mut rest = key.as_bytes();
        loop {
            match node {
                Node::Hash(h) => return h.find_mut(rest),
                Node::Trie(t) => match rest.split_first() {
                    None => return t.value.as_mut(),
                    Some((&c, tail)) => {
                        node = t.children[c as usize].as_mut()?;
                        rest = tail;
                    }
                },
            }
        }
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// `erase(key)`: the key's entry removed from its bucket (the rest keep their order); an emptied hash node or
    /// trie node below the root goes away.
    pub fn remove(&mut self, key: &str) -> Option<V> {
        let root = self.root.as_mut()?;
        let removed = remove(root, key.as_bytes());
        if removed.is_some() {
            self.len -= 1;
        }
        removed
    }

    /// The entries in v31's iteration order.
    pub fn iter(&self) -> Vec<(String, &V)> {
        let mut out = Vec::with_capacity(self.len);
        if let Some(root) = &self.root {
            walk(root, &mut Vec::new(), &mut out);
        }
        out
    }

    pub fn keys(&self) -> Vec<String> {
        self.iter().into_iter().map(|(k, _)| k).collect()
    }
}

fn insert<V>(node: &mut Node<V>, key: &[u8], value: V) -> bool {
    match node {
        Node::Hash(h) => {
            // `insert_in_hash_node`: a full node bursts before the key is even looked up.
            if h.len >= BURST_THRESHOLD {
                let Node::Hash(full) = std::mem::replace(node, Node::Trie(Box::new(TrieNode::new()))) else {
                    unreachable!()
                };
                *node = Node::Trie(Box::new(burst(full)));
                return insert(node, key, value);
            }
            h.emplace(key.to_vec(), value)
        }
        Node::Trie(t) => match key.split_first() {
            None => {
                if t.value.is_some() {
                    return false;
                }
                t.value = Some(value);
                true
            }
            Some((&c, tail)) => match &mut t.children[c as usize] {
                Some(child) => insert(child, tail, value),
                slot @ None => {
                    let mut h = HashNode::with_buckets(INIT_BUCKETS);
                    h.emplace(tail.to_vec(), value);
                    *slot = Some(Node::Hash(h));
                    true
                }
            },
        },
    }
}

/// `burst(hash_node)`: one hash node per first byte, sized for its keys; a key ending here is the trie's value.
fn burst<V>(full: HashNode<V>) -> TrieNode<V> {
    let mut first_char_count = [0usize; 256];
    for (k, _) in full.buckets.iter().flatten() {
        if let Some(&c) = k.first() {
            first_char_count[c as usize] += 1;
        }
    }
    let mut trie = TrieNode::new();
    for (k, v) in full.buckets.into_iter().flatten() {
        match k.split_first() {
            None => trie.value = Some(v),
            Some((&c, tail)) => {
                let slot = &mut trie.children[c as usize];
                if slot.is_none() {
                    let buckets =
                        ((first_char_count[c as usize] + INIT_BUCKETS / 2) as f32 / MAX_LOAD_FACTOR).ceil() as usize;
                    *slot = Some(Node::Hash(HashNode::with_buckets(buckets)));
                }
                if let Some(Node::Hash(h)) = slot {
                    h.emplace(tail.to_vec(), v);
                }
            }
        }
    }
    trie
}

fn remove<V>(node: &mut Node<V>, key: &[u8]) -> Option<V> {
    match node {
        Node::Hash(h) => h.remove(key),
        Node::Trie(t) => match key.split_first() {
            None => t.value.take(),
            Some((&c, tail)) => {
                let child = t.children[c as usize].as_mut()?;
                let removed = remove(child, tail)?;
                let empty = match child {
                    Node::Hash(h) => h.len == 0,
                    Node::Trie(ct) => ct.is_empty(),
                };
                if empty {
                    t.children[c as usize] = None;
                }
                Some(removed)
            }
        },
    }
}

fn walk<'a, V>(node: &'a Node<V>, prefix: &mut Vec<u8>, out: &mut Vec<(String, &'a V)>) {
    match node {
        Node::Hash(h) => {
            for (k, v) in h.buckets.iter().flatten() {
                let mut full = prefix.clone();
                full.extend_from_slice(k);
                out.push((String::from_utf8_lossy(&full).into_owned(), v));
            }
        }
        Node::Trie(t) => {
            if let Some(v) = &t.value {
                out.push((String::from_utf8_lossy(prefix).into_owned(), v));
            }
            for (c, child) in t.children.iter().enumerate() {
                if let Some(child) = child {
                    prefix.push(c as u8);
                    walk(child, prefix, out);
                    prefix.pop();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v31 natural_language_search_model_manager_test `GetSchemaPromptSuccess`: fields title, price, category, tags
    /// list as price, category, title, tags.
    #[test]
    fn schema_order_of_a_small_collection() {
        let mut m = HtrieMap::new();
        for f in ["title", "price", "category", "tags"] {
            m.emplace(f, ());
        }
        assert_eq!(m.keys(), ["price", "category", "title", "tags"]);
    }

    #[test]
    fn emplace_keeps_and_assign_replaces() {
        let mut m = HtrieMap::new();
        assert!(m.emplace("a", 1));
        assert!(!m.emplace("a", 2));
        assert_eq!(m.get("a"), Some(&1));
        m.insert_or_assign("a", 3);
        assert_eq!(m.get("a"), Some(&3));
        assert_eq!(m.remove("a"), Some(3));
        assert!(m.is_empty());
    }

    /// Past 256 keys the root grows to 128 buckets; past 16,384 it bursts. Every key stays reachable and listed
    /// once, and erasing re-adds at the end of its bucket.
    #[test]
    fn growth_and_burst_keep_every_key() {
        let mut m = HtrieMap::new();
        let keys: Vec<String> = (0..20_000).map(|i| format!("f{i}")).collect();
        for (i, k) in keys.iter().enumerate() {
            assert!(m.emplace(k, i));
        }
        assert_eq!(m.len(), keys.len());
        let listed = m.iter();
        assert_eq!(listed.len(), keys.len());
        for (k, v) in &listed {
            assert_eq!(keys[**v], *k);
            assert_eq!(m.get(k), Some(*v));
        }
        assert_eq!(m.remove("f7"), Some(7));
        assert!(m.get("f7").is_none());
        assert_eq!(m.len(), keys.len() - 1);
    }
}
