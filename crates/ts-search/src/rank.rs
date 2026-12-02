//! Sort scores and result order, as v31 `populate_sort_mapping` / `compute_sort_scores`
//! (src/index.cpp:7065, 5758) and `KV::is_greater` (include/topster.h:148).

use roaring::RoaringBitmap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use ts_index::Index;
use ts_index::columns::{BOUND_BLOCK, STR_RANK_NOT_FOUND, SortColumn};
use ts_query::params::TextMatchType;

#[derive(Debug, Clone)]
pub enum SortKind {
    TextMatch,
    SeqId,
    /// A numeric field's sort column (`sort_index`).
    Numeric(String),
    /// A string field (`str_sort_index` rank).
    Str(String),
    /// `_eval(...)`: one id set and score per expression; `sum` adds the scores of every matching expression.
    Eval {
        exprs: Vec<(RoaringBitmap, i64)>,
        sum: bool,
    },
    GroupFound,
    /// `_vector_distance`: the document's distance to the query vector.
    VectorDistance,
    /// `_rand(seed)`.
    Random(Arc<RandomSort>),
    /// `field(func: gauss|exp|linear|diff, origin: …, scale: …, offset: …, decay: …)`.
    Decay(Decay),
    /// `_vector_query(field:([…]))`: the document's distance to another vector (prepared for the field).
    VectorQuery {
        field: String,
        query: Vec<f32>,
        distance_threshold: f32,
    },
    /// `$Coll(field:order)`: a sort on the documents the result references (scored by the engine).
    Reference(Arc<dyn RefScore>),
    /// `_union_search_index`: the search's place in a union (v31 `union_query_order`).
    UnionSearchIndex(u32),
    /// `field(lat, lng[, exclude_radius|precision: …])` on a geopoint field: the distance in meters.
    Geo(GeoSort),
}

/// A geo sort (v31 `sort_by::geopoint`, `exclude_radius`, `geo_precision`).
#[derive(Debug, Clone, PartialEq)]
pub struct GeoSort {
    pub field: String,
    /// The reference point as v31 keeps it (packed to micro-degrees, `GeoPoint::pack_lat_lng`).
    pub point: (f64, f64),
    pub exclude_radius: i64,
    pub precision: i64,
}

impl GeoSort {
    /// v31 `Index::get_geo_distance`: the document's nearest point in meters, `INT32_MAX` without one.
    pub fn distance(&self, ix: &Index, seq_id: u32) -> i64 {
        let mut d = i64::from(i32::MAX);
        if let Some(c) = ix.geo.get(&self.field) {
            for p in c.get(seq_id) {
                d = d.min(ts_index::geo::distance_meters(ts_index::geo::unpack(*p), self.point));
            }
        }
        d
    }

    /// The distance the sort ranks by (index.cpp:5780): 0 within `exclude_radius`, rounded up to `precision`.
    pub fn ranked(&self, mut d: i64) -> i64 {
        if d < self.exclude_radius {
            d = 0;
        }
        if self.precision > 0 {
            d = d + self.precision - 1 - (d + self.precision - 1) % self.precision;
        }
        d
    }
}

/// The score of a reference sort for one result, before the order is applied (v31 `compute_sort_scores`,
/// the `is_reference_sort` branches). `ix` is the result's own collection index.
pub trait RefScore: Send + Sync + std::fmt::Debug {
    fn score(&self, ix: &Index, seq_id: u32) -> i64;
    /// An `_eval` sort, whose ascending order reverses the score instead of negating it.
    fn is_eval(&self) -> bool;
    /// A geo sort on the referenced documents: its field and the distance a hit reports
    /// (`geo_distance_meters`).
    fn geo_distance(&self, _ix: &Index, _seq_id: u32) -> Option<(String, i64)> {
        None
    }
    /// The inner sort's field name and v31 `sort_by_type_t` name, as v31 flattens a reference sort into the
    /// sorts of the referenced collection (the union compares them).
    fn name_and_type(&self) -> (String, &'static str);
}

/// v31 `sort_by::missing_values_t`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Missing {
    #[default]
    Normal,
    First,
    Last,
}

#[derive(Debug, Clone)]
pub struct SortSpec {
    pub kind: SortKind,
    pub asc: bool,
    pub missing: Missing,
    /// `_text_match(buckets: N)` / `_vector_distance(buckets: N)`; 0 when not given.
    pub buckets: usize,
    /// `_text_match(bucket_size: N)` / `_vector_distance(bucket_size: N)`; 0 when not given.
    pub bucket_size: usize,
}

impl SortSpec {
    pub fn new(kind: SortKind, asc: bool) -> Self {
        Self { kind, asc, missing: Missing::Normal, buckets: 0, bucket_size: 0 }
    }
}

/// v31 `sort_by::sort_by_params_t` of a decay sort.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecayFunc {
    Gauss,
    Exp,
    Linear,
    Diff,
}

/// A decay sort (v31 `Index::compute_decay_function_score`, index.cpp:9204). `failed` is set when a scored
/// document has no value: v31 then fails the search ("Error computing decay function score.").
#[derive(Debug, Clone)]
pub struct Decay {
    pub field: String,
    pub func: DecayFunc,
    pub origin: i64,
    pub scale: i64,
    pub offset: i64,
    pub decay: f32,
    pub failed: Arc<AtomicBool>,
}

impl Decay {
    /// The score v31 computes, with its C++ types: `float` logs, `double` variance, a `float` result.
    fn score(&self, val: i64) -> f32 {
        let d = (self.origin.wrapping_sub(val)).wrapping_abs().wrapping_sub(self.offset);
        let dpos = d.max(0) as f64;
        match self.func {
            DecayFunc::Gauss => {
                let variance = (self.scale as f64) * (self.scale as f64) / f64::from(2.0f32 * self.decay.ln());
                (dpos * dpos / (2.0 * variance)).exp() as f32
            }
            DecayFunc::Exp => {
                let variance = f64::from(self.decay.ln() / self.scale as f32);
                (variance * dpos).exp() as f32
            }
            DecayFunc::Linear => {
                let variance = self.scale as f64 / (1.0 - f64::from(self.decay));
                0f64.max((variance - dpos) / variance) as f32
            }
            DecayFunc::Diff => d as f32,
        }
    }
}

/// v31 `sort_random_t`: `std::mt19937` seeded once; `uniform_int_distribution<uint32_t>(0, UINT32_MAX)` gives
/// the engine's outputs as they are (libstdc++, a full-range distribution). A document takes the next output
/// the first time it is scored, in scoring order. Deviation: v31 draws again when a document is scored again
/// (a multi-pass text search) and its threads draw in any order; here a document keeps its first draw.
#[derive(Debug)]
pub struct RandomSort {
    state: Mutex<(Mt19937, crate::text::IdMap<u32>)>,
}

impl RandomSort {
    pub fn new(seed: u32) -> Self {
        Self { state: Mutex::new((Mt19937::new(seed), crate::text::IdMap::default())) }
    }

    pub fn draw(&self, seq_id: u32) -> u32 {
        // One lookup (the draws are by seq_id, a hash fit for small integer keys: SipHash was most of a wildcard
        // `_rand` over 217k documents).
        let st = &mut *self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (engine, drawn) = (&mut st.0, &mut st.1);
        *drawn.entry(seq_id).or_insert_with(|| engine.next_u32())
    }
}

/// `std::mt19937`.
#[derive(Debug, Clone)]
pub struct Mt19937 {
    mt: [u32; 624],
    index: usize,
}

impl Mt19937 {
    pub fn new(seed: u32) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = seed;
        for i in 1..624 {
            mt[i] = 1_812_433_253u32.wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_add(i as u32);
        }
        Self { mt, index: 624 }
    }

    pub fn next_u32(&mut self) -> u32 {
        if self.index >= 624 {
            for i in 0..624 {
                let y = (self.mt[i] & 0x8000_0000) | (self.mt[(i + 1) % 624] & 0x7fff_ffff);
                self.mt[i] = self.mt[(i + 397) % 624] ^ (y >> 1) ^ if y & 1 != 0 { 0x9908_b0df } else { 0 };
            }
            self.index = 0;
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }
}

/// One scored result (v31 `KV`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scored {
    pub scores: [i64; 3],
    pub seq_id: u32,
    /// Index of the text-match score in `scores`, or -1.
    pub match_score_index: i8,
}

impl Ord for Scored {
    /// v31 `KV::is_greater`: (`scores[0]`, `scores[1]`, `scores[2]`, key) compared as a tuple.
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (self.scores[0], self.scores[1], self.scores[2], self.seq_id).cmp(&(
            o.scores[0],
            o.scores[1],
            o.scores[2],
            o.seq_id,
        ))
    }
}

impl PartialOrd for Scored {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

/// v31 `reverse_eval_score`.
pub fn reverse_eval_score(s: i64) -> i64 {
    // `-score - 1` over 128 bits: the whole range reversed, INT64_MIN to INT64_MAX, nothing collapsed.
    !s
}

/// v31 `compute_sort_scores` for one document. `text_match` is the document's text score.
pub fn score(sorts: &[SortSpec], ix: &Index, seq_id: u32, text_match: i64) -> Scored {
    Sorter::new(sorts, ix).score_v(seq_id, text_match, 0.0)
}

/// `score` with the document's vector distance (v31 passes it for vector matches).
pub fn score_v(sorts: &[SortSpec], ix: &Index, seq_id: u32, text_match: i64, vector_distance: f32) -> Scored {
    Sorter::new(sorts, ix).score_v(seq_id, text_match, vector_distance)
}

/// `score` for the many documents of one search: each sort's column looked up once, not by name for every
/// document.
pub struct Sorter<'a> {
    sorts: &'a [SortSpec],
    ix: &'a Index,
    /// A numeric or decay sort's column.
    num: [Option<&'a ts_index::columns::SortColumn>; 3],
    /// A string sort's column.
    str: [Option<&'a ts_index::columns::StrSortColumn>; 3],
}

impl<'a> Sorter<'a> {
    pub fn new(sorts: &'a [SortSpec], ix: &'a Index) -> Self {
        let (mut num, mut str) = ([None; 3], [None; 3]);
        for (i, s) in sorts.iter().enumerate().take(3) {
            match &s.kind {
                SortKind::Numeric(f) => num[i] = ix.sort.get(f),
                SortKind::Decay(d) => num[i] = ix.sort.get(&d.field),
                SortKind::Str(f) => str[i] = ix.str_sort.get(f),
                _ => {}
            }
        }
        Self { sorts, ix, num, str }
    }

    pub fn score(&self, seq_id: u32, text_match: i64) -> Scored {
        self.score_v(seq_id, text_match, 0.0)
    }

    /// The first sort's column and whether it is ascending, when the order can be read off the column's block
    /// bounds: a numeric field whose missing values rank last (they score `i64::MIN` either way).
    pub fn first_column(&self) -> Option<(&'a SortColumn, bool)> {
        let s = self.sorts.first()?;
        match (&s.kind, self.num[0]) {
            (SortKind::Numeric(_), Some(col)) if s.missing != Missing::First => Some((col, s.asc)),
            _ => None,
        }
    }

    pub fn score_v(&self, seq_id: u32, text_match: i64, vector_distance: f32) -> Scored {
        let ix = self.ix;
        let mut scores = [0i64; 3];
        let mut match_score_index: i8 = -1;
        for (i, s) in self.sorts.iter().enumerate().take(3) {
            let mut v = match &s.kind {
                SortKind::TextMatch => {
                    match_score_index = i as i8;
                    text_match
                }
                SortKind::SeqId => i64::from(seq_id),
                SortKind::UnionSearchIndex(i) => i64::from(*i),
                SortKind::GroupFound => 0,
                SortKind::VectorDistance => ts_index::float_to_int64(vector_distance),
                SortKind::Str(_) => {
                    let mut r = self.str[i].map_or(STR_RANK_NOT_FOUND, |c| c.rank(seq_id));
                    if r == STR_RANK_NOT_FOUND
                        && ((s.asc && s.missing == Missing::First) || (!s.asc && s.missing == Missing::Last))
                    {
                        r = -r;
                    }
                    r
                }
                SortKind::Random(r) => i64::from(r.draw(seq_id)),
                SortKind::Reference(r) => r.score(ix, seq_id),
                SortKind::Decay(d) => match self.num[i].and_then(|m| m.get(seq_id)) {
                    Some(val) => ts_index::float_to_int64(d.score(val)),
                    None => {
                        d.failed.store(true, Ordering::Relaxed);
                        0
                    }
                },
                SortKind::VectorQuery { field, query, distance_threshold } => {
                    match ix.vectors.get(field).and_then(|vf| vf.distance(query, seq_id)) {
                        Some(d) => ts_index::float_to_int64(if d > *distance_threshold { f32::MAX } else { d }),
                        None => ts_index::float_to_int64(2.0),
                    }
                }
                SortKind::Eval { exprs, sum } => {
                    if *sum {
                        let total: i128 =
                            exprs.iter().filter(|(ids, _)| ids.contains(seq_id)).map(|(_, sc)| i128::from(*sc)).sum();
                        total.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
                    } else {
                        exprs.iter().find(|(ids, _)| ids.contains(seq_id)).map_or(0, |(_, sc)| *sc)
                    }
                }
                SortKind::Geo(g) => g.ranked(g.distance(ix, seq_id)),
                SortKind::Numeric(_) => {
                    let mut x = self.num[i].and_then(|m| m.get(seq_id)).unwrap_or(i64::MIN);
                    if x == i64::MIN && s.missing == Missing::First {
                        x = if s.asc { i64::MIN + 1 } else { i64::MAX };
                    }
                    x
                }
            };
            if s.asc {
                let eval = match &s.kind {
                    SortKind::Eval { .. } => true,
                    SortKind::Reference(r) => r.is_eval(),
                    _ => false,
                };
                v = if eval { reverse_eval_score(v) } else { v.wrapping_neg() };
            }
            scores[i] = v;
        }
        Scored { scores, seq_id, match_score_index }
    }
}

/// v31 `Collection::populate_text_match_info` (collection.cpp:5000): the packed text-match score unpacked,
/// per the layouts of `Index::compute_aggregated_score` (index.cpp:5439). `total_tokens` is the query's
/// include-token count.
///
/// Deviation: v31 reads a `sum_score` score with the `max_weight` layout, which splits the summed score
/// into `best_field_weight` (bits 51–58) and `best_field_score` (bits 3–50). The sum fills bits 3–58 and
/// has no field weight, so we report the whole sum as `best_field_score` and a weight of 0.
pub fn text_match_info(score: i64, match_type: TextMatchType, total_tokens: usize) -> serde_json::Value {
    let m = score as u64;
    let bits = |from: u32, n: u32| (m >> from) & ((1u64 << n) - 1);
    let tokens_matched = bits(59, 4);
    let dropped = (total_tokens as i64 - tokens_matched as i64).max(0);
    let (field_score, field_weight, typo_prefix) = match match_type {
        TextMatchType::MaxScore => (bits(11, 48), bits(3, 8), bits(35, 8)),
        TextMatchType::MaxWeight => (bits(3, 48), bits(51, 8), bits(27, 8)),
        TextMatchType::SumScore => (bits(3, 56), 0, bits(27, 8)),
    };
    serde_json::json!({
        "score": m.to_string(),
        "tokens_matched": tokens_matched,
        "fields_matched": bits(0, 3),
        "best_field_score": field_score.to_string(),
        "best_field_weight": field_weight,
        "num_tokens_dropped": dropped,
        "typo_prefix_score": 255 - typo_prefix,
    })
}

/// v31's bucketing of `_text_match(buckets|bucket_size)` / `_vector_distance(…)` (collection.cpp:3640):
/// among the first `min(250, n)` results, each block of `ceil(n / buckets)` (or `bucket_size`) results gets
/// the score `-block_start` at sort position `pos(result)`, the block order replaces that score's order
/// (a stable re-sort by the whole score tuple), and the original scores come back. Returns the new order of
/// `heads` (indexes), or None when nothing is bucketed.
pub fn bucket_order(
    heads: &[Scored],
    pos: impl Fn(&Scored) -> Option<usize>,
    buckets: usize,
    bucket_size: usize,
) -> Option<Vec<usize>> {
    const DEFAULT_TOPSTER_SIZE: usize = 250;
    let n = heads.len().min(DEFAULT_TOPSTER_SIZE);
    if !((buckets > 0 && n >= buckets) || (bucket_size > 0 && n >= bucket_size)) {
        return None;
    }
    let block_len = if buckets > 0 { n.div_ceil(buckets) } else { bucket_size };
    let mut keyed: Vec<(usize, Scored)> = heads.iter().copied().enumerate().collect();
    let mut i = 0;
    while i < n {
        let mut j = 0;
        while j < block_len && i + j < n {
            if let Some(p) = pos(&keyed[i + j].1) {
                keyed[i + j].1.scores[p] = -(i as i64);
            }
            j += 1;
        }
        i += j;
    }
    keyed[..n].sort_by_key(|k| std::cmp::Reverse(k.1));
    Some(keyed.into_iter().map(|(k, _)| k).collect())
}

/// The text-match score of a result (v31 `KV::text_match_score`), when the sort uses `_text_match`.
pub fn text_match_score(s: &Scored) -> Option<i64> {
    usize::try_from(s.match_score_index).ok().map(|i| s.scores[i])
}

/// The best `k` of `ids` by v31's order, best first. The order is total (the seq id breaks ties), so this is the
/// set a min-heap of `k` keeps; it is found by gathering candidates and cutting them back to the best `k` each
/// time `2k` are held (linear on the whole), with anything not better than the last cut's `k`-th skipped. (A heap
/// paid a pop and a push for nearly every document of a search whose later documents rank higher.)
pub fn top_k(ids: impl IntoIterator<Item = u32>, k: usize, mut scorer: impl FnMut(u32) -> Scored) -> Vec<Scored> {
    if k == 0 {
        return Vec::new();
    }
    let mut buf: Vec<Scored> = Vec::with_capacity(2 * k);
    let mut floor: Option<Scored> = None;
    for id in ids {
        offer(&mut buf, &mut floor, k, scorer(id));
    }
    keep_best(&mut buf, k);
    buf.sort_by(|a, b| b.cmp(a));
    buf
}

/// `top_k` of a set ranked first by a numeric column: its blocks of seq ids are read best bound first (the highest
/// value, the lowest when ascending), and the walk stops at the first block whose documents cannot rank above the
/// `k`-th kept. A newest-first search of millions of documents reads a few blocks. The result is `top_k`'s.
pub fn top_k_by_blocks(
    ids: &RoaringBitmap,
    k: usize,
    col: &SortColumn,
    asc: bool,
    mut scorer: impl FnMut(u32) -> Scored,
) -> Vec<Scored> {
    let Some(last) = ids.max() else { return Vec::new() };
    if k == 0 {
        return Vec::new();
    }
    let size = BOUND_BLOCK as u32;
    let span = |b: u32| b * size..=(b * size).saturating_add(size - 1);
    // The best first score a document of each block can have; one without a value scores i64::MIN.
    let mut blocks: Vec<(i64, u32)> = (0..=last / size)
        .filter(|b| ids.range_cardinality(span(*b)) > 0)
        .map(|b| {
            let best =
                col.block_bound(b as usize).map_or(i64::MIN, |(hi, lo)| if asc { lo.wrapping_neg() } else { hi });
            (best, b)
        })
        .collect();
    blocks.sort_unstable_by_key(|b| std::cmp::Reverse(b.0));
    let mut buf: Vec<Scored> = Vec::with_capacity(2 * k);
    let mut floor: Option<Scored> = None;
    for (best, b) in blocks {
        if floor.is_some_and(|f| best < f.scores[0]) {
            break;
        }
        for id in ids.range(span(b)) {
            offer(&mut buf, &mut floor, k, scorer(id));
        }
        // The `k`-th after each block, so the next block is weighed against the best floor yet.
        if buf.len() >= k {
            keep_best(&mut buf, k);
            floor = Some(buf[k - 1]);
        }
    }
    keep_best(&mut buf, k);
    buf.sort_by(|a, b| b.cmp(a));
    buf
}

/// Keeps `s` unless it is not better than the floor (the `k`-th of the last cut); cuts back to the best `k` each time
/// `2k` are held.
fn offer(buf: &mut Vec<Scored>, floor: &mut Option<Scored>, k: usize, s: Scored) {
    if floor.is_some_and(|f| s <= f) {
        return;
    }
    buf.push(s);
    if buf.len() >= 2 * k {
        keep_best(buf, k);
        *floor = Some(buf[k - 1]);
    }
}

/// The best `k` of `buf`, in no order.
fn keep_best(buf: &mut Vec<Scored>, k: usize) {
    if buf.len() > k {
        buf.select_nth_unstable_by(k - 1, |a, b| b.cmp(a));
        buf.truncate(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_values_go_last_both_ways() {
        let mut ix = Index::new();
        ix.sort.entry("n".into()).or_default().set(1, 10);
        ix.sort.entry("n".into()).or_default().set(2, 20);
        for asc in [false, true] {
            let sorts = vec![SortSpec::new(SortKind::Numeric("n".into()), asc)];
            let r = top_k([1u32, 2, 3], 3, |id| score(&sorts, &ix, id, 0));
            let order: Vec<u32> = r.iter().map(|s| s.seq_id).collect();
            assert_eq!(order, if asc { vec![1, 2, 3] } else { vec![2, 1, 3] });
        }
    }

    #[test]
    fn wildcard_text_match_info_like_v31() {
        // v31 golden search_service.program.wildcard: q=* sorted by _text_match, max_weight.
        let v = text_match_info(100, TextMatchType::MaxWeight, 1);
        assert_eq!(
            ts_json::to_string(&v),
            r#"{"best_field_score":"12","best_field_weight":0,"fields_matched":4,"num_tokens_dropped":1,"score":"100","tokens_matched":0,"typo_prefix_score":255}"#
        );
    }

    #[test]
    fn top_k_is_the_best_k_in_order() {
        // Scores that rise with the seq id (every document beats the current worst), fall, and repeat.
        let mut next = crate::xorshift(0x9e37_79b9_u64);
        let mut rnd = move || next(u64::MAX);
        let shapes: [&dyn Fn(u32, u64) -> i64; 3] =
            [&|id, _| i64::from(id), &|id, _| -i64::from(id), &|_, r| (r % 7) as i64];
        for shape in shapes {
            for (n, k) in [(0u32, 5), (3, 5), (1000, 1), (1000, 250), (5000, 37)] {
                let scored: Vec<Scored> = (0..n)
                    .map(|id| Scored {
                        scores: [shape(id, rnd()), (rnd() % 3) as i64, 0],
                        seq_id: id,
                        match_score_index: -1,
                    })
                    .collect();
                let got = top_k(0..n, k, |id| scored[id as usize]);
                let mut want = scored;
                want.sort_by(|a, b| b.cmp(a));
                want.truncate(k);
                assert_eq!(got, want, "n {n}, k {k}");
            }
        }
    }

    /// Read by blocks, a set ranks as `top_k` ranks it, whatever the direction, the gaps, the missing values and the
    /// ties: random columns over several blocks, with stale bounds left by removed and lowered values.
    #[test]
    fn top_k_by_blocks_is_top_k() {
        let mut r = Mt19937::new(7);
        for round in 0..60u32 {
            let mut ix = Index::new();
            let n = BOUND_BLOCK as u32 * (1 + r.next_u32() % 5) + r.next_u32() % 999;
            let mut col = SortColumn::default();
            for id in 0..n {
                // Ties (a few values) in some rounds, spread values in others; some documents without one.
                if !r.next_u32().is_multiple_of(10) {
                    let v = if round.is_multiple_of(2) {
                        i64::from(r.next_u32() % 7)
                    } else {
                        i64::from(r.next_u32()) - (1 << 31)
                    };
                    col.set(id, v);
                }
            }
            for _ in 0..n / 50 {
                let id = r.next_u32() % n;
                if r.next_u32().is_multiple_of(2) { col.remove(id) } else { col.set(id, -5) }
            }
            ix.sort.insert("x".into(), col);
            let ids: RoaringBitmap = (0..n).filter(|_| !r.next_u32().is_multiple_of(3)).collect();
            for asc in [false, true] {
                let mut second = SortSpec::new(SortKind::SeqId, false);
                second.asc = round.is_multiple_of(3);
                let sorts = vec![SortSpec::new(SortKind::Numeric("x".into()), asc), second];
                let sorter = Sorter::new(&sorts, &ix);
                let (col, col_asc) = sorter.first_column().expect("a numeric first sort");
                for k in [1, 10, 250, 5000] {
                    let want = top_k(ids.iter(), k, |id| sorter.score(id, 0));
                    let got = top_k_by_blocks(&ids, k, col, col_asc, |id| sorter.score(id, 0));
                    assert_eq!(got, want, "round {round} asc {asc} k {k}");
                }
            }
        }
    }

    #[test]
    fn ties_break_on_seq_id_desc() {
        let ix = Index::new();
        let sorts = vec![SortSpec::new(SortKind::Numeric("x".into()), false)];
        let r = top_k([5u32, 9, 7], 2, |id| score(&sorts, &ix, id, 0));
        assert_eq!(r.iter().map(|s| s.seq_id).collect::<Vec<_>>(), vec![9, 7]);
    }

    #[test]
    fn mt19937_like_std() {
        // std::mt19937(5): the order v31's `_rand(5)` gives its test documents 0..4 (asc: 1, 4, 0, 3, 2).
        let mut m = Mt19937::new(5);
        let v: Vec<u32> = (0..5).map(|_| m.next_u32()).collect();
        assert_eq!(v, vec![953453411, 236996814, 3739766767, 3570525885, 887852006]);
    }
}
