//! Facet values of one field (v31 `facet_index_v4`, src/facet_index.cpp): each distinct value string gets
//! an id, and each document keeps the ids of its values in order.
//!
//! A single-valued document's id sits in a column indexed by seq_id; a document with several values keeps
//! them in a side map. A value's id is freed when its last document goes and reused by the next new value.

use crate::cow::{CowStrs, CowVec, IdTable, SeqMap};

/// No value in the column.
const NONE: u32 = u32::MAX;
/// Several values: see `multi`.
const MULTI: u32 = u32::MAX - 1;

#[derive(Debug, Clone)]
pub struct FacetField {
    /// Value strings by id (empty once freed).
    values: CowStrs,
    /// Documents holding each value.
    refs: CowVec<u32>,
    /// Each value's id (through `values`).
    ids: IdTable,
    free: Vec<u32>,
    /// By seq_id: the document's only value id, `NONE` or `MULTI`.
    single: CowVec<u32>,
    multi: SeqMap<u32>,
    /// Documents with at least one value.
    docs: usize,
    /// Holdings that repeat a value already in their document (`[a, a]` holds `a` twice): while 0, a value's
    /// `refs` is the number of documents holding it (`doc_count`).
    repeats: usize,
}

/// How many of `ids` repeat a value earlier in them.
fn repeats_in(ids: &[u32]) -> usize {
    if ids.len() < 2 {
        return 0;
    }
    let mut sorted = ids.to_vec();
    sorted.sort_unstable();
    sorted.windows(2).filter(|w| w[0] == w[1]).count()
}

impl Default for FacetField {
    fn default() -> Self {
        FacetField {
            values: CowStrs::default(),
            refs: CowVec::new(0),
            ids: IdTable::default(),
            free: Vec::new(),
            single: CowVec::new(NONE),
            multi: SeqMap::default(),
            docs: 0,
            repeats: 0,
        }
    }
}

impl FacetField {
    fn intern(&mut self, v: &str) -> u32 {
        if let Some(id) = self.ids.get(v, &self.values) {
            *self.refs.get_mut(id as usize) += 1;
            return id;
        }
        let id = match self.free.pop() {
            Some(id) => id,
            None => self.values.len() as u32,
        };
        self.values.set(id as usize, v);
        self.refs.set(id as usize, 1);
        self.ids.insert(id, &self.values);
        id
    }

    fn release(&mut self, id: u32) {
        let r = self.refs.get_mut(id as usize);
        *r -= 1;
        if *r == 0 {
            self.ids.remove(self.values.get(id as usize).unwrap_or(""), &self.values);
            self.values.set(id as usize, "");
            self.free.push(id);
        }
    }

    /// Adds `vals` after the document's current values (v31 inserts one element at a time).
    pub fn insert(&mut self, seq_id: u32, vals: &[String]) {
        if vals.is_empty() {
            return;
        }
        let mut ids: Vec<u32> = self.doc_values(seq_id).to_vec();
        for v in vals {
            ids.push(self.intern(v));
        }
        self.set(seq_id, ids);
    }

    fn set(&mut self, seq_id: u32, ids: Vec<u32>) {
        self.repeats = self.repeats - repeats_in(self.doc_values(seq_id)) + repeats_in(&ids);
        let had = !self.doc_values(seq_id).is_empty();
        let slot = self.single.get_mut(seq_id as usize);
        let was_multi = *slot == MULTI;
        match ids.len() {
            0 => *slot = NONE,
            1 => *slot = ids[0],
            _ => *slot = MULTI,
        }
        if ids.len() > 1 {
            self.multi.insert(seq_id, &ids);
        } else if was_multi {
            self.multi.remove(seq_id);
        }
        let has = !self.doc_values(seq_id).is_empty();
        match (had, has) {
            (false, true) => self.docs += 1,
            (true, false) => self.docs -= 1,
            _ => {}
        }
    }

    /// Drops every value of the document.
    pub fn remove(&mut self, seq_id: u32) {
        let ids = self.doc_values(seq_id).to_vec();
        if ids.is_empty() {
            return;
        }
        self.set(seq_id, Vec::new());
        for id in ids {
            self.release(id);
        }
    }

    /// The document's value ids, in order.
    pub fn doc_values(&self, seq_id: u32) -> &[u32] {
        match self.single.get(seq_id as usize) {
            None | Some(&NONE) => &[],
            Some(&MULTI) => self.multi.get(seq_id).unwrap_or(&[]),
            Some(v) => std::slice::from_ref(v),
        }
    }

    /// `doc_values` for documents asked in ascending order (a result's), without a search per document.
    pub fn cursor(&self) -> FacetCursor<'_> {
        FacetCursor { ff: self, multi: self.multi.cursor() }
    }

    /// The string of a value id.
    pub fn value(&self, id: u32) -> &str {
        self.values.get(id as usize).unwrap_or("")
    }

    /// One past the highest value id (for arrays indexed by value id).
    pub fn id_bound(&self) -> usize {
        self.values.len()
    }

    /// Distinct values held.
    pub fn num_values(&self) -> usize {
        self.ids.len()
    }

    /// How many times documents hold `v`.
    pub fn occurrences(&self, v: &str) -> usize {
        self.ids.get(v, &self.values).map_or(0, |id| self.refs.get(id as usize).copied().unwrap_or(0) as usize)
    }

    /// Documents with at least one value.
    pub fn num_docs(&self) -> usize {
        self.docs
    }

    /// Whether a document holds the value `id` (a freed id does not).
    pub fn is_held(&self, id: u32) -> bool {
        self.refs.get(id as usize).is_some_and(|&r| r > 0)
    }

    /// The number of documents holding the value `id`, when no document holds a value twice (else `None`).
    pub fn doc_count(&self, id: u32) -> Option<u32> {
        if self.repeats != 0 {
            return None;
        }
        self.refs.get(id as usize).copied()
    }

    pub fn heap_bytes(&self) -> usize {
        self.values.heap_bytes()
            + self.refs.heap_bytes()
            + self.ids.heap_bytes()
            + self.single.heap_bytes()
            + self.multi.heap_bytes()
    }

    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::persist::*;
        put_u64(w, self.values.len() as u64)?;
        for v in self.values.iter() {
            put_str(w, v)?;
        }
        put_u32s(w, self.refs.to_vec().into_iter())?;
        put_u32s(w, self.free.iter().copied())?;
        put_u32s(w, self.single.to_vec().into_iter())?;
        let multi = self.multi.sorted();
        put_u64(w, multi.len() as u64)?;
        for (seq, ids) in multi {
            put_u32(w, seq)?;
            put_u32s(w, ids.iter().copied())?;
        }
        Ok(())
    }

    pub fn load(r: &mut dyn std::io::Read) -> std::io::Result<Self> {
        Ok(Self::load_raw(r)?.finish())
    }

    /// The field as `save` wrote it, its value → id map not built yet (`FacetLoad::finish`, which can run
    /// elsewhere: a restart builds the fields' maps side by side).
    pub fn load_raw(r: &mut dyn std::io::Read) -> std::io::Result<FacetLoad> {
        use crate::persist::*;
        let n = get_len(r)?;
        let mut values = CowStrs::default();
        for _ in 0..n {
            values.push(&get_str(r)?);
        }
        values.shrink_to_fit();
        let refs = get_u32s(r)?;
        let free = get_u32s(r)?;
        let single = get_u32s(r)?;
        let m = get_len(r)?;
        let mut multi = SeqMap::default();
        for _ in 0..m {
            let seq = get_u32(r)?;
            multi.insert(seq, &get_u32s(r)?);
        }
        multi.shrink_to_fit();
        if refs.len() != values.len() {
            return Err(bad("facet value counts"));
        }
        Ok(FacetLoad { values, refs, free, single, multi })
    }

    pub fn shrink_to_fit(&mut self) {
        self.free.shrink_to_fit();
        self.values.shrink_to_fit();
        self.multi.shrink_to_fit();
    }
}

/// A facet field read from a snapshot, its value → id map to build (`FacetField::load_raw`).
pub struct FacetLoad {
    values: CowStrs,
    refs: Vec<u32>,
    free: Vec<u32>,
    single: Vec<u32>,
    multi: SeqMap<u32>,
}

impl FacetLoad {
    pub fn finish(self) -> FacetField {
        let FacetLoad { values, refs, free, single, multi } = self;
        let ids = IdTable::build((0..values.len() as u32).filter(|&i| refs[i as usize] > 0), &values);
        let docs = single.iter().filter(|&&x| x != NONE).count();
        let repeats = multi.values().map(repeats_in).sum();
        FacetField {
            values,
            refs: CowVec::from_vec(refs, 0),
            ids,
            free,
            single: CowVec::from_vec(single, NONE),
            multi,
            docs,
            repeats,
        }
    }
}

/// `FacetField::doc_values` over documents in ascending order (`FacetField::cursor`).
pub struct FacetCursor<'a> {
    ff: &'a FacetField,
    multi: crate::cow::SeqCursor<'a, u32>,
}

impl<'a> FacetCursor<'a> {
    pub fn doc_values(&mut self, seq_id: u32) -> &'a [u32] {
        match self.ff.single.get(seq_id as usize) {
            None | Some(&NONE) => &[],
            Some(&MULTI) => self.multi.get(seq_id).unwrap_or(&[]),
            Some(v) => std::slice::from_ref(v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(std::string::ToString::to_string).collect()
    }

    /// A value's document count comes from its references while no document repeats a value; a repeat (added,
    /// then removed, or loaded) switches it off and back on.
    #[test]
    fn document_counts_hold_while_no_document_repeats_a_value() {
        let mut f = FacetField::default();
        f.insert(1, &s(&["a", "b"]));
        f.insert(2, &s(&["a"]));
        let id = |f: &FacetField, v: &str| f.ids.get(v, &f.values).expect("id");
        assert_eq!(f.doc_count(id(&f, "a")), Some(2));
        f.insert(3, &s(&["b", "b"]));
        assert_eq!(f.doc_count(id(&f, "a")), None);
        let mut saved = Vec::new();
        f.save(&mut saved).expect("save");
        let loaded = FacetField::load(&mut saved.as_slice()).expect("load");
        assert_eq!(loaded.doc_count(id(&loaded, "a")), None);
        f.remove(3);
        assert_eq!(f.doc_count(id(&f, "b")), Some(1));
        assert_eq!(f.doc_count(id(&f, "a")), Some(2));
    }

    #[test]
    fn values_ids_and_reuse() {
        let mut f = FacetField::default();
        f.insert(3, &s(&["red"]));
        f.insert(7, &s(&["blue", "red", "blue"]));
        assert_eq!(f.doc_values(3).iter().map(|&i| f.value(i)).collect::<Vec<_>>(), vec!["red"]);
        assert_eq!(f.doc_values(7).iter().map(|&i| f.value(i)).collect::<Vec<_>>(), vec!["blue", "red", "blue"]);
        assert_eq!(f.doc_values(5), &[] as &[u32]);
        assert_eq!((f.num_values(), f.occurrences("red"), f.num_docs()), (2, 2, 2));
        f.remove(3);
        assert_eq!(f.occurrences("red"), 1);
        f.remove(7);
        assert_eq!((f.num_values(), f.num_docs()), (0, 0));
        f.insert(1, &s(&["green"]));
        assert_eq!(f.id_bound(), 2, "a freed id is reused");
        f.insert(1, &s(&["gray"]));
        assert_eq!(f.doc_values(1).iter().map(|&i| f.value(i)).collect::<Vec<_>>(), vec!["green", "gray"]);
    }
}
