//! Vector fields (`float[]` with `num_dim`): v31 `vector_index` (src/index.cpp:1063, hnswlib) on
//! `ts_vector`: int8 codes, the best 2 × k re-ranked by the f32 distance.
//!
//! - The HNSW graph links int8 codes (per-dimension ranges fitted to a sample), which stay in RAM.
//! - The f32 vectors live in a file mapped into memory (`<data-dir>/vectors/<collection id>/<field>.f32`,
//!   written again on every load), so they sit in the page cache instead of the heap. They re-rank twice
//!   the requested candidates and give every distance a search returns, so `vector_distance` is exact.
//! - While the index loads, vectors go straight to that file; nothing holds them all in RAM. A write
//!   batch's vectors wait in `pending` (f32, searched exactly) until `commit`, which puts them in the file
//!   and the graph. An update or a delete hides the document's node (`removed`, as hnswlib's `markDelete`);
//!   `commit` gives a hidden node's slot to a new vector (hnswlib's `replace_deleted`, as v31 does: the
//!   vector written in place in the file and the int8 codes, the node relinked by `Hnsw::relink`) and
//!   appends the rest. While a copy of the f32 file is under way (a snapshot, [`VectorField::commit_grow`]'s
//!   `reuse`), nothing is written in place. A field with fewer than `GRAPH_MIN` vectors has no graph and is
//!   searched exactly.
//! - Cosine fields hold unit vectors, normalized as v31 does (`hnsw_index_t::normalize_vector`,
//!   include/index.h:384); inner-product fields keep theirs as given.
//!
//! Deviation: a cosine distance is clamped to [0, 2]; v31 can return a -1e-7 for a document compared
//! with itself and then omits its `vector_distance`.

use memmap2::Mmap;
use roaring::RoaringBitmap;
use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use ts_vector::{Hnsw, I8Params, I8Store, Params};

/// int8 candidates fetched per result before the f32 re-rank (D2).
pub const RERANK_FACTOR: usize = 2;
/// The int8 range of a dimension: its 0.1% to 99.9% quantiles.
const CLIP_QUANTILE: f32 = 0.999;
/// Vectors the int8 ranges are fitted to.
const FIT_SAMPLE: usize = 100_000;
/// No slot.
const NO_SLOT: u32 = u32::MAX;
/// Below this many vectors a field has no graph: exact search is cheap, and the int8 ranges are fitted
/// once there are enough vectors to fit them to.
pub const GRAPH_MIN: usize = 10_000;

/// One search result: v31's `(distance, seq_id)` pair; `distance` is `1 - dot` for cosine fields.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VecHit {
    pub distance: f32,
    pub seq_id: u32,
}

/// The f32 vectors of the linked documents, by slot.
enum Exact {
    Mem(Vec<f32>),
    File { map: Mmap, path: PathBuf },
}

/// Maps `path` (its whole length).
fn map_file(path: &Path) -> Option<Mmap> {
    let f = std::fs::File::open(path).ok()?;
    if f.metadata().ok()?.len() == 0 {
        return None;
    }
    // SAFETY: the file is ours (`<data-dir>/vectors`); it is appended to (then mapped again), replaced by
    // renaming a new file over it, or written in place at a slot by `Exact::write_slot`, which runs only
    // while the field is borrowed mutably, so no slice of this mapping is alive then.
    unsafe { Mmap::map(&f) }.ok()
}

impl Exact {
    fn all(&self) -> &[f32] {
        match self {
            Exact::Mem(v) => v,
            // SAFETY: the file holds the native-endian f32 values written here, and a mapping starts on
            // a page boundary, so the pointer is aligned for f32.
            Exact::File { map, .. } => unsafe { std::slice::from_raw_parts(map.as_ptr().cast::<f32>(), map.len() / 4) },
        }
    }

    /// Puts each vector in place of the one at its slot (`dim` values each).
    fn write_slots(&mut self, dim: usize, items: &[(u32, &[f32])]) -> std::io::Result<()> {
        match self {
            Exact::Mem(data) => {
                for (slot, v) in items {
                    let at = *slot as usize * dim;
                    data[at..at + dim].copy_from_slice(v);
                }
            }
            Exact::File { path, .. } => {
                use std::os::unix::fs::FileExt;
                let file = std::fs::OpenOptions::new().write(true).open(&*path)?;
                let mut bytes = Vec::with_capacity(dim * 4);
                for (slot, v) in items {
                    bytes.clear();
                    bytes.extend(v.iter().flat_map(|f| f.to_ne_bytes()));
                    file.write_all_at(&bytes, *slot as u64 * dim as u64 * 4)?;
                }
            }
        }
        Ok(())
    }

    /// Adds `vectors` after the existing ones.
    fn append(&mut self, vectors: &[&[f32]]) -> std::io::Result<()> {
        match self {
            Exact::Mem(v) => {
                for x in vectors {
                    v.extend_from_slice(x);
                }
            }
            Exact::File { map, path } => {
                let mut out = BufWriter::new(std::fs::OpenOptions::new().append(true).open(&*path)?);
                for x in vectors {
                    for f in *x {
                        out.write_all(&f.to_ne_bytes())?;
                    }
                }
                out.flush()?;
                drop(out);
                *map = map_file(path).ok_or_else(|| std::io::Error::other("cannot map the vector file"))?;
            }
        }
        Ok(())
    }
}

struct Built {
    hnsw: Hnsw<I8Store>,
    exact: Exact,
    slot_seq: Vec<u32>,
    /// seq_id → its current slot (`NO_SLOT` when it has none).
    seq_slot: Vec<u32>,
}

impl Built {
    fn slot(&self, seq_id: u32) -> Option<u32> {
        self.seq_slot.get(seq_id as usize).copied().filter(|s| *s != NO_SLOT)
    }

    fn set_slot(&mut self, seq_id: u32, slot: u32) {
        let i = seq_id as usize;
        if self.seq_slot.len() <= i {
            self.seq_slot.resize(i + 1, NO_SLOT);
        }
        self.seq_slot[i] = slot;
    }

    fn vector(&self, dim: usize, slot: u32) -> &[f32] {
        let s = slot as usize * dim;
        &self.exact.all()[s..s + dim]
    }
}

/// Where vectors are gathered for a build: the f32 file (written through a temporary name) or memory.
enum Sink {
    File { path: PathBuf, tmp: PathBuf, out: BufWriter<std::fs::File> },
    Mem(Vec<f32>),
}

struct Loader {
    sink: Sink,
    seqs: Vec<u32>,
}

impl Loader {
    fn new(file: Option<&Path>) -> Self {
        let sink = file
            .and_then(|path| {
                let tmp = path.with_extension("f32.tmp");
                std::fs::create_dir_all(path.parent()?).ok()?;
                let out = BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp).ok()?);
                Some(Sink::File { path: path.to_path_buf(), tmp, out })
            })
            .unwrap_or_else(|| Sink::Mem(Vec::new()));
        Self { sink, seqs: Vec::new() }
    }

    fn push(&mut self, seq_id: u32, v: &[f32]) {
        match &mut self.sink {
            Sink::File { out, .. } => {
                for x in v {
                    // A failed write is caught by `finish` (flush), which falls back to an empty build.
                    let _ = out.write_all(&x.to_ne_bytes());
                }
            }
            Sink::Mem(data) => data.extend_from_slice(v),
        }
        self.seqs.push(seq_id);
    }

    /// The vectors gathered, mapped from their file or kept in memory.
    fn finish(self) -> Option<(Exact, Vec<u32>)> {
        let exact = match self.sink {
            Sink::Mem(v) => Exact::Mem(v),
            Sink::File { path, tmp, out } => {
                let file = out.into_inner().ok()?;
                file.sync_all().ok()?;
                drop(file);
                std::fs::rename(&tmp, &path).ok()?;
                match map_file(&path) {
                    Some(map) => Exact::File { map, path },
                    None => Exact::Mem(Vec::new()),
                }
            }
        };
        Some((exact, self.seqs))
    }
}

/// What `commit_grow` put in the graph, for `link_from`: the slots given to new vectors and the first appended.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grown {
    reused: Vec<u32>,
    first: Option<u32>,
}

struct Inner {
    pub dim: usize,
    pub cosine: bool,
    pub m: usize,
    pub ef_construction: usize,
    /// Where the f32 vectors are kept; in memory when None.
    file: Option<PathBuf>,
    built: Option<Built>,
    pending: BTreeMap<u32, Vec<f32>>,
    /// Hidden graph slots (replaced or deleted vectors).
    removed: RoaringBitmap,
    loading: Option<Loader>,
    /// Documents deleted while loading.
    removed_while_loading: Vec<u32>,
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VectorField")
            .field("dim", &self.dim)
            .field("linked", &self.built.as_ref().map_or(0, |b| b.slot_seq.len()))
            .field("pending", &self.pending.len())
            .finish()
    }
}

/// v31 `hnsw_index_t::normalize_vector`.
pub fn normalized(v: &[f32]) -> Vec<f32> {
    let mut norm = 0.0f32;
    for x in v {
        norm += x * x;
    }
    let inv = 1.0 / (norm.sqrt() + 1e-30);
    v.iter().map(|x| x * inv).collect()
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    ts_vector::store::dot(a, b)
}

/// A field's f32 file name: the field name with anything outside `[A-Za-z0-9._-]` escaped.
pub fn file_name(field: &str) -> String {
    let mut out =
        ts_json::encode::percent(field, |b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'), false);
    out.push_str(".f32");
    out
}

impl Inner {
    /// `file` is where the f32 vectors are kept (memory when None).
    pub fn new(dim: usize, cosine: bool, m: usize, ef_construction: usize, file: Option<PathBuf>) -> Self {
        Self {
            dim,
            cosine,
            m,
            ef_construction,
            file,
            built: None,
            pending: BTreeMap::new(),
            removed: RoaringBitmap::new(),
            loading: None,
            removed_while_loading: Vec::new(),
        }
    }

    /// From now until `build`, vectors are written to the file (or memory) instead of `pending`.
    pub fn start_loading(&mut self) {
        self.loading = Some(Loader::new(self.file.as_deref()));
    }

    /// Hides the document's linked vector, if it has one.
    fn unlink(&mut self, seq_id: u32) {
        if let Some(b) = &mut self.built
            && let Some(slot) = b.slot(seq_id)
        {
            self.removed.insert(slot);
            b.seq_slot[seq_id as usize] = NO_SLOT;
        }
    }

    /// Adds or replaces the vector of `seq_id`.
    pub fn upsert(&mut self, seq_id: u32, v: &[f32]) {
        if v.len() != self.dim {
            return;
        }
        let stored = if self.cosine { normalized(v) } else { v.to_vec() };
        if let Some(l) = &mut self.loading {
            l.push(seq_id, &stored);
            return;
        }
        self.unlink(seq_id);
        self.pending.insert(seq_id, stored);
    }

    pub fn remove(&mut self, seq_id: u32) {
        self.pending.remove(&seq_id);
        if self.loading.is_some() {
            self.removed_while_loading.push(seq_id);
        }
        self.unlink(seq_id);
    }

    /// The part of `commit` that needs `&mut self`: each pending vector takes a hidden node's slot (its f32
    /// written in place, the node's int8 codes replaced; lowest slot first) when `reuse` allows it and one is
    /// left, the others are appended to the file and the graph. Nothing is linked yet: `link_from` does it.
    /// `reuse` is false while a copy of the f32 file is under way, which must see the slots it covers unchanged.
    pub fn commit_grow(&mut self, reuse: bool) -> Option<Grown> {
        if self.loading.is_some() || self.pending.is_empty() {
            return None;
        }
        let Some(b) = &mut self.built else {
            if self.pending.len() >= GRAPH_MIN {
                self.build();
            }
            return None;
        };
        let mut pending = std::mem::take(&mut self.pending);
        let mut reused = Vec::new();
        if reuse && !self.removed.is_empty() {
            // The lowest hidden slots, one per pending vector while they last.
            let slots: Vec<u32> = self.removed.iter().take(pending.len()).collect();
            let rest = pending.split_off(&pending.keys().nth(slots.len()).copied().unwrap_or(u32::MAX));
            let items: Vec<(u32, &[f32])> = slots.iter().copied().zip(pending.values().map(Vec::as_slice)).collect();
            // A failed write leaves only hidden slots touched: the vectors are appended instead.
            if b.exact.write_slots(self.dim, &items).is_ok() {
                for (&slot, (seq, v)) in slots.iter().zip(&pending) {
                    b.hnsw.replace(slot, v);
                    self.removed.remove(slot);
                    b.slot_seq[slot as usize] = *seq;
                    b.set_slot(*seq, slot);
                    reused.push(slot);
                }
                pending = rest;
            } else {
                pending.extend(rest);
            }
        }
        let mut first = None;
        if !pending.is_empty() {
            let vectors: Vec<&[f32]> = pending.values().map(Vec::as_slice).collect();
            if b.exact.append(&vectors).is_ok() {
                let f = b.hnsw.push(&vectors);
                for (i, &seq) in pending.keys().enumerate() {
                    let slot = f + i as u32;
                    b.slot_seq.push(seq);
                    b.set_slot(seq, slot);
                }
                first = Some(f);
            } else {
                // The file could not grow: keep these vectors pending (exact) and try at the next commit.
                drop(vectors);
                self.pending = pending;
            }
        }
        (first.is_some() || !reused.is_empty()).then_some(Grown { reused, first })
    }

    /// Links what `commit_grow` put in the graph, while searches run: the reused slots relinked
    /// (`Hnsw::relink`), then the appended vectors from graph id `first` on.
    pub fn link_from(&self, g: &Grown) {
        if let Some(b) = &self.built {
            b.hnsw.relink(&g.reused);
            if let Some(first) = g.first {
                b.hnsw.link_new(first);
            }
        }
    }

    /// Links the vectors loaded, or every live vector (linked and pending), into a new graph.
    pub fn build(&mut self) {
        let gathered = match self.loading.take() {
            Some(l) => l.finish(),
            None => {
                let mut l = Loader::new(self.file.as_deref());
                if let Some(b) = &self.built {
                    for (slot, &seq) in b.slot_seq.iter().enumerate() {
                        if !self.removed.contains(slot as u32) && !self.pending.contains_key(&seq) {
                            l.push(seq, b.vector(self.dim, slot as u32));
                        }
                    }
                }
                for (seq, v) in std::mem::take(&mut self.pending) {
                    l.push(seq, &v);
                }
                // The new file is renamed over the old one; the old mapping stays valid until dropped.
                self.built = None;
                l.finish()
            }
        };
        self.removed = RoaringBitmap::new();
        let Some((exact, seqs)) = gathered else {
            self.built = None;
            return;
        };
        if seqs.is_empty() {
            self.built = None;
            return;
        }
        let all = exact.all();
        let n = seqs.len();
        let stride = n.div_ceil(FIT_SAMPLE).max(1);
        let mut sample: Vec<f32> = Vec::with_capacity(n.min(FIT_SAMPLE) * self.dim);
        for v in all.chunks_exact(self.dim).step_by(stride) {
            sample.extend_from_slice(v);
        }
        let params = I8Params::fit(self.dim, &sample, CLIP_QUANTILE);
        drop(sample);
        // On every core: 8.8M vectors of 384 dimensions read from their file and encoded (one core took ~10 s).
        let mut codes = vec![0u8; n * self.dim];
        ts_vector::advise_huge_pages(&codes);
        {
            use rayon::prelude::*;
            codes
                .par_chunks_mut(self.dim)
                .zip(all.par_chunks_exact(self.dim))
                .for_each(|(c, v)| params.encode_into(v, c));
        }
        let store = I8Store::new(self.dim, params, codes);
        let hnsw = Hnsw::new(store, Params { m: self.m, ef_construction: self.ef_construction, ..Params::default() });
        hnsw.build();
        let max_seq = seqs.iter().copied().max().unwrap_or(0) as usize;
        let mut seq_slot = vec![NO_SLOT; max_seq + 1];
        for (slot, &seq) in seqs.iter().enumerate() {
            // A document loaded twice keeps its last vector.
            let old = std::mem::replace(&mut seq_slot[seq as usize], slot as u32);
            if old != NO_SLOT {
                self.removed.insert(old);
            }
        }
        let mut b = Built { hnsw, exact, slot_seq: seqs, seq_slot };
        for seq in std::mem::take(&mut self.removed_while_loading) {
            if let Some(slot) = b.slot(seq) {
                self.removed.insert(slot);
                b.seq_slot[seq as usize] = NO_SLOT;
            }
        }
        self.built = Some(b);
    }

    /// The stored vector of `seq_id` (unit length for cosine fields).
    pub fn get(&self, seq_id: u32) -> Option<&[f32]> {
        if let Some(v) = self.pending.get(&seq_id) {
            return Some(v);
        }
        let b = self.built.as_ref()?;
        b.slot(seq_id).map(|slot| b.vector(self.dim, slot))
    }

    /// `1 - dot`; a cosine distance is kept within [0, 2], so a vector compared with itself is 0 and not
    /// the -1e-7 left by rounding (v31 then drops `vector_distance` from the hit, collection.cpp:3976).
    fn dist(&self, q: &[f32], v: &[f32]) -> f32 {
        let d = 1.0 - dot(q, v);
        if self.cosine { d.clamp(0.0, 2.0) } else { d }
    }

    /// `1 - dot` of two stored vectors, unclamped (v31 `space->get_dist_func()` on two labels, as diversity
    /// compares results).
    pub fn pair_distance(&self, a: u32, b: u32) -> Option<f32> {
        Some(1.0 - dot(self.get(a)?, self.get(b)?))
    }

    /// The distance of a prepared query to `seq_id`.
    pub fn distance(&self, q: &[f32], seq_id: u32) -> Option<f32> {
        self.get(seq_id).map(|v| self.dist(q, v))
    }

    /// The `k` nearest documents accepted by `accept`, closest first: `RERANK_FACTOR × k` candidates from
    /// the int8 graph (with `ef` at least that), ordered by their exact f32 distance, and the pending
    /// vectors searched exactly.
    pub fn search(&self, q: &[f32], k: usize, ef: usize, accept: &dyn Fn(u32) -> bool) -> Vec<VecHit> {
        let mut out: Vec<VecHit> = Vec::new();
        if let Some(b) = &self.built {
            let ok = |slot: u32| !self.removed.contains(slot) && accept(b.slot_seq[slot as usize]);
            let fetch = k.saturating_mul(RERANK_FACTOR);
            for c in b.hnsw.search(q, fetch, ef.max(fetch), &ok) {
                out.push(VecHit {
                    distance: self.dist(q, b.vector(self.dim, c.id)),
                    seq_id: b.slot_seq[c.id as usize],
                });
            }
        }
        for (seq, v) in &self.pending {
            if accept(*seq) {
                out.push(VecHit { distance: self.dist(q, v), seq_id: *seq });
            }
        }
        out.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.seq_id.cmp(&b.seq_id)));
        out.truncate(k);
        out
    }

    /// Exact distances to every document in `ids` that has a vector, closest first.
    pub fn exact(&self, q: &[f32], ids: &RoaringBitmap) -> Vec<VecHit> {
        let mut out: Vec<VecHit> =
            ids.iter().filter_map(|seq| self.distance(q, seq).map(|d| VecHit { distance: d, seq_id: seq })).collect();
        out.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.seq_id.cmp(&b.seq_id)));
        out
    }

    pub fn len(&self) -> usize {
        let linked = self.built.as_ref().map_or(0, |b| b.slot_seq.len() - self.removed.len() as usize);
        linked + self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Heap bytes held (the mapped f32 file is page cache, not heap).
    pub fn bytes(&self) -> usize {
        let b = self.built.as_ref().map_or(0, |b| {
            let mem = if let Exact::Mem(v) = &b.exact { v.capacity() * 4 } else { 0 };
            let removed = self.removed.serialized_size();
            b.hnsw.bytes() + b.slot_seq.capacity() * 4 + b.seq_slot.capacity() * 4 + mem + removed
        });
        b + self.pending.values().map(|v| v.capacity() * 4 + 16).sum::<usize>()
    }

    pub fn store_len(&self) -> usize {
        self.built.as_ref().map_or(0, |b| b.slot_seq.len())
    }

    /// Makes the f32 file durable (before a snapshot that relies on it).
    pub fn sync(&self) -> std::io::Result<()> {
        if let Some(Built { exact: Exact::File { path, .. }, .. }) = &self.built {
            std::fs::File::open(path)?.sync_all()?;
        }
        Ok(())
    }

    /// Writes the field for the index snapshot. The f32 vectors stay in their file (its first
    /// `store_len()` slots belong to this snapshot); in-memory ones are written here.
    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::persist::*;
        if self.loading.is_some() {
            return Err(bad("a vector field cannot be saved while it loads"));
        }
        for v in [self.dim as u64, u64::from(self.cosine), self.m as u64, self.ef_construction as u64] {
            put_u64(w, v)?;
        }
        match &self.built {
            None => put_u8(w, 0)?,
            Some(b) => {
                put_u8(w, 1)?;
                b.hnsw.store().save(w)?;
                b.hnsw.save_graph(w)?;
                match &b.exact {
                    Exact::Mem(v) => {
                        put_u8(w, 0)?;
                        put_f32s(w, v)?;
                    }
                    Exact::File { .. } => put_u8(w, 1)?,
                }
                put_u32s(w, b.slot_seq.iter().copied())?;
                put_u32s(w, b.seq_slot.iter().copied())?;
            }
        }
        put_u64(w, self.pending.len() as u64)?;
        for (seq, v) in &self.pending {
            put_u32(w, *seq)?;
            put_f32s(w, v)?;
        }
        put_bitmap(w, &self.removed)
    }

    /// A field written by `save`; `file` is where its f32 vectors are (cut back to the snapshot's slots, so
    /// vectors appended after the snapshot are dropped and come back with the replay).
    pub fn load(r: &mut dyn std::io::Read, file: Option<PathBuf>) -> std::io::Result<Self> {
        use crate::persist::*;
        let dim = get_len(r)?;
        let cosine = get_u64(r)? != 0;
        let m = get_len(r)?;
        let ef_construction = get_len(r)?;
        let built = match get_u8(r)? {
            0 => None,
            1 => {
                let store = I8Store::load(r)?;
                let hnsw = Hnsw::load_graph(store, r)?;
                let in_memory = match get_u8(r)? {
                    0 => Some(get_f32s(r)?),
                    _ => None,
                };
                let slot_seq = get_u32s(r)?;
                let seq_slot = get_u32s(r)?;
                let exact = match in_memory {
                    Some(v) => Exact::Mem(v),
                    None => {
                        let path = file
                            .clone()
                            .ok_or_else(|| bad("the snapshot's vectors are in a file, and there is no vector dir"))?;
                        let want = (slot_seq.len() * dim * 4) as u64;
                        let have = std::fs::metadata(&path)?.len();
                        if have < want {
                            return Err(bad(format!(
                                "vector file {} holds {have} bytes, the snapshot needs {want}",
                                path.display()
                            )));
                        }
                        if have > want {
                            std::fs::OpenOptions::new().write(true).open(&path)?.set_len(want)?;
                        }
                        match map_file(&path) {
                            Some(map) => Exact::File { map, path },
                            None => Exact::Mem(Vec::new()),
                        }
                    }
                };
                if hnsw.len() != slot_seq.len() || exact.all().len() != slot_seq.len() * dim {
                    return Err(bad("vector field sizes do not match"));
                }
                Some(Built { hnsw, exact, slot_seq, seq_slot })
            }
            k => return Err(bad(format!("vector field kind {k}"))),
        };
        let n = get_len(r)?;
        let mut pending = BTreeMap::new();
        for _ in 0..n {
            let seq = get_u32(r)?;
            pending.insert(seq, get_f32s(r)?);
        }
        let removed = get_bitmap(r)?;
        Ok(Self {
            dim,
            cosine,
            m,
            ef_construction,
            file,
            built,
            pending,
            removed,
            loading: None,
            removed_while_loading: Vec::new(),
        })
    }
}

/// A vector field's index. It is shared by the index versions (D1) rather than copied per version: its graph grows in
/// place (`Hnsw::push` and `replace` need it alone), so it sits behind a lock of its own. Searches and linking share
/// the lock; a write takes it alone only for the short steps that change the graph's arrays (`upsert`, `remove`,
/// `commit_grow`).
pub struct VectorField {
    pub dim: usize,
    pub cosine: bool,
    pub m: usize,
    pub ef_construction: usize,
    inner: std::sync::RwLock<Inner>,
    /// Taken before the write lock, and by `save` throughout (an index snapshot: seconds at millions of vectors): a
    /// write that comes meanwhile waits here rather than queued on `inner`, which lets no reader in while a writer
    /// waits, so it would hold every search back until the save was done.
    writers: std::sync::Mutex<()>,
}

/// The field's write lock, with its writers' gate held (released after it).
struct Writing<'a> {
    inner: std::sync::RwLockWriteGuard<'a, Inner>,
    _gate: std::sync::MutexGuard<'a, ()>,
}

impl std::ops::Deref for Writing<'_> {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.inner
    }
}

impl std::ops::DerefMut for Writing<'_> {
    fn deref_mut(&mut self) -> &mut Inner {
        &mut self.inner
    }
}

impl std::fmt::Debug for VectorField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.r().fmt(f)
    }
}

impl VectorField {
    /// `file` is where the f32 vectors are kept (memory when None).
    pub fn new(dim: usize, cosine: bool, m: usize, ef_construction: usize, file: Option<PathBuf>) -> Self {
        Self::wrap(Inner::new(dim, cosine, m, ef_construction, file))
    }

    fn wrap(i: Inner) -> Self {
        VectorField {
            dim: i.dim,
            cosine: i.cosine,
            m: i.m,
            ef_construction: i.ef_construction,
            inner: std::sync::RwLock::new(i),
            writers: std::sync::Mutex::new(()),
        }
    }

    fn r(&self) -> std::sync::RwLockReadGuard<'_, Inner> {
        self.inner.read().expect("vector field")
    }

    fn w(&self) -> Writing<'_> {
        let gate = self.writers.lock().expect("vector field writers");
        Writing { inner: self.inner.write().expect("vector field"), _gate: gate }
    }

    /// From now until `build`, vectors are written to the file (or memory) instead of kept pending.
    pub fn start_loading(&self) {
        self.w().start_loading();
    }

    /// Adds or replaces the vector of `seq_id`.
    pub fn upsert(&self, seq_id: u32, v: &[f32]) {
        self.w().upsert(seq_id, v);
    }

    pub fn remove(&self, seq_id: u32) {
        self.w().remove(seq_id);
    }

    /// `commit_grow` then `link_from`.
    pub fn commit(&self) {
        let grown = self.w().commit_grow(true);
        if let Some(g) = grown {
            self.r().link_from(&g);
        }
    }

    /// The pending vectors into the graph, unlinked (see `Inner::commit_grow`).
    pub fn commit_grow(&self, reuse: bool) -> Option<Grown> {
        self.w().commit_grow(reuse)
    }

    /// Links what `commit_grow` put in the graph, while searches run.
    pub fn link_from(&self, g: &Grown) {
        self.r().link_from(g);
    }

    /// Links the vectors loaded, or every live vector, into a new graph.
    pub fn build(&self) {
        self.w().build();
    }

    /// The stored vector of `seq_id` (unit length for cosine fields).
    pub fn get(&self, seq_id: u32) -> Option<Vec<f32>> {
        self.r().get(seq_id).map(<[f32]>::to_vec)
    }

    /// The query as the index compares it.
    pub fn prepare_query(&self, q: &[f32]) -> Vec<f32> {
        if self.cosine { normalized(q) } else { q.to_vec() }
    }

    pub fn pair_distance(&self, a: u32, b: u32) -> Option<f32> {
        self.r().pair_distance(a, b)
    }

    pub fn distance(&self, q: &[f32], seq_id: u32) -> Option<f32> {
        self.r().distance(q, seq_id)
    }

    pub fn search(&self, q: &[f32], k: usize, ef: usize, accept: &dyn Fn(u32) -> bool) -> Vec<VecHit> {
        self.r().search(q, k, ef, accept)
    }

    pub fn exact(&self, q: &[f32], ids: &RoaringBitmap) -> Vec<VecHit> {
        self.r().exact(q, ids)
    }

    pub fn len(&self) -> usize {
        self.r().len()
    }

    pub fn is_empty(&self) -> bool {
        self.r().is_empty()
    }

    pub fn bytes(&self) -> usize {
        self.r().bytes()
    }

    pub fn store_len(&self) -> usize {
        self.r().store_len()
    }

    pub fn sync(&self) -> std::io::Result<()> {
        self.r().sync()
    }

    /// Writes wait until it is done (`writers`); searches go on.
    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        let _writers = self.writers.lock().expect("vector field writers");
        self.r().save(w)
    }

    pub fn load(r: &mut dyn std::io::Read, file: Option<PathBuf>) -> std::io::Result<Self> {
        Inner::load(r, file).map(Self::wrap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An index snapshot saves the field under its read lock, for seconds at millions of vectors. A write arriving
    /// meanwhile waits for the save, but the searches after it must not wait behind that write: queued on the lock
    /// (which lets no reader in while a writer waits), it held every search of the field back until the save was done.
    #[test]
    fn searches_go_on_while_a_save_holds_a_write_back() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, Barrier};
        struct Slow(Option<Arc<Barrier>>);
        impl std::io::Write for Slow {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                if let Some(started) = self.0.take() {
                    started.wait();
                    std::thread::sleep(std::time::Duration::from_secs(3));
                }
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let f = Arc::new(VectorField::new(3, true, 16, 200, None));
        for i in 0..50u8 {
            f.upsert(u32::from(i), &[f32::from(i), 1.0, 0.5]);
        }
        f.build();
        let (started, saving) = (Arc::new(Barrier::new(2)), Arc::new(AtomicBool::new(true)));
        let save = {
            let (f, started, saving) = (f.clone(), started.clone(), saving.clone());
            std::thread::spawn(move || {
                f.save(&mut Slow(Some(started))).expect("save");
                saving.store(false, Ordering::SeqCst);
            })
        };
        started.wait();
        let write = {
            let f = f.clone();
            std::thread::spawn(move || f.upsert(60, &[60.0, 1.0, 0.5]))
        };
        std::thread::sleep(std::time::Duration::from_millis(300));
        let q = f.prepare_query(&[10.0, 1.0, 0.5]);
        assert_eq!(f.search(&q, 1, 10, &|_| true).len(), 1);
        assert!(saving.load(Ordering::SeqCst), "the search waited for the save");
        save.join().expect("save thread");
        write.join().expect("write thread");
        assert!(f.get(60).is_some());
    }

    #[test]
    fn pending_then_built_search() {
        let f = VectorField::new(3, true, 16, 200, None);
        f.upsert(1, &[1.0, 0.0, 0.0]);
        f.upsert(2, &[0.0, 1.0, 0.0]);
        f.upsert(3, &[0.9, 0.1, 0.0]);
        let q = f.prepare_query(&[1.0, 0.0, 0.0]);
        let before: Vec<u32> = f.search(&q, 2, 10, &|_| true).iter().map(|h| h.seq_id).collect();
        f.build();
        let after: Vec<u32> = f.search(&q, 2, 10, &|_| true).iter().map(|h| h.seq_id).collect();
        assert_eq!(before, vec![1, 3]);
        assert_eq!(after, before);
        f.remove(1);
        f.upsert(4, &[1.0, 0.0, 0.01]);
        let got: Vec<u32> = f.search(&q, 2, 10, &|_| true).iter().map(|h| h.seq_id).collect();
        assert_eq!(got, vec![4, 3]);
    }

    #[test]
    fn loads_through_a_file_and_returns_exact_distances() {
        let dir = std::env::temp_dir().join(format!("ts-index-vectors-{}", std::process::id()));
        let file = dir.join(file_name("content embedding"));
        let f = VectorField::new(4, true, 8, 50, Some(file.clone()));
        f.start_loading();
        let mut s = 0x1234_5678u64;
        let mut rnd = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s % 2000) as f32 / 1000.0 - 1.0
        };
        let vecs: Vec<Vec<f32>> = (0..500).map(|_| (0..4).map(|_| rnd()).collect()).collect();
        for (i, v) in vecs.iter().enumerate() {
            f.upsert(i as u32 * 2, v);
        }
        f.build();
        assert!(file.exists(), "the f32 vectors are in the file");
        assert_eq!(f.store_len(), 500);
        // Distances are the exact f32 ones, and every result is found.
        let q = f.prepare_query(&vecs[7]);
        let hits = f.search(&q, 5, 10, &|_| true);
        assert_eq!(hits[0].seq_id, 14);
        assert_eq!(hits[0].distance, 0.0);
        for h in &hits {
            let exact = f.distance(&q, h.seq_id).expect("vector");
            assert_eq!(h.distance, exact);
        }
        let want: Vec<u32> = {
            let mut all: Vec<VecHit> = (0..500u32)
                .filter_map(|i| f.distance(&q, i * 2).map(|d| VecHit { distance: d, seq_id: i * 2 }))
                .collect();
            all.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.seq_id.cmp(&b.seq_id)));
            all.iter().take(5).map(|h| h.seq_id).collect()
        };
        assert_eq!(hits.iter().map(|h| h.seq_id).collect::<Vec<_>>(), want);
        // A rebuild writes the file again.
        f.upsert(1, &[0.5, 0.5, 0.5, 0.5]);
        f.build();
        assert_eq!(f.store_len(), 501);
        assert!(f.get(1).is_some());
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(file_name("a.b/c"), "a.b%2Fc.f32");
    }

    fn rand_vectors(n: usize, dim: usize, mut s: u64) -> Vec<Vec<f32>> {
        (0..n)
            .map(|_| {
                (0..dim)
                    .map(|_| {
                        s ^= s << 13;
                        s ^= s >> 7;
                        s ^= s << 17;
                        (s % 2000) as f32 / 1000.0 - 1.0
                    })
                    .collect()
            })
            .collect()
    }

    /// The `k` nearest of the field's documents by exact distance.
    fn brute(f: &VectorField, q: &[f32], ids: impl Iterator<Item = u32>, k: usize) -> Vec<u32> {
        let mut all: Vec<VecHit> =
            ids.filter_map(|i| f.distance(q, i).map(|d| VecHit { distance: d, seq_id: i })).collect();
        all.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.seq_id.cmp(&b.seq_id)));
        all.iter().take(k).map(|h| h.seq_id).collect()
    }

    #[test]
    fn commits_append_to_the_file_and_the_graph() {
        let dir = std::env::temp_dir().join(format!("ts-index-commit-{}", std::process::id()));
        let file = dir.join(file_name("v"));
        let dim = 8;
        let vecs = rand_vectors(800, dim, 99);
        let f = VectorField::new(dim, true, 8, 50, Some(file.clone()));
        f.start_loading();
        for (i, v) in vecs.iter().take(500).enumerate() {
            f.upsert(i as u32, v);
        }
        f.build();
        // A write batch: 300 new documents, an update of 14 and a delete of 2.
        for (i, v) in vecs.iter().enumerate().skip(500) {
            f.upsert(i as u32, v);
        }
        f.upsert(14, &vecs[700]);
        f.remove(2);
        f.commit();
        // 14's old node and 2's are hidden: two of the 301 vectors take their slots, 299 are appended.
        assert_eq!(f.store_len(), 799, "two slots reused, 299 appended");
        assert_eq!(std::fs::metadata(&file).expect("file").len(), 799 * dim as u64 * 4);
        assert_eq!(f.len(), 799);
        assert!(f.get(2).is_none());
        let q = f.prepare_query(&vecs[700]);
        assert_eq!(f.distance(&q, 14), Some(0.0), "14 has its new vector");
        let hits = f.search(&q, 10, 10, &|_| true);
        let got: Vec<u32> = hits.iter().map(|h| h.seq_id).collect();
        assert!(got.contains(&14) && got.contains(&700), "{got:?}");
        assert!(!got.contains(&2));
        for h in &hits {
            assert_eq!(Some(h.distance), f.distance(&q, h.seq_id));
        }
        let want = brute(&f, &q, 0..800, 10);
        let overlap = got.iter().filter(|x| want.contains(x)).count();
        assert!(overlap >= 9, "{got:?} vs {want:?}");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// recall@k of the field's search against the exact nearest, over `queries`.
    fn recall(f: &VectorField, queries: &[Vec<f32>], live: &[u32], k: usize) -> f64 {
        let mut hit = 0;
        for q in queries {
            let q = f.prepare_query(q);
            let got: Vec<u32> = f.search(&q, k, 40, &|_| true).iter().map(|h| h.seq_id).collect();
            let want = brute(f, &q, live.iter().copied(), k);
            hit += got.iter().filter(|x| want.contains(x)).count();
        }
        hit as f64 / (queries.len() * k) as f64
    }

    #[test]
    fn replaced_vectors_take_hidden_slots_and_the_graph_keeps_its_recall() {
        let dir = std::env::temp_dir().join(format!("ts-index-reuse-{}", std::process::id()));
        let file = dir.join(file_name("v"));
        let (dim, n) = (16, 3000);
        let f = VectorField::new(dim, true, 8, 60, Some(file.clone()));
        f.start_loading();
        for (i, v) in rand_vectors(n, dim, 5).iter().enumerate() {
            f.upsert(i as u32, v);
        }
        f.build();
        let live: Vec<u32> = (0..n as u32).collect();
        let queries = rand_vectors(60, dim, 77);
        let before = recall(&f, &queries, &live, 10);
        let size = std::fs::metadata(&file).expect("file").len();
        // Five rounds, each replacing the vectors of 600 documents (a fifth of them).
        for round in 0..5u64 {
            let fresh = rand_vectors(600, dim, 1000 + round);
            for (j, v) in fresh.iter().enumerate() {
                f.upsert(((j * 5 + round as usize) % n) as u32, v);
            }
            f.commit();
            assert_eq!(f.store_len(), n, "round {round}: every new vector took a hidden slot");
            assert_eq!(std::fs::metadata(&file).expect("file").len(), size, "round {round}: the file did not grow");
            assert_eq!(f.len(), n);
            // A replaced document is found by its new vector (distance 0 up to rounding).
            let probe = ((7 * 5 + round as usize) % n) as u32;
            let q = f.prepare_query(&fresh[7]);
            let top = f.search(&q, 1, 40, &|_| true);
            assert_eq!(top[0].seq_id, probe, "round {round}");
            assert!(top[0].distance < 1e-5, "round {round}: {}", top[0].distance);
        }
        let after = recall(&f, &queries, &live, 10);
        assert!(after >= before - 0.03, "recall {before:.3} → {after:.3} after the replacements");
        // A delete then an add: the add takes the deleted document's slot.
        f.remove(10);
        f.upsert(n as u32, &rand_vectors(1, dim, 9)[0]);
        f.commit();
        assert_eq!(f.store_len(), n);
        assert!(f.get(10).is_none() && f.get(n as u32).is_some());
        // The index snapshot round trip keeps the reused slots.
        let mut buf = Vec::new();
        f.save(&mut buf).expect("save");
        let g = VectorField::load(&mut buf.as_slice(), Some(file)).expect("load");
        let q = g.prepare_query(&queries[3]);
        let (a, b) = (f.search(&q, 10, 40, &|_| true), g.search(&q, 10, 40, &|_| true));
        assert_eq!(a, b);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn while_the_file_is_copied_new_vectors_are_appended() {
        let (dim, n) = (8, 600);
        let vecs = rand_vectors(n + 1, dim, 3);
        let f = VectorField::new(dim, true, 8, 40, None);
        f.start_loading();
        for (i, v) in vecs.iter().take(n).enumerate() {
            f.upsert(i as u32, v);
        }
        f.build();
        f.upsert(4, &vecs[n]);
        let g = f.commit_grow(false).expect("grown");
        f.link_from(&g);
        assert_eq!(f.store_len(), n + 1, "no slot reused while a copy holds them");
        assert_eq!(f.get(4), Some(normalized(&vecs[n])));
        f.upsert(5, &vecs[1]);
        f.commit();
        assert_eq!(f.store_len(), n + 1, "the next commit takes 4's old slot (and 5's own is hidden again)");
    }

    #[test]
    fn a_field_built_empty_gets_a_graph_at_graph_min() {
        let dim = 4;
        let vecs = rand_vectors(GRAPH_MIN + 10, dim, 7);
        let f = VectorField::new(dim, true, 8, 40, None);
        for (i, v) in vecs.iter().take(GRAPH_MIN - 1).enumerate() {
            f.upsert(i as u32, v);
        }
        f.commit();
        assert_eq!(f.store_len(), 0, "searched exactly below GRAPH_MIN");
        for (i, v) in vecs.iter().enumerate().skip(GRAPH_MIN - 1) {
            f.upsert(i as u32, v);
        }
        f.commit();
        assert_eq!(f.store_len(), GRAPH_MIN + 10);
        assert_eq!(f.len(), GRAPH_MIN + 10);
        let q = f.prepare_query(&vecs[123]);
        assert_eq!(f.search(&q, 1, 10, &|_| true)[0].seq_id, 123);
    }
}
