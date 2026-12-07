//! The postings of one text field in segments. A write fills the open segment (a term map that
//! changes in place) and ends by sealing it: a sealed segment never changes, except for the documents deleted from
//! it since (a bitmap, and for each term how many of its entries those are, so counts stay exact). The youngest
//! segments are merged while the last holds at least a quarter of the documents of the one before (each segment is
//! then over four times the next, so a field has few), and a segment a quarter of whose documents are deleted is
//! rewritten without them. A term is read through `Postings`: the parts of the segments that hold it, read as one
//! list, deleted entries left out.
//!
//! A document's entries for one field are all in one segment: writing it again first marks it deleted wherever it
//! was (`claim`).
//!
//! The terms are in one dictionary per field (`Dict`), each with an id that never changes; a
//! sealed segment keeps its lists by term id. A walk over the terms goes over that one dictionary, however many
//! segments there are.

use crate::persist;
use crate::postings::{Part, PostingList, Postings};
use roaring::RoaringBitmap;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Segments merge as in Lucene's log merge policy, on live documents: MERGE_FACTOR neighbours of one level (log4 of
/// their documents) become one segment of the next, so a document is written again about once per level it climbs.
/// Merging the newest segment into the one before at almost every write rewrote each document 3-8 times on an import.
pub(crate) const MERGE_FACTOR: usize = 4;

/// Once no level merge is due, the background merges a segment into the one before while it holds at least
/// 1/CONSOLIDATE_RATIO of its documents: a field ends up with one or two segments for its searches (with the levels
/// alone, 4-5 after a 100k import made text searches up to 30% slower), and a write never waits for it.
const CONSOLIDATE_RATIO: u64 = 4;

/// Segments within this much of a level's biggest one (in log4 units) belong to it.
const LEVEL_SPAN: f64 = 0.75;

/// Segments under this many live documents are all of the lowest level (a write of one document is a segment).
const MIN_MERGE_DOCS: u64 = 1000;

/// The neighbours to consolidate once no level merge is due, youngest first: a segment holding at least
/// 1/CONSOLIDATE_RATIO of the documents of the one before.
pub(crate) fn consolidation(live: &[u64]) -> Vec<std::ops::Range<usize>> {
    (1..live.len()).rev().filter(|&i| live[i] * CONSOLIDATE_RATIO >= live[i - 1]).map(|i| i - 1..i + 1).collect()
}

/// The merges segments of `live` documents (oldest first) call for, youngest first. From the oldest, the biggest
/// remaining segment's level and every segment up to the last within `LEVEL_SPAN` of it form a level (smaller ones
/// between them too); each run of MERGE_FACTOR neighbours in it is a merge.
pub(crate) fn merges(live: &[u64]) -> Vec<std::ops::Range<usize>> {
    let level = |n: u64| (n.max(MIN_MERGE_DOCS) as f64).log(MERGE_FACTOR as f64);
    let levels: Vec<f64> = live.iter().map(|&n| level(n)).collect();
    let floor = level(MIN_MERGE_DOCS);
    let mut out = Vec::new();
    let mut start = 0;
    while start < levels.len() {
        let max = levels[start..].iter().copied().fold(f64::MIN, f64::max);
        let bottom = if max <= floor { f64::MIN } else { (max - LEVEL_SPAN).max(floor) };
        let upto = (start..levels.len()).rev().find(|&i| levels[i] >= bottom).unwrap_or(start);
        let mut at = start;
        while at + MERGE_FACTOR <= upto + 1 {
            out.push(at..at + MERGE_FACTOR);
            at += MERGE_FACTOR;
        }
        start = upto + 1;
    }
    out.reverse();
    out
}

/// A segment is rewritten once 1/PURGE_RATIO of its documents are deleted.
const PURGE_RATIO: u64 = 4;

/// The dictionary's delta is folded into its main part once it holds 1/FOLD_RATIO as many terms (and at least
/// FOLD_MIN); so are the terms merges left behind.
const FOLD_RATIO: usize = 32;
#[cfg(not(test))]
const FOLD_MIN: usize = 4096;
#[cfg(test)]
const FOLD_MIN: usize = 8;

/// A write merges or rewrites segments of at most this many live documents in all; a bigger merge is left to the
/// background (`background_merge`), so a write never spends long merging.
#[cfg(not(test))]
pub const INLINE_LIMIT: u64 = 50_000;
/// Small in this crate's tests, so they go through background merges.
#[cfg(test)]
pub const INLINE_LIMIT: u64 = 200;

/// Set while a background merge has the segment: a write leaves it as it is (it may still mark documents deleted in
/// it; the merge carries those over when it is committed).
#[derive(Debug, Default)]
pub(crate) struct Busy(std::sync::atomic::AtomicBool);

impl Clone for Busy {
    fn clone(&self) -> Self {
        Busy::default()
    }
}

impl Busy {
    pub(crate) fn get(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire)
    }

    pub(crate) fn set(&self, v: bool) {
        self.0.store(v, std::sync::atomic::Ordering::Release);
    }
}

/// Terms whose deleted-entry counts share a chunk (copied as a whole when it changes while shared).
const DEAD_CHUNK: usize = 64;

/// The sorted terms of a sealed segment, in one buffer.
#[derive(Debug, Default, Clone)]
struct Terms {
    text: Box<str>,
    ends: Box<[u32]>,
    /// The bytes each term shares with the one before (at most `u8::MAX`): the terms under a prefix of `n` bytes run
    /// until the first that shares fewer than `n`, found without reading the terms (`run_end`).
    lcp: Box<[u8]>,
    /// Each distinct first two bytes of the terms (`head_key`, in order) and the index of the first term with them: the
    /// end of the run under a prefix of one or two bytes is a search of these, not of the terms. A typo walk skips the
    /// run under every short prefix it rejects (one per two-letter prefix of the dictionary, in each segment);
    /// galloping over the terms to each run's end was most of a walk that found nothing (v31's tree skips a subtree
    /// in one step).
    head_keys: Box<[u16]>,
    head_starts: Box<[u32]>,
}

/// The first two bytes of `t` as one number (a one-byte term's second byte is 0), in the terms' order.
fn head_key(t: &[u8]) -> u16 {
    (u16::from(t.first().copied().unwrap_or(0)) << 8) | u16::from(t.get(1).copied().unwrap_or(0))
}

impl Terms {
    fn len(&self) -> usize {
        self.ends.len()
    }

    fn get(&self, i: usize) -> &str {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.text[start..self.ends[i] as usize]
    }

    /// `get` as bytes (no char-boundary checks: the comparisons of a gallop need none).
    fn get_bytes(&self, i: usize) -> &[u8] {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.text.as_bytes()[start..self.ends[i] as usize]
    }

    fn find(&self, t: &str) -> Result<usize, usize> {
        let (mut lo, mut hi) = (0, self.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.get(mid).cmp(t) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return Ok(mid),
            }
        }
        Err(lo)
    }

    /// The first term >= `t`.
    fn lower_bound(&self, t: &str) -> usize {
        self.find(t).unwrap_or_else(|i| i)
    }

    /// The first term >= `t` at or after `from`.
    fn lower_bound_from(&self, from: usize, t: &[u8]) -> usize {
        self.gallop_while(from, |x| x < t)
    }

    /// The first term at or after `from` for which `before` is false, `before` holding for a run of terms from
    /// `from` and for none after it. Galloping from `from`: a walk's seeks mostly land a few terms ahead, so this
    /// tests a few neighbours instead of searching the whole dictionary.
    fn gallop_while(&self, from: usize, before: impl Fn(&[u8]) -> bool) -> usize {
        let n = self.len();
        let (mut lo, mut hi, mut probe, mut step) = (from, n, from, 1);
        while probe < n {
            if !before(self.get_bytes(probe)) {
                hi = probe;
                break;
            }
            lo = probe + 1;
            probe = lo + step;
            step *= 2;
        }
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if before(self.get_bytes(mid)) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// Past the run of terms under `prefix` that starts at `from` (`from` itself when its term is not under it).
    fn run_end(&self, from: usize, prefix: &[u8]) -> usize {
        let under = |t: &[u8]| t.len() >= prefix.len() && t.iter().zip(prefix).all(|(a, b)| a == b);
        if from >= self.len() || !under(self.get_bytes(from)) {
            return from;
        }
        // A prefix of one or two bytes: its run ends where the next head starts.
        if let 1..=2 = prefix.len() {
            let key = head_key(prefix);
            // The first head past every key under the prefix (a one-byte prefix covers its 256 second bytes).
            let past = if prefix.len() == 1 { (u32::from(key) | 0xFF) + 1 } else { u32::from(key) + 1 };
            let i = self.head_keys.partition_point(|&k| u32::from(k) < past);
            return self.head_starts.get(i).map_or(self.len(), |&s| s as usize);
        }
        // The run ends at the first term sharing fewer than the prefix's bytes with the one before: a scan of the
        // shared-prefix bytes, 32 at a time (compared all at once), for a short run. A longer one (or a prefix longer
        // than what `lcp` records) gallops over the terms instead, a few comparisons however long: a typo walk skips
        // the runs under the prefixes it rejects, many of them thousands of terms long, and scanning them was 40% of
        // the walk.
        const SCAN: usize = 64;
        const LANES: usize = 32;
        if u8::try_from(prefix.len()).is_ok() {
            let n = prefix.len() as u8;
            let window = &self.lcp[from + 1..self.len().min(from + 1 + SCAN)];
            let mut k = 0;
            while k + LANES <= window.len() && !window[k..k + LANES].iter().fold(false, |any, &l| any | (l < n)) {
                k += LANES;
            }
            if let Some(i) = window[k..].iter().position(|&l| l < n) {
                return from + 1 + k + i;
            }
            if from + 1 + window.len() == self.len() {
                return self.len();
            }
            return self.gallop_while(from + 1 + window.len(), under);
        }
        self.gallop_while(from + 1, under)
    }

    fn heap_bytes(&self) -> usize {
        self.text.len() + self.ends.len() * 4 + self.lcp.len() + self.head_keys.len() * 2 + self.head_starts.len() * 4
    }
}

#[derive(Default)]
struct TermsBuilder {
    text: String,
    ends: Vec<u32>,
    lcp: Vec<u8>,
}

impl TermsBuilder {
    fn push(&mut self, t: &str) {
        let prev_start = self.ends.len().checked_sub(2).map_or(0, |i| self.ends[i] as usize);
        let prev = &self.text.as_bytes()[if self.ends.is_empty() { self.text.len() } else { prev_start }..];
        let shared = prev.iter().zip(t.as_bytes()).take_while(|(a, b)| a == b).count();
        self.lcp.push(shared.min(usize::from(u8::MAX)) as u8);
        self.text.push_str(t);
        self.ends.push(self.text.len() as u32);
    }

    fn finish(self) -> Terms {
        let (mut head_keys, mut head_starts) = (Vec::new(), Vec::new());
        let mut start = 0usize;
        for (i, &end) in self.ends.iter().enumerate() {
            let key = head_key(&self.text.as_bytes()[start..end as usize]);
            if head_keys.last() != Some(&key) {
                head_keys.push(key);
                head_starts.push(i as u32);
            }
            start = end as usize;
        }
        Terms {
            text: self.text.into_boxed_str(),
            ends: self.ends.into_boxed_slice(),
            lcp: self.lcp.into_boxed_slice(),
            head_keys: head_keys.into_boxed_slice(),
            head_starts: head_starts.into_boxed_slice(),
        }
    }
}

/// A text field's dictionary: the terms of its sealed segments, each with an id that never
/// changes; the segments keep their lists by term id, not by word. A walk over the terms (typo and prefix matches)
/// goes over this one dictionary however many segments there are (each segment's own was walked before: 1.3–1.8× the
/// CPU of one segment for the walks that find few documents). `main` changes only at a fold, in the background; a
/// seal adds the terms new to it to `delta` (kept under 1/FOLD_RATIO of `main`). A term whose documents are all gone
/// stays until the next fold (walks pass it: its `postings` is None).
#[derive(Debug, Clone, Default)]
pub(crate) struct Dict {
    main: Arc<DictPart>,
    delta: Arc<DictPart>,
    next_id: u32,
    /// Term ids merges left out of their segments since the last fold (a fold drops those no segment holds).
    dropped: u64,
    /// Set while a fold is under way (one at a time; shared by every version of the field).
    folding: Arc<Busy>,
}

/// Sorted terms with their ids, and the snapshot file they were written to.
#[derive(Debug, Default)]
pub(crate) struct DictPart {
    terms: Terms,
    ids: Box<[u32]>,
    file: std::sync::OnceLock<Box<str>>,
}

impl DictPart {
    fn new(terms: Terms, ids: Vec<u32>) -> Self {
        DictPart { terms, ids: ids.into_boxed_slice(), file: std::sync::OnceLock::new() }
    }

    fn len(&self) -> usize {
        self.ids.len()
    }

    fn id(&self, t: &str) -> Option<u32> {
        self.terms.find(t).ok().map(|i| self.ids[i])
    }

    fn heap_bytes(&self) -> usize {
        self.terms.heap_bytes() + self.ids.len() * 4
    }

    /// The part of `entries` (in term order).
    fn of<'t>(entries: impl IntoIterator<Item = (&'t str, u32)>) -> Self {
        let mut b = TermsBuilder::default();
        let mut ids = Vec::new();
        for (t, id) in entries {
            b.push(t);
            ids.push(id);
        }
        DictPart::new(b.finish(), ids)
    }

    fn entries(&self) -> impl Iterator<Item = (&str, u32)> + '_ {
        (0..self.len()).map(|i| (self.terms.get(i), self.ids[i]))
    }
}

/// Two term-ordered entry lists as one, in term order (their terms are distinct).
fn merge_entries<'t>(
    a: impl Iterator<Item = (&'t str, u32)>,
    b: impl Iterator<Item = (&'t str, u32)>,
) -> impl Iterator<Item = (&'t str, u32)> {
    let (mut a, mut b) = (a.peekable(), b.peekable());
    std::iter::from_fn(move || match (a.peek(), b.peek()) {
        (Some(x), Some(y)) => {
            if x.0 < y.0 {
                a.next()
            } else {
                b.next()
            }
        }
        (Some(_), None) => a.next(),
        (None, _) => b.next(),
    })
}

impl Dict {
    fn id(&self, t: &str) -> Option<u32> {
        self.main.id(t).or_else(|| self.delta.id(t))
    }

    fn len(&self) -> usize {
        self.main.len() + self.delta.len()
    }

    /// `words` (in order, none in the dictionary) added to `delta` with new ids, in their order; answers the first.
    fn add(&mut self, words: &[&str]) -> u32 {
        let first = self.next_id;
        let new = words.iter().enumerate().map(|(k, w)| (*w, first + k as u32));
        self.delta = Arc::new(DictPart::of(merge_entries(self.delta.entries(), new)));
        self.next_id = first + words.len() as u32;
        first
    }

    fn fold_due(&self) -> bool {
        !self.folding.get()
            && ((self.delta.len() >= FOLD_MIN && self.delta.len() * FOLD_RATIO >= self.main.len())
                || (self.dropped as usize >= FOLD_MIN && self.dropped as usize * FOLD_RATIO >= self.len()))
    }

    fn heap_bytes(&self) -> usize {
        self.main.heap_bytes() + self.delta.heap_bytes()
    }
}

/// A sealed segment's postings.
#[derive(Debug, Default, Clone)]
pub struct SegData {
    /// The ids of the terms it holds (`Dict`); its lists in the same order.
    ids: RoaringBitmap,
    lists: Box<[PostingList]>,
    /// The documents it was sealed with.
    docs: RoaringBitmap,
    /// Bytes of its blocks' shared heap buffer (`PostingList::pack`; 0 when they are elsewhere, such as mapped).
    packed: usize,
    busy: Busy,
    /// Its file (`SegFiles`), once a snapshot wrote it.
    file: Option<Box<str>>,
}

impl SegData {
    /// The index of the list of term `id`, if the segment holds it.
    fn find(&self, id: u32) -> Option<usize> {
        self.ids.contains(id).then(|| self.ids.rank(id) as usize - 1)
    }

    /// The term id of list `i`.
    fn id_at(&self, i: usize) -> u32 {
        self.ids.select(i as u32).expect("a list's term id")
    }

    fn heap_bytes(&self) -> usize {
        self.ids.serialized_size()
            + self.lists.len() * std::mem::size_of::<PostingList>()
            + self.lists.iter().map(PostingList::heap_bytes).sum::<usize>()
            + self.packed
            + self.docs.serialized_size()
    }
}

/// The documents deleted from a sealed segment, and per term how many of its entries are theirs.
#[derive(Debug, Default, Clone)]
pub struct Deletes {
    ids: RoaringBitmap,
    dead: Vec<Option<Arc<[u32; DEAD_CHUNK]>>>,
}

impl Deletes {
    fn dead(&self, term: usize) -> u32 {
        self.dead.get(term / DEAD_CHUNK).and_then(Option::as_ref).map_or(0, |c| c[term % DEAD_CHUNK])
    }

    fn add_dead(&mut self, term: usize) {
        self.add_dead_n(term, 1);
    }

    fn add_dead_n(&mut self, term: usize, n: u32) {
        let ci = term / DEAD_CHUNK;
        if self.dead.len() <= ci {
            self.dead.resize(ci + 1, None);
        }
        let chunk = self.dead[ci].get_or_insert_with(|| Arc::new([0; DEAD_CHUNK]));
        Arc::make_mut(chunk)[term % DEAD_CHUNK] += n;
    }

    /// (term, count) of the terms with deleted entries.
    fn dead_terms(&self) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.dead.iter().enumerate().filter_map(|(ci, c)| c.as_ref().map(|c| (ci, c))).flat_map(|(ci, c)| {
            c.iter().enumerate().filter(|(_, n)| **n > 0).map(move |(i, n)| (ci * DEAD_CHUNK + i, *n))
        })
    }

    fn heap_bytes(&self) -> usize {
        self.ids.serialized_size() + self.dead.capacity() * 8 + self.dead.iter().flatten().count() * DEAD_CHUNK * 4
    }
}

#[derive(Debug, Clone)]
struct Seg {
    data: Arc<SegData>,
    dels: Arc<Deletes>,
}

impl Seg {
    /// A segment of the `n` lists of `entries` (by ascending term id) holding `docs`.
    fn sealed(entries: impl IntoIterator<Item = (u32, PostingList)>, n: usize, docs: RoaringBitmap) -> Self {
        let mut ids = Vec::with_capacity(n);
        let mut lists = Vec::with_capacity(n);
        for (id, l) in entries {
            ids.push(id);
            lists.push(l);
        }
        let packed = PostingList::pack(&mut lists);
        Seg {
            data: Arc::new(SegData {
                ids: RoaringBitmap::from_sorted_iter(ids).expect("term ids in ascending order"),
                lists: lists.into(),
                docs,
                packed,
                busy: Busy::default(),
                file: None,
            }),
            dels: Arc::default(),
        }
    }

    fn live_docs(&self) -> u64 {
        self.data.docs.len() - self.dels.ids.len()
    }

    /// Whether `id` has live entries here.
    fn holds(&self, id: u32) -> bool {
        self.data.docs.contains(id) && !self.dels.ids.contains(id)
    }

    fn part(&self, i: usize) -> Part<'_> {
        Part {
            list: &self.data.lists[i],
            deleted: (!self.dels.ids.is_empty()).then_some(&self.dels.ids),
            dead: self.dels.dead(i),
        }
    }
}

/// Postings of one text field: term → the documents holding it with their offsets. Terms are walked in order for
/// prefix and typo matches (`walk`).
#[derive(Debug, Default, Clone)]
pub struct TextField {
    /// The sealed segments' terms, with their ids.
    dict: Dict,
    open: BTreeMap<Box<str>, PostingList>,
    /// The documents written to the open segment.
    open_docs: RoaringBitmap,
    /// Sealed segments, oldest first.
    segs: Vec<Seg>,
}

impl TextField {
    /// The field holding `terms` (in term order) for `docs`, sealed: what `seal` makes of an open segment holding
    /// them (a bulk load, `BulkLoad`). The dictionary's ids follow the terms' order.
    pub(crate) fn sealed(terms: Vec<(Box<str>, PostingList)>, docs: RoaringBitmap) -> Self {
        let mut tf = TextField::default();
        if !terms.is_empty() {
            let n = terms.len();
            // Each term's word goes into the dictionary as its entry is taken apart (copying them all first held every
            // word twice for the load: +3 MB on a 10k-document rebuild).
            let mut words = TermsBuilder::default();
            let mut lists = Vec::with_capacity(n);
            for (t, l) in terms {
                words.push(&t);
                lists.push(l);
            }
            tf.dict.main = Arc::new(DictPart::new(words.finish(), (0..n as u32).collect()));
            tf.dict.next_id = n as u32;
            tf.segs.push(Seg::sealed(lists.into_iter().enumerate().map(|(i, l)| (i as u32, l)), n, docs));
        }
        tf
    }

    /// The postings of `term`; None when no live document holds it.
    pub fn get(&self, term: &str) -> Option<Postings<'_>> {
        let mut parts = Vec::new();
        if let Some(id) = self.dict.id(term) {
            for s in &self.segs {
                if let Some(i) = s.data.find(id) {
                    parts.push(s.part(i));
                }
            }
        }
        if let Some(l) = self.open.get(term) {
            parts.push(Part { list: l, deleted: None, dead: 0 });
        }
        Postings::from_parts(parts)
    }

    pub fn contains_term(&self, term: &str) -> bool {
        self.open.contains_key(term)
            || self
                .dict
                .id(term)
                .is_some_and(|id| self.segs.iter().any(|s| s.data.find(id).is_some_and(|i| s.part(i).has_live())))
    }

    /// The terms in order, from the first >= `from` (a term with no live document may come up: its `postings` is
    /// None).
    pub fn walk(&self, from: &str) -> TermWalk<'_> {
        TermWalk::new(self, from)
    }

    /// Every term with live documents and its postings, in term order.
    pub fn iter(&self) -> TermIter<'_> {
        TermIter(self.walk(""))
    }

    /// The terms >= `from` with live documents, with their postings, in term order.
    pub fn range_from(&self, from: &str) -> TermIter<'_> {
        TermIter(self.walk(from))
    }

    /// The number of terms with live documents.
    pub fn num_terms(&self) -> usize {
        self.iter().count()
    }

    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }

    /// Sealed segments read from their files (`SegFiles`).
    pub fn segments_in_files(&self) -> usize {
        self.segs.iter().filter(|s| s.data.file.is_some()).count()
    }

    pub fn num_segments(&self) -> usize {
        self.segs.len() + usize::from(!self.open.is_empty())
    }

    /// The terms a walk over the whole field steps on (the dictionary's and the open segment's), at no cost.
    pub fn term_slots(&self) -> usize {
        self.dict.len() + self.open.len()
    }

    /// `term_slots` of the terms in [from, to) (`to` None: to the end), from the dictionary's bounds: the size of a
    /// walk over that range, at the cost of a few binary searches.
    pub fn term_slots_between(&self, from: &str, to: Option<&str>) -> usize {
        use std::ops::Bound::{Excluded, Included, Unbounded};
        let part = |p: &DictPart| {
            let end = to.map_or(p.len(), |t| p.terms.lower_bound(t));
            end.saturating_sub(p.terms.lower_bound(from))
        };
        let open = match to {
            Some(t) => self.open.range::<str, _>((Included(from), Excluded(t))).count(),
            None => self.open.range::<str, _>((Included(from), Unbounded)).count(),
        };
        part(&self.dict.main) + part(&self.dict.delta) + open
    }

    /// Makes the open segment the place of `id`'s entries (before they are written): a document written again
    /// without its old value removed first loses its old entries (every one: which terms they are is not known, so
    /// its segment's lists are searched).
    pub fn claim(&mut self, id: u32) {
        self.open_docs.insert(id);
        if let Some(si) = self.segs.iter().position(|s| s.holds(id)) {
            let s = &self.segs[si];
            let terms: Vec<usize> = (0..s.data.lists.len()).filter(|&i| s.data.lists[i].contains(id)).collect();
            self.mark_deleted(si, id, terms);
        }
    }

    /// Adds `id` with `offsets` under `term`, or replaces its offsets (after `claim(id)`).
    pub fn upsert(&mut self, term: String, id: u32, offsets: &[u32]) {
        match self.open.get_mut(term.as_str()) {
            Some(l) => l.upsert(id, offsets),
            None => {
                let mut l = PostingList::default();
                l.upsert(id, offsets);
                self.open.insert(term.into_boxed_str(), l);
            }
        }
    }

    /// Removes the document `id`'s entries under `tokens` (the terms of its old value). In a sealed segment the
    /// document is marked deleted, which drops every entry it has there: its whole value, since a value's terms are
    /// written together.
    pub fn remove_doc<S: AsRef<str>>(&mut self, id: u32, tokens: &[S]) {
        self.remove_docs(&[(id, tokens)]);
    }

    /// `remove_doc` of several documents (distinct ids) at once. A token repeats at each place its word is in a
    /// value, and the documents of a delete share most of their words: each term is looked up once in the dictionary
    /// and once per segment. `tokens` are the terms each document was indexed under (its stored value tokenized
    /// again: a change of what gets indexed bumps the snapshot format, which rebuilds the index), so each counts one
    /// deleted entry without its list being searched (checking each one's list was most of a day's delete on a big
    /// index); `Part::has_live` keeps a too-high count from hiding a live document.
    pub fn remove_docs<S: AsRef<str>>(&mut self, docs: &[(u32, &[S])]) {
        // Each term with the documents that name it (a document's tokens come together, so a repeat is the last one).
        let mut by_term: rustc_hash::FxHashMap<&str, Vec<u32>> = rustc_hash::FxHashMap::default();
        for (id, tokens) in docs {
            for t in *tokens {
                let ids = by_term.entry(t.as_ref()).or_default();
                if ids.last() != Some(id) {
                    ids.push(*id);
                }
            }
        }
        if !self.open.is_empty() {
            for (t, ids) in &by_term {
                if let Some(l) = self.open.get_mut(*t) {
                    for &id in ids {
                        l.remove(id);
                    }
                    if l.is_empty() {
                        self.open.remove(*t);
                    }
                }
            }
        }
        // The sealed segment each document has live entries in, by id.
        let mut seg_of: Vec<(u32, usize)> = Vec::with_capacity(docs.len());
        for &(id, _) in docs {
            self.open_docs.remove(id);
            if let Some(si) = self.segs.iter().position(|s| s.holds(id)) {
                seg_of.push((id, si));
            }
        }
        if seg_of.is_empty() {
            return;
        }
        seg_of.sort_unstable();
        // (segment, list, entries) for the deleted-entry counts.
        let mut dead: Vec<(usize, usize, u32)> = Vec::new();
        let mut per_seg = vec![0u32; self.segs.len()];
        for (t, ids) in &by_term {
            let Some(tid) = self.dict.id(t) else { continue };
            for id in ids {
                if let Ok(k) = seg_of.binary_search_by_key(id, |e| e.0) {
                    per_seg[seg_of[k].1] += 1;
                }
            }
            for (si, n) in per_seg.iter_mut().enumerate().filter(|(_, n)| **n > 0) {
                if let Some(i) = self.segs[si].data.find(tid) {
                    dead.push((si, i, *n));
                }
                *n = 0;
            }
        }
        let mut touched: Vec<usize> = seg_of.iter().map(|e| e.1).collect();
        touched.sort_unstable();
        touched.dedup();
        for &si in &touched {
            let dels = Arc::make_mut(&mut self.segs[si].dels);
            dels.ids.extend(seg_of.iter().filter(|e| e.1 == si).map(|e| e.0));
        }
        for (si, i, n) in dead {
            Arc::make_mut(&mut self.segs[si].dels).add_dead_n(i, n);
        }
        // From the last, so a segment taken out leaves the others' places as they were.
        for &si in touched.iter().rev() {
            self.purge_if_due(si);
        }
    }

    fn mark_deleted(&mut self, si: usize, id: u32, terms: Vec<usize>) {
        let dels = Arc::make_mut(&mut self.segs[si].dels);
        dels.ids.insert(id);
        for i in terms {
            dels.add_dead(i);
        }
        self.purge_if_due(si);
    }

    /// Rewrites segment `si` without its deleted documents once enough of them are, when it is small enough to do
    /// here.
    fn purge_if_due(&mut self, si: usize) {
        let s = &self.segs[si];
        if s.dels.ids.len() * PURGE_RATIO >= s.data.docs.len() && s.live_docs() <= INLINE_LIMIT && !s.data.busy.get() {
            let s = self.segs.remove(si);
            let before = s.data.ids.len();
            let m = merge(vec![s]);
            self.dict.dropped += before - m.as_ref().map_or(0, |m| m.data.ids.len());
            if let Some(m) = m {
                self.segs.insert(si, m);
            }
        }
    }

    /// Seals the open segment (the end of a write) and merges the youngest segments. Its terms new to the dictionary
    /// get ids there (in its delta).
    pub fn seal(&mut self) {
        let docs = std::mem::take(&mut self.open_docs);
        if self.open.is_empty() {
            return;
        }
        let open = std::mem::take(&mut self.open);
        let n = open.len();
        let mut entries: Vec<(u32, PostingList)> = Vec::with_capacity(n);
        let mut new: Vec<(Box<str>, PostingList)> = Vec::new();
        for (t, l) in open {
            match self.dict.id(&t) {
                Some(id) => entries.push((id, l)),
                None => new.push((t, l)),
            }
        }
        self.seal_entries(entries, new, n, docs);
    }

    /// Nothing written since the last seal.
    pub fn open_is_empty(&self) -> bool {
        self.open.is_empty()
    }

    /// `upsert_list` of each term then `seal`, for a field whose open segment is empty (a write's batch): the
    /// postings go straight into the new segment, without the sorted open map in between. The segment and the
    /// dictionary come out as `seal` makes them: new terms get their ids in term order.
    pub fn seal_lists(&mut self, terms: impl IntoIterator<Item = (String, PostingList)>) {
        debug_assert!(self.open.is_empty());
        let docs = std::mem::take(&mut self.open_docs);
        let mut entries: Vec<(u32, PostingList)> = Vec::new();
        let mut new: Vec<(Box<str>, PostingList)> = Vec::new();
        for (t, l) in terms {
            match self.dict.id(&t) {
                Some(id) => entries.push((id, l)),
                None => new.push((t.into_boxed_str(), l)),
            }
        }
        let n = entries.len() + new.len();
        if n == 0 {
            return;
        }
        new.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        self.seal_entries(entries, new, n, docs);
    }

    /// The postings `list` of `term` into the open segment (each of its documents upserted).
    pub fn upsert_list(&mut self, term: String, list: PostingList) {
        match self.open.get_mut(term.as_str()) {
            Some(l) => list.for_each(|id, offs| l.upsert(id, offs)),
            None => {
                self.open.insert(term.into_boxed_str(), list);
            }
        }
    }

    /// The end of `seal`: `new` (in term order) get dictionary ids, the segment of `n` terms over `docs` is pushed
    /// and the youngest segments merged.
    fn seal_entries(
        &mut self,
        mut entries: Vec<(u32, PostingList)>,
        new: Vec<(Box<str>, PostingList)>,
        n: usize,
        docs: RoaringBitmap,
    ) {
        if !new.is_empty() {
            let words: Vec<&str> = new.iter().map(|(t, _)| &**t).collect();
            let first = self.dict.add(&words);
            entries.extend(new.into_iter().enumerate().map(|(k, (_, l))| (first + k as u32, l)));
        }
        entries.sort_unstable_by_key(|e| e.0);
        self.segs.push(Seg::sealed(entries, n, docs));
        // The merges the policy calls for that stay small are made here, youngest first (bigger ones go to the
        // background).
        loop {
            let live: Vec<u64> = self.segs.iter().map(Seg::live_docs).collect();
            let Some(r) = merges(&live).into_iter().find(|r| {
                self.segs[r.clone()].iter().all(|s| !s.data.busy.get())
                    && live[r.clone()].iter().sum::<u64>() <= INLINE_LIMIT
            }) else {
                break;
            };
            let inputs: Vec<Seg> = self.segs.drain(r.clone()).collect();
            let before = inputs.iter().fold(RoaringBitmap::new(), |acc, s| acc | &s.data.ids).len();
            let m = merge(inputs);
            self.dict.dropped += before - m.as_ref().map_or(0, |m| m.data.ids.len());
            if let Some(m) = m {
                self.segs.insert(r.start, m);
            }
        }
    }

    /// Work too big for a write (`INLINE_LIMIT`), for the background: the dictionary's fold when due, else a segment
    /// a quarter of whose documents are deleted, to rewrite, else the youngest merge the policy calls for (`merges`),
    /// else the youngest two neighbours to consolidate (`CONSOLIDATE_RATIO`). Its
    /// segments (or the dictionary) are marked busy until it is committed or released.
    pub fn background_merge(&self) -> Option<TextMerge> {
        if self.dict.fold_due() {
            self.dict.folding.set(true);
            let live = self.segs.iter().fold(RoaringBitmap::new(), |acc, s| acc | &s.data.ids);
            return Some(TextMerge(MergeKind::Fold {
                main: self.dict.main.clone(),
                delta: self.dict.delta.clone(),
                next_id: self.dict.next_id,
                live,
                folding: self.dict.folding.clone(),
            }));
        }
        let take = |inputs: Vec<Seg>| {
            for s in &inputs {
                s.data.busy.set(true);
            }
            Some(TextMerge(MergeKind::Segs(inputs)))
        };
        if let Some(s) =
            self.segs.iter().find(|s| !s.data.busy.get() && s.dels.ids.len() * PURGE_RATIO >= s.data.docs.len())
        {
            return take(vec![s.clone()]);
        }
        let live: Vec<u64> = self.segs.iter().map(Seg::live_docs).collect();
        let free = |r: &std::ops::Range<usize>| self.segs[r.clone()].iter().all(|s| !s.data.busy.get());
        let r = merges(&live).into_iter().find(free).or_else(|| consolidation(&live).into_iter().find(free))?;
        take(self.segs[r].to_vec())
    }

    /// Puts a background merge's result in place of its inputs, with the documents deleted from them since it was
    /// planned marked deleted in it (and their per-term counts); or a fold's new dictionary, with the terms added
    /// since and those it dropped that a segment holds again kept in the delta. False when its inputs are gone (the
    /// field was dropped and made again meanwhile).
    pub fn commit_merge(&mut self, m: &TextMerge, out: TextMerged) -> bool {
        match (&m.0, out.0) {
            (MergeKind::Segs(inputs), MergedKind::Segs(out)) => self.commit_segments(m, inputs, out),
            (MergeKind::Fold { main, next_id, folding, .. }, MergedKind::Fold { main: folded, dropped }) => {
                folding.set(false);
                if !Arc::ptr_eq(&self.dict.main, main) {
                    return false;
                }
                // The dictionary's delta now: the terms added since the plan (ids from its `next_id` on), and those
                // the fold dropped (no segment held them then) that a segment holds again.
                let live = self.segs.iter().fold(RoaringBitmap::new(), |acc, s| acc | &s.data.ids);
                let mut back: Vec<(&str, u32)> =
                    dropped.iter().filter(|(_, id)| live.contains(*id)).map(|(t, id)| (&**t, *id)).collect();
                back.sort_unstable();
                let since = self.dict.delta.entries().filter(|(_, id)| *id >= *next_id);
                let delta = DictPart::of(merge_entries(since, back.into_iter()));
                self.dict.main = folded;
                self.dict.delta = Arc::new(delta);
                self.dict.dropped = 0;
                true
            }
            _ => {
                m.release();
                false
            }
        }
    }

    fn commit_segments(&mut self, m: &TextMerge, inputs: &[Seg], out: Option<Seg>) -> bool {
        let pos: Option<Vec<usize>> =
            inputs.iter().map(|inp| self.segs.iter().position(|s| Arc::ptr_eq(&s.data, &inp.data))).collect();
        let Some(pos) = pos.filter(|p| p.windows(2).all(|w| w[1] == w[0] + 1)) else {
            m.release();
            return false;
        };
        let mut out = out;
        if let Some(o) = &mut out {
            let mut dels = Deletes::default();
            for (inp, &j) in inputs.iter().zip(&pos) {
                let now = &self.segs[j].dels;
                let since = &now.ids - &inp.dels.ids;
                if since.is_empty() {
                    continue;
                }
                dels.ids |= since;
                for (t, c) in now.dead_terms() {
                    let before = inp.dels.dead(t);
                    if c > before
                        && let Some(k) = o.data.find(inp.data.id_at(t))
                    {
                        dels.add_dead_n(k, c - before);
                    }
                }
            }
            dels.ids &= &o.data.docs;
            if !dels.ids.is_empty() {
                o.dels = Arc::new(dels);
            }
        }
        let before = inputs.iter().fold(RoaringBitmap::new(), |acc, s| acc | &s.data.ids).len();
        self.dict.dropped += before - out.as_ref().map_or(0, |o| o.data.ids.len());
        self.segs.splice(pos[0]..=pos[pos.len() - 1], out);
        true
    }

    /// Releases the open segment's spare capacity.
    pub fn shrink_to_fit(&mut self) {
        for l in self.open.values_mut() {
            l.shrink_to_fit();
        }
    }

    /// Heap bytes held.
    pub fn heap_bytes(&self) -> usize {
        let open: usize =
            self.open.iter().map(|(t, l)| t.len() + std::mem::size_of::<PostingList>() + 16 + l.heap_bytes()).sum();
        let segs: usize = self.segs.iter().map(|s| s.data.heap_bytes() + s.dels.heap_bytes()).sum();
        open + self.open_docs.serialized_size() + segs + self.dict.heap_bytes()
    }

    /// Heap bytes of the sealed segments not in a file yet (a merge's output until the next snapshot writes it and
    /// maps it).
    pub fn unfiled_bytes(&self) -> usize {
        self.segs.iter().filter(|s| s.data.file.is_none()).map(|s| s.data.heap_bytes()).sum()
    }

    /// Writes the field as it is: its dictionary (the main part as a reference to its file with `files`, written
    /// there first when it is not in one yet, else inline; the delta inline), then each sealed segment as a
    /// reference to its file with `files` (written there first when it is not in one yet), else inline, with its
    /// deletes; then the open segment, with its terms.
    pub fn save(
        &self,
        w: &mut dyn std::io::Write,
        field: &str,
        mut files: Option<&mut SegFiles>,
    ) -> std::io::Result<()> {
        use persist::*;
        match files.as_deref_mut() {
            Some(f) => {
                put_u8(w, 1)?;
                let name = match self.dict.main.file.get() {
                    Some(name) => name.to_string(),
                    None => f.write_dict(&self.dict.main)?,
                };
                f.referenced.insert(name.clone());
                put_str(w, &name)?;
            }
            None => {
                put_u8(w, 0)?;
                put_dict(w, &self.dict.main)?;
            }
        }
        put_dict(w, &self.dict.delta)?;
        put_u32(w, self.dict.next_id)?;
        put_u64(w, self.dict.dropped)?;
        put_u32(w, self.segs.len() as u32)?;
        for s in &self.segs {
            match files.as_deref_mut() {
                Some(f) => {
                    put_u8(w, 1)?;
                    let name = match &s.data.file {
                        Some(name) => name.to_string(),
                        None => f.write(field, &s.data)?,
                    };
                    f.referenced.insert(name.clone());
                    put_str(w, &name)?;
                }
                None => {
                    put_u8(w, 0)?;
                    put_body(w, &s.data)?;
                }
            }
            put_deletes(w, &s.dels)?;
        }
        put_bitmap(w, &self.open_docs)?;
        put_u32(w, self.open.len() as u32)?;
        for (t, l) in &self.open {
            put_str(w, t)?;
            l.save(w)?;
        }
        Ok(())
    }

    /// A field written by `save`; segment and dictionary files are read from `dir`. Posting blocks read from a mapped
    /// snapshot or segment file stay in the mapping.
    pub fn load(r: &mut persist::Source<'_>, dir: Option<&std::path::Path>) -> std::io::Result<Self> {
        Self::load_with(r, dir, None)
    }

    /// `load`, taking the segment files `pre` read already.
    pub fn load_with(
        r: &mut persist::Source<'_>,
        dir: Option<&std::path::Path>,
        pre: Option<&crate::Prefetched>,
    ) -> std::io::Result<Self> {
        use persist::*;
        let file_name = |r: &mut Source<'_>| -> std::io::Result<String> {
            let name = get_str(r)?;
            if name.contains('/') || name.starts_with('.') {
                return Err(bad("segment file name"));
            }
            Ok(name)
        };
        let mut tf = TextField::default();
        let main = match get_u8(r)? {
            0 => get_dict(r)?,
            1 => {
                let name = file_name(r)?;
                let dir = dir.ok_or_else(|| bad("a dictionary file without a segment dir"))?;
                match pre.and_then(|p| p.take_dict(&name)) {
                    Some(part) => part,
                    None => read_dict(&dir.join(&name), name)?,
                }
            }
            k => return Err(bad(format!("dictionary kind {k}"))),
        };
        tf.dict.main = Arc::new(main);
        tf.dict.delta = Arc::new(get_dict(r)?);
        tf.dict.next_id = get_u32(r)?;
        tf.dict.dropped = get_u64(r)?;
        for _ in 0..get_u32(r)? {
            let data = match get_u8(r)? {
                0 => get_body(r, None)?,
                1 => {
                    let name = file_name(r)?;
                    let dir = dir.ok_or_else(|| bad("a segment file without a segment dir"))?;
                    match pre.and_then(|p| p.take_text(&name)) {
                        Some(data) => data,
                        None => read_segment(&dir.join(&name), name)?,
                    }
                }
                k => return Err(bad(format!("segment kind {k}"))),
            };
            let dels = get_deletes(r)?;
            if !dels.ids.is_subset(&data.docs) {
                return Err(bad("segment deletes outside its documents"));
            }
            if data.ids.max().is_some_and(|m| m >= tf.dict.next_id) {
                return Err(bad("segment term ids past the dictionary's"));
            }
            tf.segs.push(Seg { data: Arc::new(data), dels: Arc::new(dels) });
        }
        tf.open_docs = get_bitmap(r)?;
        let mut prev: Option<String> = None;
        for _ in 0..get_u32(r)? {
            let t = get_str(r)?;
            if prev.as_ref().is_some_and(|p| *p >= t) {
                return Err(bad("open segment terms out of order"));
            }
            tf.open.insert(t.clone().into_boxed_str(), PostingList::load(r)?);
            prev = Some(t);
        }
        Ok(tf)
    }

    /// Puts `new` (the same segment, read from its file) in place of `old`, keeping its deletes; a segment a
    /// background merge has is left (the merge replaces it).
    pub fn adopt(&mut self, old: &Arc<SegData>, new: &Arc<SegData>) -> bool {
        match self.segs.iter_mut().find(|s| Arc::ptr_eq(&s.data, old) && !s.data.busy.get()) {
            Some(s) => {
                s.data = new.clone();
                true
            }
            None => false,
        }
    }
}

fn put_dict(w: &mut dyn std::io::Write, part: &DictPart) -> std::io::Result<()> {
    use persist::*;
    put_u32(w, part.len() as u32)?;
    for (t, id) in part.entries() {
        put_str(w, t)?;
        put_u32(w, id)?;
    }
    Ok(())
}

fn get_dict(r: &mut persist::Source<'_>) -> std::io::Result<DictPart> {
    use persist::*;
    let n = get_u32(r)? as usize;
    let mut b = TermsBuilder::default();
    let mut ids = Vec::with_capacity(n);
    let mut prev: Option<String> = None;
    for _ in 0..n {
        let t = get_str(r)?;
        if prev.as_ref().is_some_and(|p| *p >= t) {
            return Err(bad("dictionary terms out of order"));
        }
        b.push(&t);
        ids.push(get_u32(r)?);
        prev = Some(t);
    }
    Ok(DictPart::new(b.finish(), ids))
}

fn put_body(w: &mut dyn std::io::Write, data: &SegData) -> std::io::Result<()> {
    use persist::*;
    put_bitmap(w, &data.docs)?;
    put_bitmap(w, &data.ids)?;
    put_u32(w, data.lists.len() as u32)?;
    for l in &data.lists {
        l.save(w)?;
    }
    Ok(())
}

fn get_body(r: &mut persist::Source<'_>, file: Option<String>) -> std::io::Result<SegData> {
    use persist::*;
    let docs = get_bitmap(r)?;
    let ids = get_bitmap(r)?;
    let n = get_u32(r)? as usize;
    if n as u64 != ids.len() {
        return Err(bad("segment lists and term ids differ in number"));
    }
    let mut lists = Vec::with_capacity(n);
    for _ in 0..n {
        lists.push(PostingList::load(r)?);
    }
    Ok(SegData {
        ids,
        lists: lists.into(),
        docs,
        packed: 0,
        busy: Busy::default(),
        file: file.map(String::into_boxed_str),
    })
}

fn put_deletes(w: &mut dyn std::io::Write, dels: &Deletes) -> std::io::Result<()> {
    use persist::*;
    put_bitmap(w, &dels.ids)?;
    let dead: Vec<(usize, u32)> = dels.dead_terms().collect();
    put_u32(w, dead.len() as u32)?;
    for (i, c) in dead {
        put_u32(w, i as u32)?;
        put_u32(w, c)?;
    }
    Ok(())
}

fn get_deletes(r: &mut persist::Source<'_>) -> std::io::Result<Deletes> {
    use persist::*;
    let mut dels = Deletes { ids: get_bitmap(r)?, dead: Vec::new() };
    for _ in 0..get_u32(r)? {
        let (i, c) = (get_u32(r)? as usize, get_u32(r)?);
        dels.add_dead_n(i, c);
    }
    Ok(dels)
}

const SEG_MAGIC: &[u8; 8] = b"TSRSEGT4";
const SEG_END: &[u8; 8] = b"TSRSEGND";
const DICT_MAGIC: &[u8; 8] = b"TSRDICT1";
const DICT_END: &[u8; 8] = b"TSRDICND";

/// Reads the dictionary file at `path` (its main part: `SegFiles::write_dict`).
pub(crate) fn read_dict(path: &std::path::Path, name: String) -> std::io::Result<DictPart> {
    use std::io::Read;
    let mut r = persist::Source::map_file(path)?;
    let mut magic = [0u8; 8];
    r.read_exact(&mut magic)?;
    if &magic != DICT_MAGIC {
        return Err(persist::bad(format!("{} is not a dictionary file", path.display())));
    }
    let part = get_dict(&mut r)?;
    r.read_exact(&mut magic)?;
    if &magic != DICT_END {
        return Err(persist::bad(format!("{} does not end where it should", path.display())));
    }
    let _ = part.file.set(name.into_boxed_str());
    Ok(part)
}

/// Reads the segment file at `path`, mapped (its posting blocks stay in the mapping, in the page cache).
pub(crate) fn read_segment(path: &std::path::Path, name: String) -> std::io::Result<SegData> {
    use std::io::Read;
    let mut r = persist::Source::map_file(path)?;
    let mut magic = [0u8; 8];
    r.read_exact(&mut magic)?;
    if &magic != SEG_MAGIC {
        return Err(persist::bad(format!("{} is not a segment file", path.display())));
    }
    let data = get_body(&mut r, Some(name))?;
    r.read_exact(&mut magic)?;
    if &magic != SEG_END {
        return Err(persist::bad(format!("{} does not end where it should", path.display())));
    }
    Ok(data)
}

/// A segment written to its file: the field, the segment as it was and the same segment read from the file.
pub enum Adopted {
    Text(String, Arc<SegData>, Arc<SegData>),
    Num(String, Arc<crate::numeric::NumData>, Arc<crate::numeric::NumData>),
}

/// A segment a snapshot wrote: the field, the segment, its file.
enum Written {
    Text(String, Arc<SegData>, String),
    Num(String, Arc<crate::numeric::NumData>, String),
}

/// The segment files of an index snapshot (D1): a sealed text segment is written to a file of its own once, at the
/// first snapshot that has it, and later snapshots refer to it (they write only the segments made since). The files
/// are never changed (a new one is renamed into place), so a copy of a snapshot is hard links.
pub struct SegFiles {
    dir: std::path::PathBuf,
    /// Unique to this snapshot (its epoch), so its new files do not take an existing name.
    prefix: String,
    next: u32,
    /// The files the snapshot refers to.
    pub referenced: std::collections::HashSet<String>,
    /// The segments written by this snapshot.
    written: Vec<Written>,
}

impl SegFiles {
    pub fn new(dir: std::path::PathBuf, prefix: String) -> Self {
        SegFiles { dir, prefix, next: 0, referenced: Default::default(), written: Vec::new() }
    }

    /// Writes a new file with `body` (through a temporary name, synced) and answers its name.
    fn write_file(
        &mut self,
        ext: &str,
        body: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>,
    ) -> std::io::Result<String> {
        std::fs::create_dir_all(&self.dir)?;
        let name = format!("{}{:06}.{ext}", self.prefix, self.next);
        self.next += 1;
        let tmp = self.dir.join(format!("{name}.tmp"));
        let mut w = std::io::BufWriter::with_capacity(4 << 20, std::fs::File::create(&tmp)?);
        body(&mut w)?;
        let file = w.into_inner().map_err(std::io::IntoInnerError::into_error)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, self.dir.join(&name))?;
        Ok(name)
    }

    /// Writes a text segment to a new file and answers its name.
    fn write(&mut self, field: &str, data: &Arc<SegData>) -> std::io::Result<String> {
        let name = self.write_file("tseg", |w| {
            w.write_all(SEG_MAGIC)?;
            put_body(w, data)?;
            w.write_all(SEG_END)
        })?;
        self.written.push(Written::Text(field.to_string(), data.clone(), name.clone()));
        Ok(name)
    }

    /// Writes a dictionary's main part to a new file (once: the part notes it, and every version of the field shares
    /// the part) and answers its name.
    fn write_dict(&mut self, part: &DictPart) -> std::io::Result<String> {
        let name = self.write_file("tdict", |w| {
            w.write_all(DICT_MAGIC)?;
            put_dict(w, part)?;
            w.write_all(DICT_END)
        })?;
        Ok(part.file.get_or_init(|| name.clone().into_boxed_str()).to_string())
    }

    /// Writes a numeric segment to a new file and answers its name.
    pub(crate) fn write_num(&mut self, field: &str, data: &Arc<crate::numeric::NumData>) -> std::io::Result<String> {
        let name = self.write_file("nseg", |w| crate::numeric::write_file(data, w))?;
        self.written.push(Written::Num(field.to_string(), data.clone(), name.clone()));
        Ok(name)
    }

    /// Makes the files written durable (their directory synced), after the snapshot refers to them.
    pub fn sync_dir(&self) -> std::io::Result<()> {
        if self.written.is_empty() {
            return Ok(());
        }
        std::fs::File::open(&self.dir)?.sync_all()
    }

    /// The segments this snapshot wrote, each with the same segment read back from its file (mapped): for
    /// `Index::adopt_segment_files`, which frees their heap copies.
    pub fn map_written(&self) -> std::io::Result<Vec<Adopted>> {
        self.written
            .iter()
            .map(|w| {
                Ok(match w {
                    Written::Text(field, old, name) => Adopted::Text(
                        field.clone(),
                        old.clone(),
                        Arc::new(read_segment(&self.dir.join(name), name.clone())?),
                    ),
                    Written::Num(field, old, name) => Adopted::Num(
                        field.clone(),
                        old.clone(),
                        Arc::new(crate::numeric::read_file(&self.dir.join(name), name.clone())?),
                    ),
                })
            })
            .collect()
    }

    /// Removes the files in the directory the snapshot does not refer to (those of earlier snapshots merged away).
    pub fn remove_unreferenced(&self) -> std::io::Result<()> {
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        for e in entries {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if !self.referenced.contains(&name) {
                std::fs::remove_file(e.path())?;
            }
        }
        Ok(())
    }
}

/// A background merge of a text field's segments, as they were when it was planned, or a fold of its dictionary.
#[derive(Debug)]
pub struct TextMerge(MergeKind);

#[derive(Debug)]
enum MergeKind {
    Segs(Vec<Seg>),
    /// The dictionary's parts at the plan, its next id then, and the term ids its segments held.
    Fold {
        main: Arc<DictPart>,
        delta: Arc<DictPart>,
        next_id: u32,
        live: RoaringBitmap,
        folding: Arc<Busy>,
    },
}

/// The result of `TextMerge::run`.
pub struct TextMerged(MergedKind);

enum MergedKind {
    Segs(Option<Seg>),
    /// The new main part, and the terms it left out (held by no segment at the plan).
    Fold {
        main: Arc<DictPart>,
        dropped: Vec<(Box<str>, u32)>,
    },
}

impl TextMerge {
    /// The merged segment (or folded dictionary), made with no lock held while writes go on.
    pub fn run(&self) -> TextMerged {
        TextMerged(match &self.0 {
            MergeKind::Segs(inputs) => MergedKind::Segs(merge(inputs.clone())),
            MergeKind::Fold { main, delta, live, .. } => {
                let mut dropped = Vec::new();
                let kept: Vec<(&str, u32)> = merge_entries(main.entries(), delta.entries())
                    .filter(|&(t, id)| {
                        let keep = live.contains(id);
                        if !keep {
                            dropped.push((Box::from(t), id));
                        }
                        keep
                    })
                    .collect();
                MergedKind::Fold { main: Arc::new(DictPart::of(kept)), dropped }
            }
        })
    }

    /// Gives the segments (or the dictionary) back to writes (the merge is dropped).
    pub fn release(&self) {
        match &self.0 {
            MergeKind::Segs(inputs) => {
                for s in inputs {
                    s.data.busy.set(false);
                }
            }
            MergeKind::Fold { folding, .. } => folding.set(false),
        }
    }

    /// Live documents it covers (none for a fold).
    pub fn docs(&self) -> u64 {
        match &self.0 {
            MergeKind::Segs(inputs) => inputs.iter().map(Seg::live_docs).sum(),
            MergeKind::Fold { .. } => 0,
        }
    }
}

/// Whether none of `list`'s documents are in `deleted` (walking the smaller side).
fn clean(list: &PostingList, deleted: &RoaringBitmap) -> bool {
    if deleted.is_empty() {
        return true;
    }
    if (deleted.len() as usize) < list.len() {
        let mut c = list.cursor();
        deleted.iter().all(|d| !c.seek(d))
    } else {
        list.ids().all(|id| !deleted.contains(id))
    }
}

/// The segments' live entries as one segment (None when nothing is left). A term's lists from segments with none
/// of its documents deleted and ids that do not overlap are joined block by block (moved when no one else holds the
/// segment); the others are written again entry by entry. Terms go by id (the dictionary does not change).
fn merge(segs: Vec<Seg>) -> Option<Seg> {
    let mut docs = RoaringBitmap::new();
    for s in &segs {
        docs |= &s.data.docs - &s.dels.ids;
    }
    if docs.is_empty() {
        return None;
    }
    let dels: Vec<Arc<Deletes>> = segs.iter().map(|s| s.dels.clone()).collect();
    // A shared segment's lists are copied (their blocks share its buffer, so no bytes are).
    let mut data: Vec<SegData> =
        segs.into_iter().map(|s| Arc::try_unwrap(s.data).unwrap_or_else(|a| (*a).clone())).collect();
    let all_ids = data.iter().fold(RoaringBitmap::new(), |acc, d| acc | &d.ids);
    let mut at = vec![0usize; data.len()];
    let id_lists: Vec<Vec<u32>> = data.iter().map(|d| d.ids.iter().collect()).collect();
    let mut entries: Vec<(u32, PostingList)> = Vec::new();
    let mut parts: Vec<(usize, usize)> = Vec::with_capacity(data.len());
    for id in &all_ids {
        parts.clear();
        for (si, ids) in id_lists.iter().enumerate() {
            if at[si] < ids.len() && ids[at[si]] == id {
                parts.push((si, at[si]));
                at[si] += 1;
            }
        }
        let all_clean = parts.iter().all(|&(si, i)| dels[si].dead(i) == 0 && clean(&data[si].lists[i], &dels[si].ids));
        let mut order: Vec<(usize, usize)> =
            parts.iter().copied().filter(|&(si, i)| !data[si].lists[i].is_empty()).collect();
        order.sort_by_key(|&(si, i)| data[si].lists[i].first_id());
        let disjoint =
            order.windows(2).all(|w| data[w[0].0].lists[w[0].1].last_id() < data[w[1].0].lists[w[1].1].first_id());
        let list = if all_clean && disjoint {
            let mut out = PostingList::default();
            for (si, i) in order {
                out.append_list(std::mem::take(&mut data[si].lists[i]));
            }
            out
        } else {
            let view: Vec<Part<'_>> = parts
                .iter()
                .map(|&(si, i)| Part {
                    list: &data[si].lists[i],
                    deleted: (!dels[si].ids.is_empty()).then_some(&dels[si].ids),
                    dead: dels[si].dead(i),
                })
                .collect();
            let mut out = PostingList::default();
            if let Some(p) = Postings::from_parts(view) {
                p.for_each(|id, offs| out.upsert(id, offs));
            }
            out
        };
        if !list.is_empty() {
            entries.push((id, list));
        }
    }
    if entries.is_empty() {
        return None;
    }
    let n = entries.len();
    Some(Seg::sealed(entries, n, docs))
}

/// A walk over a field's terms in order: `next_term` moves to the next term of the dictionary or the open segment,
/// `postings` reads it (None when no live document holds it any more: such a term stays in the dictionary until its
/// next fold), `seek` jumps ahead. A typo search walks most of a field's terms, so a step only notes the term's id; its
/// postings are put together, from each segment that holds it, when asked for.
pub struct TermWalk<'a> {
    tf: &'a TextField,
    main_at: usize,
    delta_at: usize,
    open: std::collections::btree_map::Range<'a, Box<str>, PostingList>,
    open_next: Option<(&'a str, &'a PostingList)>,
    /// The id of the term `next_term` returned last (None when only the open segment has it), and the open
    /// segment's list of it.
    cur: Option<u32>,
    open_holder: Option<&'a PostingList>,
}

impl<'a> TermWalk<'a> {
    fn new(tf: &'a TextField, from: &str) -> Self {
        use std::ops::Bound::{Included, Unbounded};
        let mut open = tf.open.range::<str, _>((Included(from), Unbounded));
        let open_next = open.next().map(|(t, l)| (&**t, l));
        TermWalk {
            tf,
            main_at: tf.dict.main.terms.lower_bound(from),
            delta_at: tf.dict.delta.terms.lower_bound(from),
            open,
            open_next,
            cur: None,
            open_holder: None,
        }
    }

    /// Moves past every term < `to` (never backwards).
    pub fn seek(&mut self, to: &str) {
        self.seek_bytes(to.as_bytes());
    }

    /// `seek` to bytes that may end inside a character (a typo walk's next branch: `ts_search` `typo_matches`).
    pub fn seek_bytes(&mut self, to: &[u8]) {
        use std::ops::Bound::{Included, Unbounded};
        if self.open_next.is_some_and(|(t, _)| t.as_bytes() < to) {
            if let Ok(to) = std::str::from_utf8(to) {
                self.open = self.tf.open.range::<str, _>((Included(to), Unbounded));
                self.open_next = self.open.next().map(|(t, l)| (&**t, l));
            } else {
                while self.open_next.is_some_and(|(t, _)| t.as_bytes() < to) {
                    self.open_next = self.open.next().map(|(t, l)| (&**t, l));
                }
            }
        }
        for (terms, at) in
            [(&self.tf.dict.main.terms, &mut self.main_at), (&self.tf.dict.delta.terms, &mut self.delta_at)]
        {
            if *at < terms.len() && terms.get_bytes(*at) < to {
                *at = terms.lower_bound_from(*at, to);
            }
        }
    }

    /// Moves past every term that starts with `prefix` (a term walk's way past a subtree: the terms under it are
    /// next to each other, so the dictionary gallops to the end of their run).
    pub fn skip_prefix(&mut self, prefix: &[u8]) {
        let under = |t: &[u8]| t.len() >= prefix.len() && t.iter().zip(prefix).all(|(a, b)| a == b);
        while self.open_next.is_some_and(|(t, _)| under(t.as_bytes())) {
            self.open_next = self.open.next().map(|(t, l)| (&**t, l));
        }
        self.main_at = self.tf.dict.main.terms.run_end(self.main_at, prefix);
        self.delta_at = self.tf.dict.delta.terms.run_end(self.delta_at, prefix);
    }

    /// The next term of the dictionary or the open segment (one the dictionary keeps with no live document left
    /// included: its `postings` is None).
    pub fn next_term(&mut self) -> Option<&'a str> {
        let tf: &'a TextField = self.tf;
        let (main, delta) = (&tf.dict.main, &tf.dict.delta);
        let m = (self.main_at < main.len()).then(|| main.terms.get(self.main_at));
        let d = (self.delta_at < delta.len()).then(|| delta.terms.get(self.delta_at));
        let o = self.open_next.map(|(t, _)| t);
        let term = [m, d, o].into_iter().flatten().min()?;
        // The dictionary's parts hold different terms; the open segment may hold one of theirs.
        self.cur = None;
        if m == Some(term) {
            self.cur = Some(main.ids[self.main_at]);
            self.main_at += 1;
        } else if d == Some(term) {
            self.cur = Some(delta.ids[self.delta_at]);
            self.delta_at += 1;
        }
        self.open_holder = None;
        if o == Some(term) {
            self.open_holder = self.open_next.map(|(_, l)| l);
            self.open_next = self.open.next().map(|(t, l)| (&**t, l));
        }
        Some(term)
    }

    /// The postings of the term `next_term` returned last; None when no live document holds it.
    pub fn postings(&self) -> Option<Postings<'a>> {
        let tf: &'a TextField = self.tf;
        let mut parts: Vec<Part<'a>> = Vec::new();
        if let Some(id) = self.cur {
            for s in &tf.segs {
                if let Some(i) = s.data.find(id) {
                    parts.push(s.part(i));
                }
            }
        }
        if let Some(l) = self.open_holder {
            parts.push(Part { list: l, deleted: None, dead: 0 });
        }
        Postings::from_parts(parts)
    }
}

/// `(term, postings)` of the terms with live documents, in term order.
pub struct TermIter<'a>(TermWalk<'a>);

impl<'a> Iterator for TermIter<'a> {
    type Item = (&'a str, Postings<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let t = self.0.next_term()?;
            if let Some(p) = self.0.postings() {
                return Some((t, p));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(tf: &TextField) -> Vec<(String, u32, Vec<u32>)> {
        let mut out = Vec::new();
        for (t, p) in tf.iter() {
            p.for_each(|id, offs| out.push((t.to_string(), id, offs.to_vec())));
        }
        out
    }

    #[test]
    fn a_run_of_terms_under_a_prefix_ends_where_a_scan_says() {
        // Runs of 1 to 300 terms under shared prefixes, some longer than what `lcp` records.
        let long = "x".repeat(300);
        let mut words: Vec<String> = Vec::new();
        for (i, n) in [1usize, 2, 63, 64, 65, 66, 129, 300].iter().enumerate() {
            for j in 0..*n {
                words.push(format!("{i}a{j:04}"));
                words.push(format!("{long}{i}{j:04}"));
            }
        }
        words.sort();
        words.dedup();
        let mut b = TermsBuilder::default();
        for w in &words {
            b.push(w);
        }
        let terms = b.finish();
        for from in 0..words.len() {
            for cut in [1, 2, 3, 6, 255, 256, 301, 305] {
                let p = &words[from].as_bytes()[..cut.min(words[from].len())];
                let want = (from..words.len()).find(|&i| !words[i].as_bytes().starts_with(p)).unwrap_or(words.len());
                assert_eq!(terms.run_end(from, p), want, "from {from}, prefix of {} bytes", p.len());
            }
            assert_eq!(terms.run_end(from, b"zz"), from, "a term not under the prefix ends the run where it starts");
        }
    }

    #[test]
    fn galloping_finds_the_first_term_at_or_after_the_target() {
        let words: Vec<String> = (0..1500u32)
            .map(|i| format!("{:04}", i * 7 % 10_000))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut b = TermsBuilder::default();
        for w in &words {
            b.push(w);
        }
        let terms = b.finish();
        for from in [0, 1, 2, 3, 100, 777, 1499, 1500] {
            for t in ["", "0000", "0001", "0700", "0701", "5000", "9993", "9999", "a"] {
                let want = (from..words.len()).find(|&i| words[i].as_str() >= t).unwrap_or(words.len());
                assert_eq!(terms.lower_bound_from(from, t.as_bytes()), want, "from {from}, {t:?}");
            }
        }
        assert_eq!(terms.lower_bound("0701"), words.iter().position(|w| w.as_str() >= "0701").unwrap());
    }

    /// The same writes into one term map, for comparison.
    #[derive(Default)]
    struct Model(BTreeMap<String, BTreeMap<u32, Vec<u32>>>);

    impl Model {
        fn put(&mut self, id: u32, doc: &[(&str, Vec<u32>)]) {
            for (t, offs) in doc {
                self.0.entry((*t).to_string()).or_default().insert(id, offs.clone());
            }
        }
        fn remove(&mut self, id: u32, doc: &[(&str, Vec<u32>)]) {
            for (t, _) in doc {
                if let Some(m) = self.0.get_mut(*t) {
                    m.remove(&id);
                    if m.is_empty() {
                        self.0.remove(*t);
                    }
                }
            }
        }
        fn entries(&self) -> Vec<(String, u32, Vec<u32>)> {
            self.0.iter().flat_map(|(t, m)| m.iter().map(move |(id, o)| (t.clone(), *id, o.clone()))).collect()
        }
    }

    fn doc(i: u32, ver: u32) -> Vec<(&'static str, Vec<u32>)> {
        const WORDS: [&str; 12] =
            ["alpha", "beta", "gamma", "delta", "eps", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu"];
        let mut d: Vec<(&str, Vec<u32>)> = Vec::new();
        for k in 0..4 {
            let w = WORDS[((i * 7 + k * 3 + ver) % 12) as usize];
            if !d.iter().any(|(t, _)| *t == w) {
                d.push((w, vec![k, k + ver]));
            }
        }
        d
    }

    #[test]
    fn documents_removed_together_leave_the_counts_of_the_documents_left() {
        // Three sealed segments and the open one; a third of each sealed segment's documents goes in the first
        // removal (each segment is rewritten without them), then all of the second segment's (it goes).
        let mut tf = TextField::default();
        let mut model = Model::default();
        let put = |tf: &mut TextField, model: &mut Model, id: u32| {
            let d = doc(id, 0);
            tf.claim(id);
            for (t, o) in &d {
                tf.upsert((*t).to_string(), id, o);
            }
            model.put(id, &d);
        };
        for seg in 0..3u32 {
            for id in seg * 100..seg * 100 + 100 {
                put(&mut tf, &mut model, id);
            }
            tf.seal();
        }
        for id in 300..330 {
            put(&mut tf, &mut model, id);
        }
        assert_eq!(tf.segs.len(), 3);
        let remove = |tf: &mut TextField, model: &mut Model, ids: &[u32]| {
            // Each word twice (a token comes once per place in a value).
            let tokens: Vec<Vec<String>> = ids
                .iter()
                .map(|&id| doc(id, 0).iter().flat_map(|(w, _)| [w.to_string(), w.to_string()]).collect())
                .collect();
            let docs: Vec<(u32, &[String])> = ids.iter().zip(&tokens).map(|(id, t)| (*id, &t[..])).collect();
            tf.remove_docs(&docs);
            for &id in ids {
                model.remove(id, &doc(id, 0));
            }
            assert_eq!(entries(tf), model.entries());
            for (t, m) in &model.0 {
                assert_eq!(tf.get(t).map(|p| p.len()), Some(m.len()), "{t}");
            }
            assert_eq!(tf.num_terms(), model.0.len());
        };
        let third: Vec<u32> = (0..330).filter(|i| i % 3 == 0).collect();
        remove(&mut tf, &mut model, &third);
        let second: Vec<u32> = (100..200).filter(|i| i % 3 != 0).chain([1, 302]).collect();
        let before = tf.segs.len();
        remove(&mut tf, &mut model, &second);
        assert_eq!(tf.segs.len(), before - 1, "the emptied segment is gone");
        tf.seal();
        assert_eq!(entries(&tf), model.entries());
    }

    #[test]
    fn a_count_too_high_does_not_hide_a_live_document() {
        // Two documents under "kept" in one sealed segment; one removed under a word it was never indexed under, so
        // the word's count of deleted entries goes past the truth.
        let mut tf = TextField::default();
        for (id, words) in [(1u32, ["kept", "gone"]), (2, ["kept", "other"])] {
            tf.claim(id);
            for w in words {
                tf.upsert(w.to_string(), id, &[0]);
            }
        }
        tf.seal();
        tf.remove_docs(&[(1, &["kept".to_string(), "gone".to_string(), "other".to_string()][..])]);
        let other = tf.get("other").expect("document 2 still holds \"other\"");
        assert_eq!(other.ids().collect::<Vec<_>>(), vec![2]);
        assert!(tf.contains_term("other"));
        assert_eq!(tf.get("kept").map(|p| p.ids().collect::<Vec<_>>()), Some(vec![2]));
        assert!(tf.get("gone").is_none());
    }

    #[test]
    fn segments_read_as_one_term_map_through_inserts_updates_deletes_and_merges() {
        let mut tf = TextField::default();
        let mut model = Model::default();
        let mut ver = vec![0u32; 20_000];
        let mut next = 0u32;
        let mut pending: Option<(TextMerge, TextMerged)> = None;
        let mut rng = 0x2545_f491_4f6c_dd1du64;
        let mut rand = |n: u64| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng % n
        };
        for batch in 0..300 {
            for _ in 0..1 + rand(40) {
                let r = rand(10);
                if r < 5 || next < 50 {
                    let id = next;
                    next += 1;
                    let d = doc(id, 0);
                    tf.claim(id);
                    for (t, o) in &d {
                        tf.upsert((*t).to_string(), id, o);
                    }
                    model.put(id, &d);
                } else {
                    let id = rand(u64::from(next)) as u32;
                    let old = doc(id, ver[id as usize]);
                    let toks: Vec<&str> = old.iter().map(|(t, _)| *t).collect();
                    if model.0.values().any(|m| m.contains_key(&id)) {
                        tf.remove_doc(id, &toks);
                        model.remove(id, &old);
                    }
                    if r < 8 {
                        ver[id as usize] += 1;
                        let d = doc(id, ver[id as usize]);
                        tf.claim(id);
                        for (t, o) in &d {
                            tf.upsert((*t).to_string(), id, o);
                        }
                        model.put(id, &d);
                    }
                }
            }
            tf.seal();
            // A background merge planned after one write and committed after the next (whose deletes it carries).
            if let Some((job, out)) = pending.take() {
                assert!(tf.commit_merge(&job, out));
            }
            if let Some(job) = tf.background_merge() {
                let out = job.run();
                pending = Some((job, out));
            }
            if batch % 25 == 0 {
                assert_eq!(entries(&tf), model.entries(), "batch {batch}");
            }
            assert!(tf.segs.len() <= 10, "batch {batch}: {} segments", tf.segs.len());
        }
        assert_eq!(entries(&tf), model.entries());
        for (t, m) in &model.0 {
            let p = tf.get(t).expect("term");
            assert_eq!(p.len(), m.len(), "{t}");
            assert_eq!(p.ids().collect::<Vec<_>>(), m.keys().copied().collect::<Vec<_>>());
        }
        assert_eq!(tf.num_terms(), model.0.len());
        let mut buf = Vec::new();
        tf.save(&mut buf, "f", None).expect("save");
        let loaded = TextField::load(&mut persist::Source::stream(&mut buf.as_slice()), None).expect("load");
        assert_eq!(entries(&loaded), model.entries());
        for (t, m) in &model.0 {
            assert_eq!(loaded.get(t).map(|p| p.len()), Some(m.len()));
        }
    }

    #[test]
    fn a_document_written_again_without_a_remove_leaves_no_old_entries() {
        let mut tf = TextField::default();
        tf.claim(1);
        tf.upsert("old".into(), 1, &[0]);
        tf.upsert("both".into(), 1, &[1]);
        tf.seal();
        tf.claim(1);
        tf.upsert("both".into(), 1, &[2]);
        tf.upsert("new".into(), 1, &[3]);
        tf.seal();
        assert_eq!(entries(&tf), vec![("both".into(), 1, vec![2]), ("new".into(), 1, vec![3])]);
        assert!(tf.get("old").is_none());
        assert_eq!(tf.get("both").map(|p| p.len()), Some(1));
    }

    #[test]
    fn the_walk_seeks_and_skips_terms_with_no_live_document() {
        let mut tf = TextField::default();
        for (id, t) in [(1, "apple"), (2, "apricot"), (3, "banana"), (4, "cherry")] {
            tf.claim(id);
            tf.upsert(t.into(), id, &[0]);
            tf.seal();
        }
        tf.remove_doc(2, &["apricot"]);
        let mut w = tf.walk("ap");
        assert_eq!(w.next_term(), Some("apple"));
        // Its documents gone, the term stays in the dictionary until a fold: walked, with no postings.
        assert_eq!(w.next_term(), Some("apricot"));
        assert!(w.postings().is_none());
        assert_eq!(w.next_term(), Some("banana"));
        w.seek("c");
        assert_eq!(w.next_term(), Some("cherry"));
        assert_eq!(w.next_term(), None);
        assert_eq!(tf.range_from("ap").map(|(t, _)| t).collect::<Vec<_>>(), ["apple", "banana", "cherry"]);
    }

    /// One term a document, written one document a seal.
    fn one_term_docs(tf: &mut TextField, ids: std::ops::Range<u32>) {
        for i in ids {
            tf.claim(i);
            tf.upsert(format!("t{i:02}"), i, &[0]);
            tf.seal();
        }
    }

    #[test]
    fn the_merge_policy_merges_levels_of_four_and_takes_small_segments_along() {
        // Writes of a few documents each are one level, whatever their sizes.
        assert_eq!(merges(&[5, 30, 12, 40]), vec![0..4]);
        // Four segments of a level merge; three wait for a fourth.
        assert_eq!(merges(&[64_000, 16_000, 16_000, 16_000, 16_000]), vec![1..5]);
        assert!(merges(&[64_000, 16_000, 16_000, 16_000]).is_empty());
        // Small segments between those of a level go with them.
        assert_eq!(merges(&[20_000, 300, 18_000, 500, 17_000, 400, 16_500]), vec![0..4]);
        // Imports of 1,000-document batches: each document is rewritten about once per level, and few segments stay.
        let (mut live, mut written) = (Vec::<u64>::new(), 0u64);
        for batch in std::iter::repeat_n(1000, 100) {
            live.push(batch);
            while let Some(r) = merges(&live).into_iter().next() {
                let n: u64 = live[r.clone()].iter().sum();
                written += n;
                live.splice(r, [n]);
            }
        }
        assert!(written <= 300_000, "{written} documents rewritten for 100,000");
        assert!(live.len() <= 6, "{live:?}");
    }

    #[test]
    fn a_fold_drops_the_terms_no_segment_holds_and_keeps_one_a_write_takes_again() {
        let mut tf = TextField::default();
        one_term_docs(&mut tf, 0..10);
        for i in 0..6 {
            tf.remove_doc(i, &[format!("t{i:02}")]);
        }
        let job = tf.background_merge().expect("a fold is due");
        assert!(matches!(job.0, MergeKind::Fold { .. }));
        let out = job.run();
        // Before it is committed, a document takes t03 again (its id comes back from the dictionary).
        tf.claim(100);
        tf.upsert("t03".into(), 100, &[1]);
        tf.seal();
        assert!(tf.commit_merge(&job, out));
        let words = |p: &DictPart| p.entries().map(|(t, _)| t.to_string()).collect::<Vec<_>>();
        // t00-t04 left with the purges of their segment; t05's document was deleted after the last purge, so its
        // segment still holds the term (it goes at that segment's next rewrite).
        assert_eq!(words(&tf.dict.main), ["t05", "t06", "t07", "t08", "t09"]);
        assert_eq!(words(&tf.dict.delta), ["t03"]);
        assert_eq!(tf.get("t03").map(|p| p.ids().collect::<Vec<_>>()), Some(vec![100]));
        assert_eq!(tf.iter().map(|(t, _)| t).collect::<Vec<_>>(), ["t03", "t06", "t07", "t08", "t09"]);
        // A new term after it gets an id of its own.
        tf.claim(101);
        tf.upsert("t50".into(), 101, &[0]);
        tf.seal();
        assert_eq!(tf.get("t50").map(|p| p.ids().collect::<Vec<_>>()), Some(vec![101]));
        assert_eq!(tf.get("t03").map(|p| p.ids().collect::<Vec<_>>()), Some(vec![100]));
        assert_eq!(tf.num_terms(), 6);
    }

    #[test]
    fn snapshot_files_hold_the_dictionary_once() {
        let dir = std::env::temp_dir().join(format!("ts-index-dict-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut tf = TextField::default();
        one_term_docs(&mut tf, 0..20);
        while let Some(job) = tf.background_merge() {
            let out = job.run();
            assert!(tf.commit_merge(&job, out));
        }
        let want = entries(&tf);
        let save = |tf: &TextField, prefix: &str| {
            let mut files = SegFiles::new(dir.clone(), prefix.to_string());
            let mut buf = Vec::new();
            tf.save(&mut buf, "f", Some(&mut files)).expect("save");
            (buf, files.referenced.iter().filter(|n| n.ends_with(".tdict")).count())
        };
        let (first, dicts) = save(&tf, "e1-");
        assert_eq!(dicts, 1);
        let (second, _) = save(&tf, "e2-");
        let written: Vec<String> = std::fs::read_dir(&dir)
            .expect("dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tdict"))
            .collect();
        assert_eq!(written.len(), 1, "the dictionary is written once: {written:?}");
        for buf in [first, second] {
            let loaded = TextField::load(&mut persist::Source::stream(&mut buf.as_slice()), Some(&dir)).expect("load");
            assert_eq!(entries(&loaded), want);
            assert_eq!(loaded.term_slots(), tf.term_slots());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
