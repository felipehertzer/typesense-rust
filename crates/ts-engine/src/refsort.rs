//! Reference sorts `$Coll(field:order)`: which documents of `Coll` a result references (v31
//! `Index::get_ref_seq_ids` / `get_ref_seq_ids_helper`, src/index.cpp:8911) and how their values make the
//! result's score (the reference branches of `Index::compute_sort_scores`, src/index.cpp:5758).
//!
//! The referenced documents of a result, in v31's order of cases:
//! 1. the filter joined on `Coll` (`$Coll(...)` in `filter_by`): the joined documents of this result, in
//!    either direction (this collection references `Coll`, or `Coll` references this collection);
//! 2. this collection references `Coll`: every document the result references;
//! 3. a collection joined in the filter references `Coll`: the documents those joined documents reference;
//! 4. otherwise none.
//!
//! Scores: a number is the minimum (ASC) or maximum (DESC) over the referenced documents, a string its rank
//! likewise, an `_eval` the score of each referenced document reduced the same way (`mode: sum`) or the first
//! match.
//!
//! Deviation: v31's first-match `_eval` over referenced documents moves one cursor across the arrays of all
//! expressions (`ref_filter_indexes[j]`), so it can miss a match of a later expression; here the first
//! referenced document (ascending) that matches any expression gives the score of the first expression it
//! matches.

use crate::collection::Collection;
use crate::references;
use roaring::RoaringBitmap;
use std::collections::HashMap;
use std::sync::Arc;
use ts_index::Index;
use ts_index::columns::STR_RANK_NOT_FOUND;
use ts_search::rank::{Missing, RefScore, SortKind};

/// Where a result's referenced documents come from.
#[derive(Debug)]
enum Resolve {
    /// Computed for the results up front (joins).
    PerDoc(HashMap<u32, Vec<u32>>),
    /// This collection's reference field (its helper column); `only` keeps the documents a join matched.
    Field { field: Box<ts_schema::Field>, only: Option<RoaringBitmap> },
    /// No referenced document for any result.
    None,
}

/// A hop of a nested reference sort, from the documents of one collection of the path to the next's.
enum Hop {
    /// The collection references the next through `field`.
    Forward(Arc<Collection>, ts_schema::Field),
    /// The next collection (`to`) references this one through its `field`: its documents pointing at each one,
    /// kept to those its join matched (`only`) when the filter joined it.
    Reverse { to: Arc<Collection>, field: ts_schema::Field, only: Option<RoaringBitmap> },
}

pub struct RefSort {
    ref_coll: Arc<Collection>,
    /// For a nested reference sort (`$A($B(…))`), the hops after the first.
    hops: Vec<Hop>,
    /// The sorted collection is the result's own collection (its index is the one passed in).
    same_collection: bool,
    kind: SortKind,
    asc: bool,
    missing: Missing,
    resolve: Resolve,
}

impl RefSort {
    /// `kind` is the inner sort, standardized against `ref_coll` (a field, a string field or `_eval`).
    /// `path` is a nested sort's collections from the outermost in (`$A($B(…))`: A, B), else empty.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        coll: &Collection,
        ref_coll: Arc<Collection>,
        kind: SortKind,
        asc: bool,
        missing: Missing,
        joined: &HashMap<String, RoaringBitmap>,
        peers: &dyn references::Peers,
        path: &[String],
        via: Option<&str>,
    ) -> Self {
        let same_collection = std::ptr::eq(Arc::as_ptr(&ref_coll), coll);
        let mut hops = Vec::new();
        // The first hop goes to the outermost collection of a nested sort; the rest follow reference fields.
        let first = match path.first().and_then(|n| peers.collection(n)) {
            Some(first) if path.len() > 1 => {
                let mut from = first.clone();
                for name in &path[1..] {
                    let to = peers.collection(name);
                    let Some(to) = to else {
                        return Self {
                            ref_coll,
                            hops: Vec::new(),
                            same_collection,
                            kind,
                            asc,
                            missing,
                            resolve: Resolve::None,
                        };
                    };
                    if let Some(field) = references::reference_field_to(&from.state(), name, peers) {
                        hops.push(Hop::Forward(from.clone(), field));
                    } else if let Some(field) = references::reference_field_to(&to.state(), &from.name(), peers) {
                        let only = joined.get(&to.name()).cloned();
                        hops.push(Hop::Reverse { to: to.clone(), field, only });
                    } else {
                        return Self {
                            ref_coll,
                            hops: Vec::new(),
                            same_collection,
                            kind,
                            asc,
                            missing,
                            resolve: Resolve::None,
                        };
                    }
                    from = to;
                }
                first
            }
            _ => ref_coll.clone(),
        };
        let resolve = Self::first_hop(coll, &first, joined, peers, via);
        Self { ref_coll, hops, same_collection, kind, asc, missing, resolve }
    }

    /// The documents of `target` each result references (cases 1–4 of the module doc); through the reference field
    /// `via` when the join names one (`$people.editor_id(...)`: typesense#3034).
    fn first_hop(
        coll: &Collection,
        target: &Arc<Collection>,
        joined: &HashMap<String, RoaringBitmap>,
        peers: &dyn references::Peers,
        via: Option<&str>,
    ) -> Resolve {
        let state = coll.state();
        let ref_coll = target;
        let ref_name = ref_coll.name();
        let named = references::with_join_field(&ref_name, via);
        if let Some(matched) = joined.get(&ref_name) {
            match references::reference_field_to(&state, &named, peers) {
                Some(field) => Resolve::Field { field: Box::new(field), only: Some(matched.clone()) },
                None => Resolve::PerDoc(reverse_refs(
                    ref_coll,
                    &references::with_join_field(&coll.name(), via),
                    matched,
                    peers,
                )),
            }
        } else if let Some(field) = references::reference_field_to(&state, &named, peers) {
            Resolve::Field { field: Box::new(field), only: None }
        } else {
            via_joined(coll, &ref_name, joined, peers).map_or(Resolve::None, Resolve::PerDoc)
        }
    }

    fn ref_ids(&self, ix: &Index, seq_id: u32) -> Vec<u32> {
        let mut ids = self.resolve.ids(ix, seq_id);
        for hop in &self.hops {
            ids = match hop {
                Hop::Forward(from, field) => {
                    let from_ix = from.index();
                    ids.iter().flat_map(|r| references::doc_refs(&from_ix, field, *r).unwrap_or_default()).collect()
                }
                Hop::Reverse { to, field, only } => {
                    let to_ix = to.index();
                    let helper = format!("{}{}", field.name, ts_schema::field::REFERENCE_HELPER_FIELD_SUFFIX);
                    let Some(num) = to_ix.num.get(&helper) else { return Vec::new() };
                    ids.iter()
                        .flat_map(|r| num.get(i64::from(*r)).iter().collect::<Vec<u32>>())
                        .filter(|d| only.as_ref().is_none_or(|m| m.contains(*d)))
                        .collect()
                }
            };
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    fn score_in(&self, ref_ix: &Index, ids: &[u32]) -> i64 {
        match &self.kind {
            SortKind::Numeric(f) => {
                let col = ref_ix.sort.get(f);
                let vals = ids.iter().filter_map(|r| col.and_then(|c| c.get(*r)));
                let picked = if self.asc { vals.min() } else { vals.max() };
                let mut v = picked.unwrap_or(i64::MIN);
                if v == i64::MIN && self.missing == Missing::First {
                    v = if self.asc { i64::MIN + 1 } else { i64::MAX };
                }
                v
            }
            SortKind::Str(f) => {
                let rank = |r: &u32| ref_ix.str_sort.get(f).map_or(STR_RANK_NOT_FOUND, |c| c.rank(*r));
                // v31 `reference_string_sort_score`: from INT64_MAX (ASC) or 0 (DESC).
                let mut v = if ids.is_empty() {
                    STR_RANK_NOT_FOUND
                } else if self.asc {
                    ids.iter().map(rank).fold(i64::MAX, i64::min)
                } else {
                    ids.iter().map(rank).fold(0, i64::max)
                };
                if v == STR_RANK_NOT_FOUND
                    && ((self.asc && self.missing == Missing::First) || (!self.asc && self.missing == Missing::Last))
                {
                    v = -v;
                }
                v
            }
            SortKind::Eval { exprs, sum: true } => {
                if ids.is_empty() {
                    return 0;
                }
                let mut selected = if self.asc { i64::MAX } else { i64::MIN };
                for r in ids {
                    let total: i128 =
                        exprs.iter().filter(|(set, _)| set.contains(*r)).map(|(_, sc)| i128::from(*sc)).sum();
                    let clamped = total.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
                    selected = if self.asc { selected.min(clamped) } else { selected.max(clamped) };
                }
                selected
            }
            SortKind::Geo(g) => g.ranked(self.geo_raw(ref_ix, g, ids)),
            // Deviation: v31 reads the vector at the result's own sequence id in the referenced collection's index
            // (index.cpp:5990, a document of another collection); here the nearest (ASC) or farthest (DESC) of the
            // referenced documents' vectors, 2.0 without any, as for a document without its vector.
            SortKind::VectorQuery { field, query, distance_threshold } => {
                let ds = ids
                    .iter()
                    .filter_map(|r| ref_ix.vectors.get(field).and_then(|vf| vf.distance(query, *r)))
                    .map(|d| if d > *distance_threshold { f32::MAX } else { d });
                let picked = if self.asc { ds.reduce(f32::min) } else { ds.reduce(f32::max) };
                ts_index::float_to_int64(picked.unwrap_or(2.0))
            }
            SortKind::Eval { exprs, sum: false } => {
                ids.iter().find_map(|r| exprs.iter().find(|(set, _)| set.contains(*r)).map(|(_, sc)| *sc)).unwrap_or(0)
            }
            _ => 0,
        }
    }
}

impl RefSort {
    /// v31 `get_referenced_geo_distance` (index.cpp:9041): 0 without references, else the nearest (ASC) or
    /// farthest (DESC) of the referenced documents' distances.
    fn geo_raw(&self, ref_ix: &Index, g: &ts_search::rank::GeoSort, ids: &[u32]) -> i64 {
        if ids.is_empty() {
            return 0;
        }
        let ds = ids.iter().map(|r| g.distance(ref_ix, *r));
        if self.asc { ds.min().unwrap_or(i64::MAX) } else { ds.max().unwrap_or(i64::MIN) }
    }
}

impl Resolve {
    /// The referenced documents of `seq_id` (a document of the collection whose index is `ix`).
    fn ids(&self, ix: &Index, seq_id: u32) -> Vec<u32> {
        match self {
            Resolve::PerDoc(m) => m.get(&seq_id).cloned().unwrap_or_default(),
            Resolve::Field { field, only } => {
                let ids = references::doc_refs(ix, field, seq_id).unwrap_or_default();
                match only {
                    Some(m) => ids.into_iter().filter(|r| m.contains(*r)).collect(),
                    None => ids,
                }
            }
            Resolve::None => Vec::new(),
        }
    }
}

/// The documents of another collection a result references, for a reference facet (v31
/// `Index::get_reference_facet_ids`, index.cpp:4710): the cases of a reference sort.
#[derive(Debug)]
pub struct RefDocs(Resolve);

impl RefDocs {
    /// Built before the caller takes `coll`'s index lock (case 3 reads it).
    pub fn new(
        coll: &Collection,
        ref_coll: &Arc<Collection>,
        joined: &HashMap<String, RoaringBitmap>,
        peers: &dyn references::Peers,
        via: Option<&str>,
    ) -> Self {
        Self(RefSort::first_hop(coll, ref_coll, joined, peers, via))
    }

    /// The referenced documents of the result `seq_id`; `ix` is the result's collection's index.
    pub fn of(&self, ix: &Index, seq_id: u32) -> Vec<u32> {
        self.0.ids(ix, seq_id)
    }
}

/// Case 3: the first joined collection that references `ref_name` (v31 takes the first in name order); for
/// each result, the documents its joined documents reference.
fn via_joined(
    coll: &Collection,
    ref_name: &str,
    joined: &HashMap<String, RoaringBitmap>,
    peers: &dyn references::Peers,
) -> Option<HashMap<u32, Vec<u32>>> {
    let mut names: Vec<&String> = joined.keys().collect();
    names.sort();
    for joined_name in names {
        let matched = &joined[joined_name];
        let Some(joined_coll) = peers.collection(joined_name) else { continue };
        let Some(to_ref) = references::reference_field_to(&joined_coll.state(), ref_name, peers) else { continue };
        // Each result's joined documents, either direction.
        let of_result: HashMap<u32, Vec<u32>> = match references::reference_field_to(&coll.state(), joined_name, peers)
        {
            Some(f) => {
                let ix = coll.index();
                ix.seq_ids
                    .iter()
                    .map(|seq| {
                        (
                            seq,
                            references::doc_refs(&ix, &f, seq)
                                .unwrap_or_default()
                                .into_iter()
                                .filter(|j| matched.contains(*j))
                                .collect(),
                        )
                    })
                    .collect()
            }
            None => reverse_refs(&joined_coll, &coll.name(), matched, peers),
        };
        let joined_ix = joined_coll.index();
        let per_doc = of_result
            .into_iter()
            .map(|(seq, js)| {
                let ids: Vec<u32> =
                    js.iter().flat_map(|j| references::doc_refs(&joined_ix, &to_ref, *j).unwrap_or_default()).collect();
                (seq, ids)
            })
            .collect();
        return Some(per_doc);
    }
    None
}

/// For each result of `coll_name`, the documents of `ref_coll` among `matched` that reference it.
fn reverse_refs(
    ref_coll: &Collection,
    coll_name: &str,
    matched: &RoaringBitmap,
    peers: &dyn references::Peers,
) -> HashMap<u32, Vec<u32>> {
    let mut out: HashMap<u32, Vec<u32>> = HashMap::new();
    let Some(field) = references::reference_field_to(&ref_coll.state(), coll_name, peers) else { return out };
    let ix = ref_coll.index();
    for r in matched {
        for seq in references::doc_refs(&ix, &field, r).unwrap_or_default() {
            out.entry(seq).or_default().push(r);
        }
    }
    out
}

impl std::fmt::Debug for RefSort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefSort")
            .field("collection", &self.ref_coll.name())
            .field("kind", &self.kind)
            .field("asc", &self.asc)
            .finish()
    }
}

impl RefScore for RefSort {
    fn score(&self, ix: &Index, seq_id: u32) -> i64 {
        // v31 draws `_rand` per result, references or not (index.cpp:6010).
        if let SortKind::Random(r) = &self.kind {
            return i64::from(r.draw(seq_id));
        }
        let ids = self.ref_ids(ix, seq_id);
        if self.same_collection { self.score_in(ix, &ids) } else { self.score_in(&self.ref_coll.index(), &ids) }
    }

    fn is_eval(&self) -> bool {
        matches!(self.kind, SortKind::Eval { .. })
    }

    fn geo_distance(&self, ix: &Index, seq_id: u32) -> Option<(String, i64)> {
        let SortKind::Geo(g) = &self.kind else { return None };
        let ids = self.ref_ids(ix, seq_id);
        let raw = if self.same_collection {
            self.geo_raw(ix, g, &ids)
        } else {
            self.geo_raw(&self.ref_coll.index(), g, &ids)
        };
        Some((g.field.clone(), if g.precision != 0 { raw } else { g.ranked(raw) }))
    }

    fn name_and_type(&self) -> (String, &'static str) {
        crate::search::kind_descriptor(&self.ref_coll.state(), &self.kind)
    }
}
