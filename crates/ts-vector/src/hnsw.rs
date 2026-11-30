//! HNSW graph (Malkov & Yashunin), following hnswlib's insert, neighbor-selection and search rules so
//! recall matches the C++ index for the same M / ef_construction / ef.
//!
//! Layout differs from hnswlib to save memory: level-0 links are one flat `u32` array with fixed
//! slots (count + M0 ids), upper levels live in a second flat array, and writers lock one of 4096
//! striped mutexes instead of one mutex per node.

use crate::store::{GrowStore, Store};
use std::cell::RefCell;
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, RwLock};

const STRIPES: usize = 4096;
const NONE: u32 = u32::MAX;
const MAX_LEVEL: u8 = 15;
/// Largest batch of `Hnsw::build`.
const BUILD_BATCH: usize = 1024;

/// One vector's links (`Hnsw::plan`): per layer, top down, the neighbors it keeps.
struct Plan {
    id: u32,
    level: usize,
    links: Vec<(usize, Vec<Cand>)>,
}

/// A write of `Hnsw::apply`, on one node's links on one layer.
enum LinkWrite {
    /// The node's own links (`Plan::links`).
    Own(Vec<u32>),
    /// A reverse link to the node (`add_link`).
    Add(Cand),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cand {
    pub d: f32,
    pub id: u32,
}
impl Eq for Cand {}
impl Ord for Cand {
    fn cmp(&self, o: &Self) -> Ordering {
        self.d.total_cmp(&o.d).then(self.id.cmp(&o.id))
    }
}
impl PartialOrd for Cand {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub m: usize,
    pub ef_construction: usize,
    pub seed: u64,
}

impl Default for Params {
    fn default() -> Self {
        Self { m: 16, ef_construction: 200, seed: 100 }
    }
}

pub struct Hnsw<S: Store> {
    store: S,
    m: usize,
    m0: usize,
    ef_construction: usize,
    levels: Vec<u8>,
    links0: Vec<AtomicU32>,
    upper_off: Vec<u32>,
    upper: Vec<AtomicU32>,
    stripes: Vec<Mutex<()>>,
    entry: RwLock<(u32, u8)>,
    /// Level draws continue from here when vectors are appended.
    rng: u64,
}

struct Visited {
    marks: Vec<u16>,
    epoch: u16,
}

thread_local! {
    static VISITED: RefCell<Visited> = const { RefCell::new(Visited { marks: Vec::new(), epoch: 0 }) };
}

fn with_visited<R>(n: usize, f: impl FnOnce(&mut dyn FnMut(u32) -> bool) -> R) -> R {
    VISITED.with(|v| {
        let mut v = v.borrow_mut();
        if v.marks.len() < n {
            v.marks = vec![0; n];
            v.epoch = 0;
        }
        v.epoch = v.epoch.wrapping_add(1);
        if v.epoch == 0 {
            v.marks.iter_mut().for_each(|m| *m = 0);
            v.epoch = 1;
        }
        let epoch = v.epoch;
        let marks = &mut v.marks;
        let mut first_visit = |id: u32| {
            let m = &mut marks[id as usize];
            if *m == epoch {
                false
            } else {
                *m = epoch;
                true
            }
        };
        f(&mut first_visit)
    })
}

/// A new node's top level: hnswlib's `-ln(U) * 1/ln(M)`.
fn draw_level(rng: &mut u64, mult: f64) -> u8 {
    ((-next_rand(rng).ln() * mult).floor() as u8).min(MAX_LEVEL)
}

/// splitmix64, so level assignment is reproducible without a dependency.
fn next_rand(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^= z >> 31;
    ((z >> 11) as f64 + 0.5) / (1u64 << 53) as f64
}

impl<S: Store> Hnsw<S> {
    /// Allocates the graph for every vector in `store`; call `build` to link them.
    pub fn new(store: S, p: Params) -> Self {
        let n = store.len();
        let (m, m0) = (p.m, p.m * 2);
        let mult = 1.0 / (p.m as f64).ln();
        let mut rng = p.seed;
        let levels: Vec<u8> = (0..n).map(|_| draw_level(&mut rng, mult)).collect();
        let mut upper_off = vec![NONE; n];
        let mut total = 0usize;
        for (i, &l) in levels.iter().enumerate() {
            if l > 0 {
                upper_off[i] = total as u32;
                total += l as usize * (m + 1);
            }
        }
        Self {
            store,
            m,
            m0,
            ef_construction: p.ef_construction,
            levels,
            links0: crate::zeroed_atomics(n * (m0 + 1)),
            upper_off,
            upper: crate::zeroed_atomics(total),
            stripes: (0..STRIPES).map(|_| Mutex::new(())).collect(),
            entry: RwLock::new((NONE, 0)),
            rng,
        }
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    pub fn len(&self) -> usize {
        self.levels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// Heap bytes of the index, store included.
    pub fn bytes(&self) -> usize {
        self.store.bytes()
            + self.levels.capacity()
            + (self.links0.capacity() + self.upper.capacity() + self.upper_off.capacity()) * 4
            + self.stripes.capacity() * std::mem::size_of::<Mutex<()>>()
    }

    /// Inserts every vector. The graph is the same on every run, whatever the thread count: vectors go in
    /// batches (doubling up to `BUILD_BATCH`); each batch searches the graph as it stood before the batch
    /// in parallel, also measuring its distance to the batch members before it, and chooses its links; the
    /// links are then written as if one vector at a time in id order (`apply`). (v31/hnswlib insert in parallel
    /// straight into the graph, so their neighbors change from one load to the next.)
    pub fn build(&self) {
        self.link_from(0);
    }

    /// Links the vectors `first..len()` (all of them unlinked), batch by batch as `build` does.
    fn link_from(&self, first: usize) {
        self.link_from_with(first, Self::apply);
    }

    fn link_from_with(&self, first: usize, apply: fn(&Self, Vec<Plan>)) {
        use rayon::prelude::*;
        let n = self.len();
        if first >= n {
            return;
        }
        let mut start = first;
        if self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner).0 == NONE {
            self.insert(start as u32);
            start += 1;
        }
        while start < n {
            let end = (start + start.min(BUILD_BATCH)).min(n);
            let plans: Vec<Plan> =
                (start..end).into_par_iter().map(|id| self.plan(id as u32, start as u32..id as u32)).collect();
            apply(self, plans);
            start = end;
        }
    }

    /// `insert` up to the links it chooses, against the graph as it stands (`id` itself left out) and the vectors
    /// `before` it in its batch, whose links are not written yet: per layer, the candidates found in the graph and
    /// those of the batch members on that layer, best first, through the neighbor-selection heuristic.
    fn plan(&self, id: u32, before: impl Iterator<Item = u32>) -> Plan {
        let level = self.levels[id as usize] as usize;
        let q = self.store.query_for(id);
        let (ep_id, max_level) = {
            let e = self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            (e.0, e.1 as usize)
        };
        // Per layer (index = layer), the candidates found in the graph.
        let mut found: Vec<Vec<Cand>> = vec![Vec::new(); level + 1];
        if ep_id != NONE {
            let mut ep = Cand { d: self.store.dist(&q, ep_id), id: ep_id };
            if level < max_level {
                ep = self.greedy(&q, ep, max_level, level + 1, false);
            }
            let mut eps = vec![ep];
            for lc in (0..=level.min(max_level)).rev() {
                let cands = self.search_layer(&q, &eps, self.ef_construction, lc, &|n| n != id, false);
                found[lc].clone_from(&cands);
                eps = cands;
            }
        }
        let batch: Vec<Cand> = before.map(|b| Cand { d: self.store.dist(&q, b), id: b }).collect();
        let mut links = Vec::new();
        for lc in (0..=level).rev() {
            let mut cands = std::mem::take(&mut found[lc]);
            cands.extend(batch.iter().filter(|b| self.levels[b.id as usize] as usize >= lc).copied());
            cands.sort();
            cands.dedup_by_key(|c| c.id);
            cands.truncate(self.ef_construction.max(self.m));
            if !cands.is_empty() {
                links.push((lc, self.heuristic(&cands, self.m)));
            }
        }
        Plan { id, level, links }
    }

    /// The write half of `insert` for a batch of plans: as if one plan at a time in the order given, each writing
    /// its own links and then a reverse link from each neighbor (`add_link`, which prunes a full neighbor's links),
    /// layer by layer, with the entry point raised after each. Each of those writes reads and writes one node's
    /// links on one layer and nothing else of the graph, so they are grouped by node and layer, each group keeps
    /// the plans' order, and the groups run in parallel: the graph is the one the plans written one at a time make,
    /// on any thread count. (Written one at a time, the reverse links were most of a build: one core of many.)
    fn apply(&self, plans: Vec<Plan>) {
        use rayon::prelude::*;
        let mut entry = *self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        // (node, layer, position in the one-at-a-time order, write)
        let mut writes: Vec<(u32, u8, u32, LinkWrite)> = Vec::new();
        for p in plans {
            for (lc, kept) in p.links {
                writes.push((p.id, lc as u8, 0, LinkWrite::Own(kept.iter().map(|c| c.id).collect())));
                for k in kept {
                    writes.push((k.id, lc as u8, 0, LinkWrite::Add(Cand { d: k.d, id: p.id })));
                }
            }
            if entry.0 == NONE || p.level > entry.1 as usize {
                entry = (p.id, p.level as u8);
            }
        }
        for (i, w) in writes.iter_mut().enumerate() {
            w.2 = i as u32;
        }
        writes.par_sort_unstable_by_key(|w| (w.0, w.1, w.2));
        let groups: Vec<&[(u32, u8, u32, LinkWrite)]> = writes.chunk_by(|a, b| a.0 == b.0 && a.1 == b.1).collect();
        groups.par_iter().for_each(|g| {
            for (node, lc, _, w) in *g {
                match w {
                    LinkWrite::Own(ids) => {
                        let _g = self.stripe(*node);
                        self.write_links_locked(*node, *lc as usize, ids);
                    }
                    LinkWrite::Add(c) => self.add_link(*node, *c, *lc as usize),
                }
            }
        });
        *self.entry.write().unwrap_or_else(std::sync::PoisonError::into_inner) = entry;
    }

    fn slots(&self, id: u32, lc: usize) -> &[AtomicU32] {
        if lc == 0 {
            let s = id as usize * (self.m0 + 1);
            &self.links0[s..s + self.m0 + 1]
        } else {
            let s = self.upper_off[id as usize] as usize + (lc - 1) * (self.m + 1);
            &self.upper[s..s + self.m + 1]
        }
    }

    fn stripe(&self, id: u32) -> std::sync::MutexGuard<'_, ()> {
        self.stripes[id as usize % STRIPES].lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn read_links(&self, id: u32, lc: usize, out: &mut Vec<u32>) {
        let _g = self.stripe(id);
        self.read_links_unlocked(id, lc, out);
    }

    /// `read_links` without the node's stripe lock, for a phase with no writer (`plan`: the batch's links are
    /// written after every plan is made, and a collection's writes run one at a time). Locking every node a batch's
    /// searches visited was a tenth of an import's CPU, threads waiting on each other.
    fn read_links_unlocked(&self, id: u32, lc: usize, out: &mut Vec<u32>) {
        let s = self.slots(id, lc);
        let n = s[0].load(Relaxed) as usize;
        out.clear();
        out.extend(s[1..=n].iter().map(|a| a.load(Relaxed)));
    }

    fn write_links_locked(&self, id: u32, lc: usize, ids: &[u32]) {
        let s = self.slots(id, lc);
        s[0].store(ids.len() as u32, Relaxed);
        for (slot, &v) in s[1..].iter().zip(ids) {
            slot.store(v, Relaxed);
        }
    }

    fn greedy(&self, q: &S::Query, mut ep: Cand, top: usize, bottom: usize, locked: bool) -> Cand {
        let mut nb = Vec::with_capacity(self.m + 1);
        for lc in (bottom..=top).rev() {
            loop {
                let mut changed = false;
                if locked {
                    self.read_links(ep.id, lc, &mut nb);
                } else {
                    self.read_links_unlocked(ep.id, lc, &mut nb);
                }
                for &n in &nb {
                    let d = self.store.dist(q, n);
                    if d < ep.d {
                        ep = Cand { d, id: n };
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
        }
        ep
    }

    /// Best-first search on one layer. Nodes rejected by `accept` are still expanded but never
    /// returned, as in hnswlib's filtered search. Result is sorted by distance.
    fn search_layer(
        &self,
        q: &S::Query,
        eps: &[Cand],
        ef: usize,
        lc: usize,
        accept: &dyn Fn(u32) -> bool,
        locked: bool,
    ) -> Vec<Cand> {
        with_visited(self.len(), |first_visit| {
            let mut cand: BinaryHeap<Reverse<Cand>> = BinaryHeap::new();
            let mut top: BinaryHeap<Cand> = BinaryHeap::new();
            let mut lower = f32::INFINITY;
            for &e in eps {
                if first_visit(e.id) {
                    cand.push(Reverse(e));
                    if accept(e.id) {
                        top.push(e);
                    }
                }
            }
            while top.len() > ef {
                top.pop();
            }
            if let Some(t) = top.peek() {
                lower = t.d;
            }
            let mut nb = Vec::with_capacity(self.m0 + 1);
            let mut fresh = Vec::with_capacity(self.m0 + 1);
            while let Some(Reverse(c)) = cand.pop() {
                if c.d > lower && top.len() >= ef {
                    break;
                }
                if locked {
                    self.read_links(c.id, lc, &mut nb);
                } else {
                    self.read_links_unlocked(c.id, lc, &mut nb);
                }
                // The neighbors not seen yet, their vectors fetched two ahead of their distances (the vectors are
                // read in no order: at millions of them each is a cache miss).
                fresh.clear();
                fresh.extend(nb.iter().copied().filter(|&n| first_visit(n)));
                for &n in fresh.iter().take(2) {
                    self.store.prefetch(n);
                }
                for (i, &n) in fresh.iter().enumerate() {
                    if let Some(&next) = fresh.get(i + 2) {
                        self.store.prefetch(next);
                    }
                    let d = self.store.dist(q, n);
                    if top.len() < ef || d < lower {
                        cand.push(Reverse(Cand { d, id: n }));
                        if accept(n) {
                            top.push(Cand { d, id: n });
                            if top.len() > ef {
                                top.pop();
                            }
                        }
                        if let Some(t) = top.peek() {
                            lower = t.d;
                        }
                    }
                }
            }
            let mut v = top.into_vec();
            v.sort();
            v
        })
    }

    /// hnswlib's getNeighborsByHeuristic2: keep a candidate only if it is closer to the base than to
    /// every neighbor already kept.
    fn heuristic(&self, sorted: &[Cand], m: usize) -> Vec<Cand> {
        if sorted.len() <= m {
            return sorted.to_vec();
        }
        let mut kept: Vec<Cand> = Vec::with_capacity(m);
        let mut qc = self.store.query_for(sorted[0].id);
        for &c in sorted {
            if kept.len() >= m {
                break;
            }
            self.store.query_into(c.id, &mut qc);
            if kept.iter().all(|k| self.store.dist(&qc, k.id) >= c.d) {
                kept.push(c);
            }
        }
        kept
    }

    fn add_link(&self, to: u32, new: Cand, lc: usize) {
        let cap = if lc == 0 { self.m0 } else { self.m };
        let _g = self.stripe(to);
        let s = self.slots(to, lc);
        let n = s[0].load(Relaxed) as usize;
        if s[1..=n].iter().any(|a| a.load(Relaxed) == new.id) {
            return;
        }
        if n < cap {
            s[n + 1].store(new.id, Relaxed);
            s[0].store(n as u32 + 1, Relaxed);
            return;
        }
        let qt = self.store.query_for(to);
        let mut all: Vec<Cand> = s[1..=n]
            .iter()
            .map(|a| {
                let id = a.load(Relaxed);
                Cand { d: self.store.dist(&qt, id), id }
            })
            .collect();
        all.push(Cand { d: new.d, id: new.id });
        all.sort();
        let kept: Vec<u32> = self.heuristic(&all, cap).iter().map(|c| c.id).collect();
        self.write_links_locked(to, lc, &kept);
    }

    pub fn insert(&self, id: u32) {
        let level = self.levels[id as usize] as usize;
        let q = self.store.query_for(id);
        let (ep_id, max_level) = {
            let e = self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            (e.0, e.1 as usize)
        };
        if ep_id == NONE {
            let mut e = self.entry.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            if e.0 == NONE {
                *e = (id, level as u8);
                return;
            }
        }
        let (ep_id, max_level) = if ep_id == NONE {
            let e = self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            (e.0, e.1 as usize)
        } else {
            (ep_id, max_level)
        };
        let mut ep = Cand { d: self.store.dist(&q, ep_id), id: ep_id };
        if level < max_level {
            ep = self.greedy(&q, ep, max_level, level + 1, true);
        }
        let mut eps = vec![ep];
        for lc in (0..=level.min(max_level)).rev() {
            let cands = self.search_layer(&q, &eps, self.ef_construction, lc, &|n| n != id, true);
            let kept = self.heuristic(&cands, self.m);
            {
                let _g = self.stripe(id);
                self.write_links_locked(id, lc, &kept.iter().map(|c| c.id).collect::<Vec<_>>());
            }
            for &k in &kept {
                self.add_link(k.id, Cand { d: k.d, id }, lc);
            }
            eps = cands;
        }
        if level > max_level {
            let mut e = self.entry.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            if level > e.1 as usize {
                *e = (id, level as u8);
            }
        }
    }

    /// k nearest to a unit-length query; `accept` filters results without cutting the graph walk.
    pub fn search(&self, unit_query: &[f32], k: usize, ef: usize, accept: &dyn Fn(u32) -> bool) -> Vec<Cand> {
        let (ep_id, max_level) = *self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        if ep_id == NONE {
            return Vec::new();
        }
        let q = self.store.prepare(unit_query);
        let mut ep = Cand { d: self.store.dist(&q, ep_id), id: ep_id };
        if max_level > 0 {
            ep = self.greedy(&q, ep, max_level as usize, 1, true);
        }
        let mut r = self.search_layer(&q, &[ep], ef.max(k), 0, accept, true);
        r.truncate(k);
        r
    }
}

impl<S: Store> Hnsw<S> {
    /// Writes the graph (not the store).
    pub fn save_graph(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::persist::*;
        let (ep, top) = *self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        for v in [self.m as u64, self.m0 as u64, self.ef_construction as u64, u64::from(ep), u64::from(top), self.rng] {
            put_u64(w, v)?;
        }
        put_bytes(w, &self.levels)?;
        put_u32s(w, self.links0.iter().map(|a| a.load(Relaxed)))?;
        put_u32s(w, self.upper_off.iter().copied())?;
        put_u32s(w, self.upper.iter().map(|a| a.load(Relaxed)))
    }

    /// A graph written by `save_graph` over `store`.
    pub fn load_graph(store: S, r: &mut dyn std::io::Read) -> std::io::Result<Self> {
        use crate::persist::*;
        let bad = |what: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("graph: {what}"));
        let m = get_len(r)?;
        let m0 = get_len(r)?;
        let ef_construction = get_len(r)?;
        let ep = get_u64(r)? as u32;
        let top = get_u64(r)? as u8;
        let rng = get_u64(r)?;
        let levels = get_bytes(r)?;
        let links0 = get_u32s(r)?;
        let upper_off = get_u32s(r)?;
        let upper = get_u32s(r)?;
        let n = levels.len();
        if n != store.len() || links0.len() != n * (m0 + 1) || upper_off.len() != n {
            return Err(bad("sizes do not match the store"));
        }
        Ok(Self {
            store,
            m,
            m0,
            ef_construction,
            levels,
            links0: links0.into_iter().map(AtomicU32::new).collect(),
            upper_off,
            upper: upper.into_iter().map(AtomicU32::new).collect(),
            stripes: (0..STRIPES).map(|_| Mutex::new(())).collect(),
            entry: RwLock::new((ep, top)),
            rng,
        })
    }
}

impl<S: GrowStore> Hnsw<S> {
    /// Adds `vectors` (prepared as the store expects: unit length for cosine) after the existing ones and
    /// links them; returns the id of the first.
    pub fn append(&mut self, vectors: &[&[f32]]) -> u32 {
        let first = self.push(vectors);
        self.link_new(first);
        first
    }

    /// Links the vectors from `first` on, which `push` added. Takes `&self`: searches can run meanwhile, as
    /// readers and writers take the same per-node locks; a search sees each new vector once its links are
    /// written. The graph is the one `append` builds.
    pub fn link_new(&self, first: u32) {
        self.link_from(first as usize);
    }

    /// Puts `v` in place of node `id`'s vector (hnswlib's `replace_deleted`: a deleted node's slot taken by a new
    /// vector); `relink` then fits its links to it. The only part that needs `&mut self`. The node keeps its level.
    pub fn replace(&mut self, id: u32, v: &[f32]) {
        self.store.replace(id, v);
    }

    /// hnswlib's `updatePoint` with every neighbor updated, then `repairConnectionsForUpdate`, for nodes whose
    /// vectors `replace` changed: on each of a node's layers its old neighbors choose their links again among the
    /// node, its neighbors and theirs (the neighbor-selection heuristic), and the node is linked anew from the
    /// entry point as an insert links it (keeping its level). As `link_from` does for new nodes, the nodes go in
    /// batches whose plans are made in parallel against the graph as it stands and applied as if one node at a time
    /// in the order given, so the graph is the same whatever the thread count (hnswlib updates in parallel straight
    /// into the graph). Takes `&self`: searches run meanwhile (one may reach a node through a link not repaired
    /// yet, which costs recall, not correctness: the node holds its new vector).
    pub fn relink(&self, ids: &[u32]) {
        self.relink_with(ids, Self::apply);
    }

    fn relink_with(&self, ids: &[u32], apply: fn(&Self, Vec<Plan>)) {
        use rayon::prelude::*;
        let ep_id = self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner).0;
        if ep_id == NONE || self.len() < 2 {
            return;
        }
        for batch in ids.chunks(BUILD_BATCH) {
            let repairs: Vec<Vec<(u32, usize, Vec<u32>)>> = batch.par_iter().map(|&id| self.plan_repair(id)).collect();
            for (n, lc, links) in repairs.into_iter().flatten() {
                let _g = self.stripe(n);
                self.write_links_locked(n, lc, &links);
            }
            let plans: Vec<Plan> =
                batch.par_iter().enumerate().map(|(i, &id)| self.plan(id, batch[..i].iter().copied())).collect();
            apply(self, plans);
        }
    }

    /// `updatePoint`'s half of `relink` for one node: the new links of its old neighbors, per layer.
    fn plan_repair(&self, id: u32) -> Vec<(u32, usize, Vec<u32>)> {
        let level = self.levels[id as usize] as usize;
        let (mut one_hop, mut two_hop) = (Vec::new(), Vec::new());
        let mut out = Vec::new();
        for lc in 0..=level {
            self.read_links(id, lc, &mut one_hop);
            if one_hop.is_empty() {
                continue;
            }
            let mut cands: Vec<u32> = vec![id];
            for &n in &one_hop {
                cands.push(n);
                self.read_links(n, lc, &mut two_hop);
                cands.extend_from_slice(&two_hop);
            }
            cands.sort_unstable();
            cands.dedup();
            let cap = if lc == 0 { self.m0 } else { self.m };
            for &n in &one_hop {
                let qn = self.store.query_for(n);
                let mut scored: Vec<Cand> =
                    cands.iter().filter(|&&c| c != n).map(|&c| Cand { d: self.store.dist(&qn, c), id: c }).collect();
                // The `ef_construction` closest, sorted (the order is total, so this is `sort` + `truncate`).
                if scored.len() > self.ef_construction && self.ef_construction > 0 {
                    scored.select_nth_unstable(self.ef_construction - 1);
                    scored.truncate(self.ef_construction);
                }
                scored.sort();
                out.push((n, lc, self.heuristic(&scored, cap).iter().map(|c| c.id).collect()));
            }
        }
        out
    }

    /// Adds `vectors` after the existing ones, not linked yet (`link_new` links them; no search reaches
    /// them before). Returns the id of the first. The only part of an append that needs `&mut self`.
    pub fn push(&mut self, vectors: &[&[f32]]) -> u32 {
        let first = self.len();
        let mult = 1.0 / (self.m as f64).ln();
        for v in vectors {
            self.store.push(v);
            let level = draw_level(&mut self.rng, mult);
            self.levels.push(level);
            if level > 0 {
                self.upper_off.push(self.upper.len() as u32);
                self.upper.extend((0..level as usize * (self.m + 1)).map(|_| AtomicU32::new(0)));
            } else {
                self.upper_off.push(NONE);
            }
            self.links0.extend((0..self.m0 + 1).map(|_| AtomicU32::new(0)));
        }
        first as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::F32Store;

    fn random_vectors(n: usize, dim: usize, seed: u64) -> Vec<f32> {
        let mut s = seed;
        (0..n * dim).map(|_| (next_rand(&mut s) * 2.0 - 1.0) as f32).collect()
    }

    impl<S: Store> Hnsw<S> {
        /// `apply` written plainly: one plan at a time, its own links and then the reverse links, layer by layer.
        pub(super) fn apply_one_at_a_time(&self, plans: Vec<Plan>) {
            for p in plans {
                for (lc, kept) in p.links {
                    {
                        let _g = self.stripe(p.id);
                        self.write_links_locked(p.id, lc, &kept.iter().map(|c| c.id).collect::<Vec<_>>());
                    }
                    for k in kept {
                        self.add_link(k.id, Cand { d: k.d, id: p.id }, lc);
                    }
                }
                let mut e = self.entry.write().unwrap_or_else(std::sync::PoisonError::into_inner);
                if e.0 == NONE || p.level > e.1 as usize {
                    *e = (p.id, p.level as u8);
                }
            }
        }

        fn graph(&self) -> (Vec<u32>, Vec<u32>, (u32, u8)) {
            (
                self.links0.iter().map(|a| a.load(Relaxed)).collect(),
                self.upper.iter().map(|a| a.load(Relaxed)).collect(),
                *self.entry.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            )
        }
    }

    /// The writes grouped by node and layer and run in parallel make the graph that one plan at a time makes:
    /// a build (with neighbors pruned: more vectors than links), an append and a relink, on 1 and 8 threads.
    #[test]
    fn parallel_writes_make_the_one_at_a_time_graph() {
        let (n, extra, dim) = (6000, 1500, 8);
        let data = random_vectors(n + extra, dim, 42);
        let p = Params { m: 6, ef_construction: 40, seed: 7 };
        for threads in [1, 8] {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().expect("pool");
            pool.install(|| {
                let mut a = Hnsw::new(F32Store::new(dim, data[..n * dim].to_vec()), p);
                let mut b = Hnsw::new(F32Store::new(dim, data[..n * dim].to_vec()), p);
                a.link_from_with(0, Hnsw::apply);
                b.link_from_with(0, Hnsw::apply_one_at_a_time);
                assert_eq!(a.graph(), b.graph(), "build, {threads} threads");
                let added: Vec<&[f32]> = data[n * dim..].chunks_exact(dim).collect();
                let (fa, fb) = (a.push(&added), b.push(&added));
                a.link_from_with(fa as usize, Hnsw::apply);
                b.link_from_with(fb as usize, Hnsw::apply_one_at_a_time);
                assert_eq!(a.graph(), b.graph(), "append, {threads} threads");
                let ids: Vec<u32> = (0..(n + extra) as u32).step_by(3).rev().collect();
                a.relink_with(&ids, Hnsw::apply);
                b.relink_with(&ids, Hnsw::apply_one_at_a_time);
                assert_eq!(a.graph(), b.graph(), "relink, {threads} threads");
            });
        }
    }
}
