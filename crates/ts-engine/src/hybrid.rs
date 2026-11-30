//! Hybrid search: keyword results fused with vector results by reciprocal rank, as v31 `Index::search`
//! does it (src/index.cpp:4158–4345), then reranked over the kept results when `rerank_hybrid_matches`
//! is on (`Index::compute_aux_scores`, index.cpp:9074).
//!
//! Deviations (v31 is wrong there):
//! - `group_by`: v31 reranks only in its first group pass (over group heads) and not in the second one that
//!   makes the results (`compute_aux_scores` walks the topster map, empty in that pass), so
//!   `rerank_hybrid_matches` is ignored; here the kept results are reranked, then grouped exactly;
//! - flat search (`flat_search_cutoff`): v31 returns every filtered document unsorted, without `k` or
//!   `distance_threshold` (`process_results_bruteforce`, index.cpp:3332), so the vector rank of the fusion
//!   is the seq_id order and every filtered document counts in `found`. Here the flat path is the exact form
//!   of the HNSW path: sorted by distance, `distance_threshold` applied, the `k` nearest kept;
//! - a kept document without a vector: v31 leaves its distance at -1 and ranks it the closest in the
//!   rerank (index.cpp:9145); here it ranks last.

use roaring::RoaringBitmap;
use std::collections::HashMap;
use ts_index::vectors::{VecHit, VectorField};
use ts_index::{Index, float_to_int64, int64_to_float};
use ts_search::rank::{self, Scored, SortSpec};

/// What a hybrid hit shows besides its sort scores.
#[derive(Debug, Clone, Copy)]
pub struct HybridInfo {
    pub text_match: i64,
    /// `-1` when the document has no distance (v31 leaves `vector_distance` out then).
    pub vector_distance: f32,
}

pub struct HybridResult {
    /// The kept results (v31's topster) with their final scores.
    pub kept: ts_search::text::IdMap<Scored>,
    pub info: HashMap<u32, HybridInfo>,
    /// Every matching document (keyword matches and vector matches): `found` and facets.
    pub ids: RoaringBitmap,
}

pub struct VectorSearch<'a> {
    pub field: &'a VectorField,
    /// The query vector as the index compares it (normalized for cosine).
    pub query: Vec<f32>,
    /// `k` as given; 0 = not given, `default_k` is used.
    pub k: usize,
    /// v31's k when none is given: `fetch_size` for a semantic search, `max(fetch_size, 100)` for a hybrid one.
    pub default_k: usize,
    pub ef: usize,
    pub alpha: f32,
    pub distance_threshold: f32,
    pub flat_search_cutoff: usize,
    /// The document the query vector came from (`id:` parameter), left out of the results.
    pub query_doc: Option<u32>,
}

/// A filter leaving fewer documents than this is searched exactly instead of through the graph. Deviation:
/// v31 walks the graph unless `flat_search_cutoff` says otherwise.
const EXACT_BELOW: usize = 2_000;

impl VectorSearch<'_> {
    /// The vector matches, closest first: exact when the filter leaves fewer than `flat_search_cutoff`
    /// documents, else through the HNSW graph. One more is fetched when the query document is among the
    /// candidates, since it is left out.
    pub fn nearest(&self, filter: Option<&RoaringBitmap>, excluded: &RoaringBitmap) -> Vec<VecHit> {
        let k = if self.k == 0 { self.default_k } else { self.k };
        self.fetch(filter, excluded, k + self.query_doc_extra(filter)).1
    }

    fn query_doc_extra(&self, filter: Option<&RoaringBitmap>) -> usize {
        usize::from(self.query_doc.is_some_and(|q| filter.is_none_or(|f| f.contains(q))))
    }

    /// The `k` nearest candidates, then the query document and those past `distance_threshold` left out;
    /// also how many the graph returned.
    fn fetch(&self, filter: Option<&RoaringBitmap>, excluded: &RoaringBitmap, k: usize) -> (usize, Vec<VecHit>) {
        let mut hits = match filter {
            // No document left: v31 stops before the vector search (index.cpp:3289); a graph walk would visit
            // every node looking for one.
            Some(f) if f.is_subset(excluded) => Vec::new(),
            // Few documents left: exact distances to each (`flat_search_cutoff`, or under EXACT_BELOW, where
            // walking the graph for them costs more than comparing them all and may miss some).
            Some(f) if (f.len() as usize) < self.flat_search_cutoff.max(EXACT_BELOW) => {
                let allowed = f - excluded;
                self.field.exact(&self.query, &allowed)
            }
            _ => {
                let accept = |seq: u32| !excluded.contains(seq) && filter.is_none_or(|f| f.contains(seq));
                self.field.search(&self.query, k, self.ef, &accept)
            }
        };
        hits.truncate(k);
        let fetched = hits.len();
        hits.retain(|h| Some(h.seq_id) != self.query_doc && h.distance.abs() <= self.distance_threshold);
        (fetched, hits)
    }

    /// v31 `process_grouped_vector_results_hnsw` (index.cpp:3437) for `group_by`: without a given `k`, the
    /// nearest are fetched again with a larger k until they fall in `target_groups` groups (`groups_of`
    /// counts them), the graph runs out or k reaches `max_k`. As there, only the first k counts the query
    /// document.
    pub fn nearest_covering(
        &self,
        filter: Option<&RoaringBitmap>,
        excluded: &RoaringBitmap,
        target_groups: usize,
        max_k: usize,
        groups_of: &dyn Fn(&[VecHit]) -> usize,
    ) -> Vec<VecHit> {
        if self.k != 0 {
            return self.nearest(filter, excluded);
        }
        let mut k = self.default_k + self.query_doc_extra(filter);
        let max_k = max_k.max(k);
        loop {
            let (fetched, hits) = self.fetch(filter, excluded, k);
            let groups = groups_of(&hits);
            if hits.is_empty() || groups >= target_groups || fetched < k || k >= max_k {
                return hits;
            }
            let mut next = (k + 1).max(k * 2);
            if groups > 0 {
                next = (k + 1).max((hits.len() as f64 / groups as f64 * target_groups as f64).ceil() as usize);
            }
            k = max_k.min(next);
        }
    }
}

/// v31's hybrid fusion. `kept_text` holds the kept keyword matches (v31's topster), best first, with the
/// text match in the match slot; `text_ids` every keyword match. The results are cut to `keep` (None under
/// `group_by`, where the caller groups them); `aux_text` gives the text-match scores of vector-only
/// documents (ascending ids) for the rerank.
#[allow(clippy::too_many_arguments)]
pub fn fuse(
    ix: &Index,
    sorts: &[SortSpec],
    kept_text: Vec<Scored>,
    text_ids: &RoaringBitmap,
    vector_hits: &[VecHit],
    vs: &VectorSearch<'_>,
    keep: Option<usize>,
    rerank: bool,
    aux_text: &dyn Fn(&[u32]) -> Vec<i64>,
) -> HybridResult {
    let alpha = vs.alpha;
    let text_weight = (1.0f64 - f64::from(alpha)) as f32;

    let mut kept = kept_text;
    let mut info: HashMap<u32, HybridInfo> = HashMap::with_capacity(kept.len() + vector_hits.len());

    // Text part: (1 / dense text rank) × (1 − alpha).
    let mut text_rank = 0i64;
    let mut last = i64::MAX;
    for kv in &mut kept {
        let Ok(mi) = usize::try_from(kv.match_score_index) else { continue };
        if mi > 2 {
            continue;
        }
        let tm = kv.scores[mi];
        if tm < last {
            text_rank += 1;
        }
        last = tm;
        kv.scores[mi] = float_to_int64(((1.0 / text_rank as f64) * f64::from(text_weight)) as f32);
        info.insert(kv.seq_id, HybridInfo { text_match: tm, vector_distance: -1.0 });
    }

    // Vector part: (1 / (vector rank + 1)) × alpha, added to a kept keyword match or as a new result.
    let rank_of: HashMap<u32, usize> = vector_hits.iter().enumerate().map(|(i, h)| (h.seq_id, i)).collect();
    let mut by_seq: Vec<&VecHit> = vector_hits.iter().collect();
    by_seq.sort_by_key(|h| h.seq_id);
    let pos: HashMap<u32, usize> = kept.iter().enumerate().map(|(i, k)| (k.seq_id, i)).collect();
    let mut ids = text_ids.clone();
    let sorter = rank::Sorter::new(sorts, ix);
    for h in by_seq {
        let vec_part = (1.0 / (rank_of[&h.seq_id] + 1) as f64) * f64::from(alpha);
        if let Some(&i) = pos.get(&h.seq_id) {
            let kv = kept[i];
            let Ok(mi) = usize::try_from(kv.match_score_index) else { continue };
            let match_score = float_to_int64((f64::from(int64_to_float(kv.scores[mi])) + vec_part) as f32);
            kept[i] = sorter.score_v(h.seq_id, match_score, h.distance);
            if let Some(e) = info.get_mut(&h.seq_id) {
                e.vector_distance = h.distance;
            }
        } else {
            let s = sorter.score_v(h.seq_id, float_to_int64(vec_part as f32), h.distance);
            kept.push(s);
            info.insert(h.seq_id, HybridInfo { text_match: 0, vector_distance: h.distance });
            ids.insert(h.seq_id);
        }
    }
    kept.sort_by(|a, b| b.cmp(a));
    if let Some(n) = keep {
        kept.truncate(n);
    }

    if rerank {
        // Missing halves first: the text score of vector-only results (in one pass over them by id, as v31
        // does), the distance of keyword-only ones.
        let mut vector_only = Vec::new();
        for kv in &kept {
            let e = info.get_mut(&kv.seq_id).expect("every kept result has info");
            if e.text_match == 0 {
                vector_only.push(kv.seq_id);
            } else if e.vector_distance == -1.0
                && let Some(d) = vs.field.distance(&vs.query, kv.seq_id)
            {
                e.vector_distance = d;
            }
        }
        vector_only.sort_unstable();
        for (seq, score) in vector_only.iter().zip(aux_text(&vector_only)) {
            info.get_mut(seq).expect("every kept result has info").text_match = score;
        }
        let mut order: Vec<u32> = kept.iter().map(|k| k.seq_id).collect();
        order.sort_by(|a, b| (info[b].text_match, *b).cmp(&(info[a].text_match, *a)));
        let keyword_rank: HashMap<u32, usize> = order.iter().enumerate().map(|(i, s)| (*s, i + 1)).collect();
        let dist = |s: &u32| {
            let d = info[s].vector_distance;
            if d == -1.0 { f32::INFINITY } else { d }
        };
        order.sort_by(|a, b| dist(a).total_cmp(&dist(b)));
        let semantic_rank: HashMap<u32, usize> = order.iter().enumerate().map(|(i, s)| (*s, i + 1)).collect();
        for kv in &mut kept {
            let Ok(mi) = usize::try_from(kv.match_score_index) else { continue };
            let fusion = (1.0 / keyword_rank[&kv.seq_id] as f64) * (1.0 - f64::from(alpha))
                + (1.0 / semantic_rank[&kv.seq_id] as f64) * f64::from(alpha);
            kv.scores[mi] = float_to_int64(fusion as f32);
        }
    }
    HybridResult { kept: kept.into_iter().map(|k| (k.seq_id, k)).collect(), info, ids }
}
