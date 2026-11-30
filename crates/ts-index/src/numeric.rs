//! Numeric values of one field (v31 `num_tree_t` / `NumericTrie`): value → documents. Floats are stored
//! through `float_to_int64`. Most values (timestamps, ids) belong to one document, which is kept inline;
//! a value shared by a few documents keeps them in a sorted list, by more in a bitmap.
//!
//! In segments (D1, as `text::TextField`): a write fills the open segment (the value map that changes in place) and
//! ends by sealing it into sorted arrays that never change, except for the documents deleted from them since. A
//! document's values for the field are all in one segment (writing it again first marks it deleted where it was), so
//! a read takes each segment's documents minus its deleted ones.

use roaring::RoaringBitmap;
use std::collections::BTreeMap;
use std::ops::Bound;
use std::sync::Arc;

/// Up to this many documents per value are kept as a sorted list; more get a bitmap.
const FEW: usize = 16;

/// A segment is rewritten once 1/PURGE_RATIO of its documents are deleted.
const PURGE_RATIO: u64 = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum Ids {
    One(u32),
    Few(Box<[u32]>),
    Many(Box<RoaringBitmap>),
}

/// A value's documents in a sealed segment.
enum IdsRef<'a> {
    Flat(&'a [u32]),
    Bitmap(&'a RoaringBitmap),
}

/// Plain values an `Arr` may hold in a mapped file.
trait Pod: Copy + 'static {}
impl Pod for i64 {}
impl Pod for u32 {}

/// A sealed segment's array: in the heap, or in its segment file, mapped (D1: in the page cache).
#[derive(Clone)]
enum Arr<T: Pod> {
    Heap(Box<[T]>),
    /// `len` values at byte `off` of the mapping (aligned for `T`: checked when made).
    Mapped {
        buf: Arc<crate::postings::Buf>,
        off: usize,
        len: usize,
    },
}

impl<T: Pod> Default for Arr<T> {
    fn default() -> Self {
        Arr::Heap(Box::default())
    }
}

impl<T: Pod> std::ops::Deref for Arr<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        match self {
            Arr::Heap(b) => b,
            Arr::Mapped { len: 0, .. } => &[],
            // SAFETY: `mapped` checked that `off..off + len * size_of::<T>()` is inside the mapping and aligned for
            // `T`; the file holds `T`s in native byte order (written by `write_file`) and is never changed in place.
            Arr::Mapped { buf, off, len } => unsafe {
                std::slice::from_raw_parts(buf[*off..].as_ptr().cast::<T>(), *len)
            },
        }
    }
}

impl<T: Pod + std::fmt::Debug> std::fmt::Debug for Arr<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Arr::Heap(b) => write!(f, "Heap({} values)", b.len()),
            Arr::Mapped { len, .. } => write!(f, "Mapped({len} values)"),
        }
    }
}

impl<T: Pod> Arr<T> {
    fn mapped(buf: &Arc<crate::postings::Buf>, off: usize, len: usize) -> std::io::Result<Self> {
        let size = std::mem::size_of::<T>();
        let end = len.checked_mul(size).and_then(|n| n.checked_add(off));
        if end.is_none_or(|e| e > buf.len()) || !(buf.as_ptr() as usize + off).is_multiple_of(std::mem::align_of::<T>())
        {
            return Err(crate::persist::bad("numeric segment array out of place"));
        }
        Ok(Arr::Mapped { buf: buf.clone(), off, len })
    }

    fn heap_bytes(&self) -> usize {
        match self {
            Arr::Heap(b) => b.len() * std::mem::size_of::<T>(),
            Arr::Mapped { .. } => 0,
        }
    }
}

/// A sealed segment: values ascending, each value's documents in `flat` (`starts[i]..starts[i + 1]`) or, when
/// that is empty, in `many`.
#[derive(Debug, Default, Clone)]
pub struct NumData {
    values: Arr<i64>,
    starts: Arr<u32>,
    flat: Arr<u32>,
    many: Box<[(u32, RoaringBitmap)]>,
    docs: RoaringBitmap,
    busy: crate::text::Busy,
    /// Its file (`text::SegFiles`), once a snapshot wrote it.
    file: Option<Box<str>>,
}

impl NumData {
    fn ids(&self, i: usize) -> IdsRef<'_> {
        let (a, b) = (self.starts[i] as usize, self.starts[i + 1] as usize);
        if a < b {
            return IdsRef::Flat(&self.flat[a..b]);
        }
        let j = self.many.binary_search_by_key(&(i as u32), |m| m.0).expect("a value with documents");
        IdsRef::Bitmap(&self.many[j].1)
    }

    /// The index range of the values within the bounds.
    fn span(&self, lo: Bound<i64>, hi: Bound<i64>) -> (usize, usize) {
        let v = &self.values;
        let a = match lo {
            Bound::Included(l) => v.partition_point(|x| *x < l),
            Bound::Excluded(l) => v.partition_point(|x| *x <= l),
            Bound::Unbounded => 0,
        };
        let b = match hi {
            Bound::Included(h) => v.partition_point(|x| *x <= h),
            Bound::Excluded(h) => v.partition_point(|x| *x < h),
            Bound::Unbounded => v.len(),
        };
        (a, b.max(a))
    }

    fn heap_bytes(&self) -> usize {
        self.values.heap_bytes()
            + self.starts.heap_bytes()
            + self.flat.heap_bytes()
            + self.many.iter().map(|m| 32 + m.1.serialized_size()).sum::<usize>()
            + self.docs.serialized_size()
    }
}

#[derive(Default)]
struct NumBuilder {
    values: Vec<i64>,
    starts: Vec<u32>,
    flat: Vec<u32>,
    many: Vec<(u32, RoaringBitmap)>,
}

impl NumBuilder {
    /// Adds the next value (ascending) with its documents.
    fn push(&mut self, v: i64, ids: RoaringBitmap) {
        if self.starts.is_empty() {
            self.starts.push(0);
        }
        if ids.len() as usize > FEW {
            self.many.push((self.values.len() as u32, ids));
        } else {
            self.flat.extend(ids.iter());
        }
        self.values.push(v);
        self.starts.push(self.flat.len() as u32);
    }

    fn finish(mut self, docs: RoaringBitmap) -> NumData {
        if self.starts.is_empty() {
            self.starts.push(0);
        }
        NumData {
            values: Arr::Heap(self.values.into()),
            starts: Arr::Heap(self.starts.into()),
            flat: Arr::Heap(self.flat.into()),
            many: self.many.into(),
            docs,
            busy: crate::text::Busy::default(),
            file: None,
        }
    }
}

#[derive(Debug, Clone)]
struct NumSeg {
    data: Arc<NumData>,
    dels: Arc<RoaringBitmap>,
}

impl NumSeg {
    fn live_docs(&self) -> u64 {
        self.data.docs.len() - self.dels.len()
    }

    fn holds(&self, id: u32) -> bool {
        self.data.docs.contains(id) && !self.dels.contains(id)
    }

    /// Adds value `i`'s live documents to `out`.
    fn add_live(&self, i: usize, out: &mut RoaringBitmap) {
        match self.data.ids(i) {
            IdsRef::Flat(f) => out.extend(f.iter().copied().filter(|id| !self.dels.contains(*id))),
            IdsRef::Bitmap(b) if self.dels.is_empty() => *out |= b,
            IdsRef::Bitmap(b) => *out |= b - &*self.dels,
        }
    }

    fn live_count(&self, i: usize) -> u64 {
        match self.data.ids(i) {
            IdsRef::Flat(f) => f.iter().filter(|id| !self.dels.contains(**id)).count() as u64,
            IdsRef::Bitmap(b) => b.len() - b.intersection_len(&self.dels),
        }
    }
}

/// The bitmap of `ids` (unsorted, repeats allowed). Many ids over a span dense enough are set in a bit buffer over
/// that span and the bitmap built from it (`from_lsb0_bytes`), with no sort: a range filter over a timestamp gathers
/// one id per value, and sorting them was half of its time. Few ids, or a sparse span: sorted and deduplicated.
fn bitmap_of_ids(ids: &mut Vec<u32>) -> RoaringBitmap {
    if ids.len() >= 1024 {
        let (lo, hi) = ids.iter().fold((u32::MAX, 0u32), |(lo, hi), &x| (lo.min(x), hi.max(x)));
        let lo = lo & !7;
        let span = (hi - lo) as usize + 1;
        // At most 16 buffer bytes per id: past that, zeroing and scanning the buffer costs more than the sort.
        if span / 8 <= ids.len() * 16 {
            let mut bytes = vec![0u8; span.div_ceil(8)];
            for &x in ids.iter() {
                let d = (x - lo) as usize;
                bytes[d >> 3] |= 1 << (d & 7);
            }
            return RoaringBitmap::from_lsb0_bytes(lo, &bytes);
        }
    }
    ids.sort_unstable();
    ids.dedup();
    RoaringBitmap::from_sorted_iter(ids.iter().copied()).unwrap_or_default()
}

#[derive(Debug, Default, Clone)]
pub struct NumField {
    /// The open segment.
    values: BTreeMap<i64, Ids>,
    /// The documents written to the open segment.
    open_docs: RoaringBitmap,
    /// Sealed segments, oldest first.
    segs: Vec<NumSeg>,
}

fn ids_bitmap(ids: &Ids) -> RoaringBitmap {
    match ids {
        Ids::One(id) => std::iter::once(*id).collect(),
        Ids::Few(ids) => RoaringBitmap::from_sorted_iter(ids.iter().copied()).unwrap_or_default(),
        Ids::Many(b) => (**b).clone(),
    }
}

impl NumField {
    /// Makes the open segment the place of `id`'s values (before they are written): a document written again
    /// without its old values removed first loses them.
    pub fn claim(&mut self, id: u32) {
        self.open_docs.insert(id);
        if let Some(si) = self.segs.iter().position(|s| s.holds(id)) {
            self.mark_deleted(si, id);
        }
    }

    pub fn insert(&mut self, v: i64, seq_id: u32) {
        let Some(slot) = self.values.get_mut(&v) else {
            self.values.insert(v, Ids::One(seq_id));
            return;
        };
        let next = match slot {
            Ids::One(id) if *id == seq_id => return,
            Ids::One(id) => {
                let (a, b) = if *id < seq_id { (*id, seq_id) } else { (seq_id, *id) };
                Ids::Few(vec![a, b].into_boxed_slice())
            }
            Ids::Few(ids) => match ids.binary_search(&seq_id) {
                Ok(_) => return,
                Err(i) if ids.len() < FEW => {
                    let mut v = ids.to_vec();
                    v.insert(i, seq_id);
                    Ids::Few(v.into_boxed_slice())
                }
                Err(_) => {
                    let mut b = RoaringBitmap::from_sorted_iter(ids.iter().copied()).unwrap_or_default();
                    b.insert(seq_id);
                    Ids::Many(Box::new(b))
                }
            },
            Ids::Many(b) => {
                b.insert(seq_id);
                return;
            }
        };
        *slot = next;
    }

    /// Removes `seq_id` from value `v` in the open segment.
    pub fn remove(&mut self, v: i64, seq_id: u32) {
        let Some(slot) = self.values.get_mut(&v) else { return };
        let next = match slot {
            Ids::One(id) if *id == seq_id => None,
            Ids::One(_) => return,
            Ids::Few(ids) => {
                let Ok(i) = ids.binary_search(&seq_id) else { return };
                let mut rest = ids.to_vec();
                rest.remove(i);
                Some(if rest.len() == 1 { Ids::One(rest[0]) } else { Ids::Few(rest.into_boxed_slice()) })
            }
            Ids::Many(b) => {
                if !b.remove(seq_id) {
                    return;
                }
                if b.len() as usize > FEW {
                    return;
                }
                Some(Ids::Few(b.iter().collect::<Vec<_>>().into_boxed_slice()))
            }
        };
        match next {
            Some(ids) => *slot = ids,
            None => {
                self.values.remove(&v);
            }
        }
    }

    /// Removes the document `id`'s values `vals` (all of them: in a sealed segment the document is marked deleted).
    pub fn remove_doc(&mut self, id: u32, vals: &[i64]) {
        for v in vals {
            self.remove(*v, id);
        }
        self.open_docs.remove(id);
        if let Some(si) = self.segs.iter().position(|s| s.holds(id)) {
            self.mark_deleted(si, id);
        }
    }

    fn mark_deleted(&mut self, si: usize, id: u32) {
        let s = &mut self.segs[si];
        Arc::make_mut(&mut s.dels).insert(id);
        if s.dels.len() * PURGE_RATIO >= s.data.docs.len()
            && s.live_docs() <= crate::text::INLINE_LIMIT
            && !s.data.busy.get()
        {
            let s = self.segs.remove(si);
            if let Some(m) = merge(vec![s]) {
                self.segs.insert(si, m);
            }
        }
    }

    /// Seals the open segment (the end of a write) and merges the youngest segments.
    pub fn seal(&mut self) {
        let docs = std::mem::take(&mut self.open_docs);
        if self.values.is_empty() {
            return;
        }
        let mut b = NumBuilder::default();
        for (v, ids) in std::mem::take(&mut self.values) {
            b.push(v, ids_bitmap(&ids));
        }
        self.segs.push(NumSeg { data: Arc::new(b.finish(docs)), dels: Arc::default() });
        // As `TextField::seal`: the small merges the policy calls for, youngest first.
        loop {
            let live: Vec<u64> = self.segs.iter().map(NumSeg::live_docs).collect();
            let Some(r) = crate::text::merges(&live).into_iter().find(|r| {
                self.segs[r.clone()].iter().all(|s| !s.data.busy.get())
                    && live[r.clone()].iter().sum::<u64>() <= crate::text::INLINE_LIMIT
            }) else {
                break;
            };
            let inputs: Vec<NumSeg> = self.segs.drain(r.clone()).collect();
            if let Some(m) = merge(inputs) {
                self.segs.insert(r.start, m);
            }
        }
    }

    /// A merge too big for a write, for the background (as `TextField::background_merge`).
    pub fn background_merge(&self) -> Option<NumMerge> {
        let take = |inputs: Vec<NumSeg>| {
            for s in &inputs {
                s.data.busy.set(true);
            }
            Some(NumMerge { inputs })
        };
        if let Some(s) =
            self.segs.iter().find(|s| !s.data.busy.get() && s.dels.len() * PURGE_RATIO >= s.data.docs.len())
        {
            return take(vec![s.clone()]);
        }
        let live: Vec<u64> = self.segs.iter().map(NumSeg::live_docs).collect();
        let free = |r: &std::ops::Range<usize>| self.segs[r.clone()].iter().all(|s| !s.data.busy.get());
        let r = crate::text::merges(&live)
            .into_iter()
            .find(free)
            .or_else(|| crate::text::consolidation(&live).into_iter().find(free))?;
        take(self.segs[r].to_vec())
    }

    /// Puts a background merge's result in place of its inputs, with the documents deleted from them since marked
    /// deleted in it. False when its inputs are gone.
    pub fn commit_merge(&mut self, m: &NumMerge, out: NumMerged) -> bool {
        let pos: Option<Vec<usize>> =
            m.inputs.iter().map(|inp| self.segs.iter().position(|s| Arc::ptr_eq(&s.data, &inp.data))).collect();
        let Some(pos) = pos.filter(|p| p.windows(2).all(|w| w[1] == w[0] + 1)) else {
            m.release();
            return false;
        };
        let mut out = out.0;
        if let Some(o) = &mut out {
            let mut dels = RoaringBitmap::new();
            for (inp, &j) in m.inputs.iter().zip(&pos) {
                dels |= &*self.segs[j].dels - &*inp.dels;
            }
            dels &= &o.data.docs;
            if !dels.is_empty() {
                o.dels = Arc::new(dels);
            }
        }
        self.segs.splice(pos[0]..=pos[pos.len() - 1], out);
        true
    }

    /// The documents with value `v`.
    pub fn get(&self, v: i64) -> RoaringBitmap {
        let mut out = match self.values.get(&v) {
            None => RoaringBitmap::new(),
            Some(ids) => ids_bitmap(ids),
        };
        for s in &self.segs {
            if let Ok(i) = s.data.values.binary_search(&v) {
                s.add_live(i, &mut out);
            }
        }
        out
    }

    /// How many documents have value `v`.
    pub fn count(&self, v: i64) -> u64 {
        let open = match self.values.get(&v) {
            None => 0,
            Some(Ids::One(_)) => 1,
            Some(Ids::Few(ids)) => ids.len() as u64,
            Some(Ids::Many(b)) => b.len(),
        };
        open + self
            .segs
            .iter()
            .filter_map(|s| s.data.values.binary_search(&v).ok().map(|i| s.live_count(i)))
            .sum::<u64>()
    }

    /// The open segment's documents with a value within the bounds: those of values with few documents (to be sorted
    /// into a bitmap with the sealed segments' ones), and the bitmaps of the others put together.
    fn open_range(&self, lo: Bound<i64>, hi: Bound<i64>) -> (Vec<u32>, RoaringBitmap) {
        let mut singles: Vec<u32> = Vec::new();
        let mut out = RoaringBitmap::new();
        for ids in self.values.range((lo, hi)).map(|(_, ids)| ids) {
            match ids {
                Ids::One(id) => singles.push(*id),
                Ids::Few(ids) => singles.extend_from_slice(ids),
                Ids::Many(b) => out |= &**b,
            }
        }
        (singles, out)
    }

    /// The documents with a value within the bounds; none when the bounds are crossed.
    pub fn range(&self, lo: Bound<i64>, hi: Bound<i64>) -> RoaringBitmap {
        if crossed(lo, hi) {
            return RoaringBitmap::new();
        }
        let (mut singles, mut out) = self.open_range(lo, hi);
        for s in &self.segs {
            let (a, b) = s.data.span(lo, hi);
            if a == b {
                continue;
            }
            let mut seg = RoaringBitmap::new();
            let start = singles.len();
            for i in a..b {
                match s.data.ids(i) {
                    IdsRef::Flat(f) => singles.extend_from_slice(f),
                    IdsRef::Bitmap(bm) => seg |= bm,
                }
            }
            if !s.dels.is_empty() {
                seg -= &*s.dels;
                let mut k = start;
                for j in start..singles.len() {
                    if !s.dels.contains(singles[j]) {
                        singles[k] = singles[j];
                        k += 1;
                    }
                }
                singles.truncate(k);
            }
            out |= seg;
        }
        if !singles.is_empty() {
            // A document with several values in the range appears once per value.
            out |= bitmap_of_ids(&mut singles);
        }
        out
    }

    /// `range` for a field whose documents hold one value each: a sealed segment whose values in the range are
    /// more than half of its values gives its live documents less those of the values outside (`size:>0` over 5M
    /// documents gathered and sorted 5M ids; the values outside are none). The open segment as `range`.
    pub fn range_single_valued(&self, lo: Bound<i64>, hi: Bound<i64>) -> RoaringBitmap {
        if crossed(lo, hi) {
            return RoaringBitmap::new();
        }
        let wide = self.segs.iter().any(|s| {
            let (a, b) = s.data.span(lo, hi);
            (b - a) * 2 > s.data.values.len()
        });
        if !wide {
            return self.range(lo, hi);
        }
        let (mut singles, mut out) = self.open_range(lo, hi);
        for s in &self.segs {
            let (a, b) = s.data.span(lo, hi);
            let n = s.data.values.len();
            if a == b {
                continue;
            }
            let mut seg = RoaringBitmap::new();
            let mut flat: Vec<u32> = Vec::new();
            let outside = (b - a) * 2 > n;
            let indices: Box<dyn Iterator<Item = usize>> =
                if outside { Box::new((0..a).chain(b..n)) } else { Box::new(a..b) };
            for i in indices {
                match s.data.ids(i) {
                    IdsRef::Flat(f) => flat.extend_from_slice(f),
                    IdsRef::Bitmap(bm) => seg |= bm,
                }
            }
            if !flat.is_empty() {
                seg |= bitmap_of_ids(&mut flat);
            }
            let live = if outside { &(&s.data.docs - &seg) - &*s.dels } else { &seg - &*s.dels };
            out |= live;
        }
        if !singles.is_empty() {
            out |= bitmap_of_ids(&mut singles);
        }
        out
    }

    /// Writes the segments as they are (the open one as one more): each sealed segment as a reference to its file
    /// with `files` (written there first when it is not in one yet), else inline; then its deletes.
    pub fn save(
        &self,
        w: &mut dyn std::io::Write,
        field: &str,
        mut files: Option<&mut crate::text::SegFiles>,
    ) -> std::io::Result<()> {
        use crate::persist::*;
        put_u32(w, (self.segs.len() + usize::from(!self.values.is_empty())) as u32)?;
        for s in &self.segs {
            match files.as_deref_mut() {
                Some(f) => {
                    put_u8(w, 1)?;
                    let name = match &s.data.file {
                        Some(name) => name.to_string(),
                        None => f.write_num(field, &s.data)?,
                    };
                    f.referenced.insert(name.clone());
                    put_str(w, &name)?;
                }
                None => {
                    put_u8(w, 0)?;
                    put_bitmap(w, &s.data.docs)?;
                    put_u64(w, s.data.values.len() as u64)?;
                    for (i, v) in s.data.values.iter().enumerate() {
                        put_i64(w, *v)?;
                        match s.data.ids(i) {
                            IdsRef::Flat(f) => put_ids(w, &f.iter().copied().collect())?,
                            IdsRef::Bitmap(b) => put_ids(w, b)?,
                        }
                    }
                }
            }
            put_bitmap(w, &s.dels)?;
        }
        if !self.values.is_empty() {
            put_u8(w, 0)?;
            put_bitmap(w, &self.open_docs)?;
            put_u64(w, self.values.len() as u64)?;
            for (v, ids) in &self.values {
                put_i64(w, *v)?;
                put_ids(w, &ids_bitmap(ids))?;
            }
            put_bitmap(w, &RoaringBitmap::new())?;
        }
        Ok(())
    }

    /// A field written by `save`; segment files are read (mapped) from `dir`.
    pub fn load(r: &mut dyn std::io::Read, dir: Option<&std::path::Path>) -> std::io::Result<Self> {
        Self::load_with(r, dir, None)
    }

    /// `load`, taking the segment files `pre` read already.
    pub fn load_with(
        r: &mut dyn std::io::Read,
        dir: Option<&std::path::Path>,
        pre: Option<&crate::Prefetched>,
    ) -> std::io::Result<Self> {
        use crate::persist::*;
        let mut nf = NumField::default();
        for _ in 0..get_u32(r)? {
            let data = match get_u8(r)? {
                0 => {
                    let docs = get_bitmap(r)?;
                    let mut b = NumBuilder::default();
                    let mut prev: Option<i64> = None;
                    for _ in 0..get_len(r)? {
                        let v = get_i64(r)?;
                        if prev.is_some_and(|p| p >= v) {
                            return Err(bad("numeric values out of order"));
                        }
                        prev = Some(v);
                        let ids = match get_u8(r)? {
                            0 => std::iter::once(get_u32(r)?).collect(),
                            1 => get_u32s(r)?.into_iter().collect(),
                            2 => get_bitmap(r)?,
                            t => return Err(bad(format!("numeric ids kind {t}"))),
                        };
                        b.push(v, ids);
                    }
                    b.finish(docs)
                }
                1 => {
                    let name = get_str(r)?;
                    if name.contains('/') || name.starts_with('.') {
                        return Err(bad("segment file name"));
                    }
                    let dir = dir.ok_or_else(|| bad("a segment file without a segment dir"))?;
                    match pre.and_then(|p| p.take_num(&name)) {
                        Some(data) => data,
                        None => read_file(&dir.join(&name), name)?,
                    }
                }
                k => return Err(bad(format!("numeric segment kind {k}"))),
            };
            let dels = get_bitmap(r)?;
            if !dels.is_subset(&data.docs) {
                return Err(bad("numeric segment deletes outside its documents"));
            }
            nf.segs.push(NumSeg { data: Arc::new(data), dels: Arc::new(dels) });
        }
        Ok(nf)
    }

    /// Puts `new` (the same segment, read from its file) in place of `old`, keeping its deletes; a segment a
    /// background merge has is left.
    pub fn adopt(&mut self, old: &Arc<NumData>, new: &Arc<NumData>) -> bool {
        match self.segs.iter_mut().find(|s| Arc::ptr_eq(&s.data, old) && !s.data.busy.get()) {
            Some(s) => {
                s.data = new.clone();
                true
            }
            None => false,
        }
    }

    /// Sealed segments read from their files.
    pub fn segments_in_files(&self) -> usize {
        self.segs.iter().filter(|s| s.data.file.is_some()).count()
    }

    /// Heap bytes held (approximate: a mapped segment's arrays are page cache, not heap).
    pub fn heap_bytes(&self) -> usize {
        let ids = |i: &Ids| match i {
            Ids::One(_) => 0,
            Ids::Few(b) => b.len() * 4,
            Ids::Many(b) => b.serialized_size() + 32,
        };
        let open: usize = self.values.values().map(|i| 48 + ids(i)).sum();
        let segs: usize = self.segs.iter().map(|s| s.data.heap_bytes() + s.dels.serialized_size()).sum();
        open + self.open_docs.serialized_size() + segs
    }

    /// Heap bytes of the sealed segments not in a file yet (a merge's output until the next snapshot writes it and
    /// maps it).
    pub fn unfiled_bytes(&self) -> usize {
        self.segs
            .iter()
            .filter(|s| s.data.file.is_none())
            .map(|s| {
                let d = &s.data;
                d.values.heap_bytes()
                    + d.starts.heap_bytes()
                    + d.flat.heap_bytes()
                    + d.many.iter().map(|(_, b)| b.serialized_size() + 4).sum::<usize>()
                    + d.docs.serialized_size()
            })
            .sum()
    }

    /// Every value with its documents, in value order.
    pub fn entries(&self) -> impl Iterator<Item = (i64, RoaringBitmap)> + '_ {
        let mut vals: Vec<i64> = self.values.keys().copied().collect();
        for s in &self.segs {
            vals.extend(s.data.values.iter().enumerate().filter(|(i, _)| s.live_count(*i) > 0).map(|(_, v)| *v));
        }
        vals.sort_unstable();
        vals.dedup();
        vals.into_iter().map(|v| (v, self.get(v)))
    }

    /// Distinct values.
    pub fn len(&self) -> usize {
        if self.segs.is_empty() {
            return self.values.len();
        }
        self.entries().count()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.segs.iter().all(|s| (0..s.data.values.len()).all(|i| s.live_count(i) == 0))
    }

    pub fn num_segments(&self) -> usize {
        self.segs.len() + usize::from(!self.values.is_empty())
    }
}

/// Whether `lo..hi` holds no value: a start past the end, or one value excluded on a side (`BTreeMap::range` panics on
/// those).
fn crossed(lo: Bound<i64>, hi: Bound<i64>) -> bool {
    let value = |b: &Bound<i64>| match b {
        Bound::Included(v) | Bound::Excluded(v) => Some(*v),
        Bound::Unbounded => None,
    };
    let (Some(l), Some(h)) = (value(&lo), value(&hi)) else { return false };
    l > h || (l == h && (matches!(lo, Bound::Excluded(_)) || matches!(hi, Bound::Excluded(_))))
}

fn put_ids(w: &mut dyn std::io::Write, ids: &RoaringBitmap) -> std::io::Result<()> {
    use crate::persist::*;
    match ids.len() {
        1 => {
            put_u8(w, 0)?;
            put_u32(w, ids.min().unwrap_or(0))
        }
        n if n as usize <= FEW => {
            put_u8(w, 1)?;
            put_u32s(w, ids.iter())
        }
        _ => {
            put_u8(w, 2)?;
            put_bitmap(w, ids)
        }
    }
}

const FILE_MAGIC: &[u8; 8] = b"TSRSEGN1";
const FILE_END: &[u8; 8] = b"TSRSEGND";

/// A numeric segment file: the magic, the three array lengths, `values` (i64), `starts` and `flat` (u32) in native
/// byte order (`values` starts 8-aligned, so the arrays are read in place, mapped), padding to 8, the documents, the
/// bitmaps of the values with many documents, the end mark.
pub(crate) fn write_file(d: &NumData, w: &mut dyn std::io::Write) -> std::io::Result<()> {
    use crate::persist::*;
    w.write_all(FILE_MAGIC)?;
    for n in [d.values.len(), d.starts.len(), d.flat.len()] {
        w.write_all(&(n as u64).to_le_bytes())?;
    }
    let mut written = 32usize;
    for v in d.values.iter() {
        w.write_all(&v.to_ne_bytes())?;
    }
    written += d.values.len() * 8;
    for v in d.starts.iter().chain(d.flat.iter()) {
        w.write_all(&v.to_ne_bytes())?;
    }
    written += (d.starts.len() + d.flat.len()) * 4;
    w.write_all(&[0u8; 8][..written.next_multiple_of(8) - written])?;
    put_bitmap(w, &d.docs)?;
    put_u64(w, d.many.len() as u64)?;
    for (i, b) in &d.many {
        put_u32(w, *i)?;
        put_bitmap(w, b)?;
    }
    w.write_all(FILE_END)
}

/// Reads the numeric segment file at `path`, its arrays in the mapping.
pub(crate) fn read_file(path: &std::path::Path, name: String) -> std::io::Result<NumData> {
    use crate::persist::*;
    let file = std::fs::File::open(path)?;
    // SAFETY: segment files are never changed after they are renamed into place (`text::SegFiles`).
    let map = unsafe { memmap2::Mmap::map(&file) }?;
    let buf = Arc::new(crate::postings::Buf::Map(map));
    let bytes: &[u8] = &buf;
    if bytes.len() < 40 || &bytes[..8] != FILE_MAGIC || &bytes[bytes.len() - 8..] != FILE_END {
        return Err(bad(format!("{} is not a numeric segment file", path.display())));
    }
    let len = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().expect("8 bytes")) as usize;
    let (nv, ns, nf) = (len(8), len(16), len(24));
    if ns != nv + 1 {
        return Err(bad("numeric segment starts"));
    }
    let values = Arr::<i64>::mapped(&buf, 32, nv)?;
    let starts_at = 32 + nv * 8;
    let starts = Arr::<u32>::mapped(&buf, starts_at, ns)?;
    let flat = Arr::<u32>::mapped(&buf, starts_at + ns * 4, nf)?;
    let rest_at = (starts_at + (ns + nf) * 4).next_multiple_of(8);
    let mut r = bytes.get(rest_at..bytes.len() - 8).ok_or_else(|| bad("numeric segment size"))?;
    let docs = get_bitmap(&mut r)?;
    let n_many = get_len(&mut r)?;
    let mut many = Vec::with_capacity(n_many.min(1 << 16));
    for _ in 0..n_many {
        let i = get_u32(&mut r)?;
        many.push((i, get_bitmap(&mut r)?));
    }
    if values.windows(2).any(|w| w[0] >= w[1])
        || starts.windows(2).any(|w| w[0] > w[1])
        || starts.last().is_some_and(|l| *l as usize != nf)
    {
        return Err(bad("numeric segment arrays"));
    }
    Ok(NumData {
        values,
        starts,
        flat,
        many: many.into(),
        docs,
        busy: crate::text::Busy::default(),
        file: Some(name.into_boxed_str()),
    })
}

/// A background merge of a numeric field's segments, as they were when it was planned.
#[derive(Debug)]
pub struct NumMerge {
    inputs: Vec<NumSeg>,
}

/// The result of `NumMerge::run`.
pub struct NumMerged(Option<NumSeg>);

impl NumMerge {
    pub fn run(&self) -> NumMerged {
        NumMerged(merge(self.inputs.clone()))
    }

    pub fn release(&self) {
        for s in &self.inputs {
            s.data.busy.set(false);
        }
    }

    pub fn docs(&self) -> u64 {
        self.inputs.iter().map(NumSeg::live_docs).sum()
    }
}

/// The segments' live values as one segment (None when no document is left).
fn merge(segs: Vec<NumSeg>) -> Option<NumSeg> {
    let mut docs = RoaringBitmap::new();
    for s in &segs {
        docs |= &s.data.docs - &*s.dels;
    }
    if docs.is_empty() {
        return None;
    }
    let mut at = vec![0usize; segs.len()];
    let mut b = NumBuilder::default();
    while let Some(v) = segs.iter().zip(&at).filter_map(|(s, &i)| s.data.values.get(i).copied()).min() {
        let mut ids = RoaringBitmap::new();
        for (s, i) in segs.iter().zip(at.iter_mut()) {
            if s.data.values.get(*i) == Some(&v) {
                s.add_live(*i, &mut ids);
                *i += 1;
            }
        }
        if !ids.is_empty() {
            b.push(v, ids);
        }
    }
    Some(NumSeg { data: Arc::new(b.finish(docs)), dels: Arc::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Bound::*;

    /// The dense path builds the bitmap the sort does: repeats, unsorted, spans at both ends of u32, sparse ones.
    #[test]
    fn bitmap_of_ids_matches_the_sorted_build() {
        let mut rnd = crate::xorshift(0x9E37_79B9_7F4A_7C15u64);
        let cases: Vec<Vec<u32>> = vec![
            (0..5000).map(|_| rnd(20_000) as u32).collect(),
            (0..3000).map(|_| 7_000_000 + rnd(9_000) as u32).collect(),
            (0..2000).map(|_| u32::MAX - rnd(4_000) as u32).collect(),
            (0..1500).map(|_| rnd(u64::from(u32::MAX)) as u32).collect(),
            (0..1200).map(|i| i % 13).collect(),
            (0..100).map(|_| rnd(1_000) as u32).collect(),
        ];
        for mut ids in cases {
            let mut sorted = ids.clone();
            sorted.sort_unstable();
            sorted.dedup();
            let want = RoaringBitmap::from_sorted_iter(sorted).unwrap();
            assert_eq!(bitmap_of_ids(&mut ids), want);
        }
    }

    #[test]
    fn matches_a_map_under_random_changes() {
        use std::collections::{BTreeMap, BTreeSet};
        let mut rnd = crate::xorshift(0x2545_F491_4F6C_DD1Du64);
        let mut n = NumField::default();
        let mut model: BTreeMap<i64, BTreeSet<u32>> = BTreeMap::new();
        for step in 0..20_000 {
            let v = rnd(60) as i64 - 10;
            let id = rnd(400) as u32;
            if step % 5 == 4 {
                n.remove(v, id);
                if let Some(m) = model.get_mut(&v) {
                    m.remove(&id);
                    if m.is_empty() {
                        model.remove(&v);
                    }
                }
            } else {
                n.insert(v, id);
                model.entry(v).or_default().insert(id);
            }
        }
        for (lo, hi) in [(-10, 50), (0, 0), (5, 20), (-3, -1), (49, 49)] {
            let want: BTreeSet<u32> = model.range(lo..=hi).flat_map(|(_, ids)| ids.iter().copied()).collect();
            let got: BTreeSet<u32> = n.range(Included(lo), Included(hi)).iter().collect();
            assert_eq!(got, want, "range {lo}..={hi}");
        }
        for (v, ids) in &model {
            assert_eq!(n.get(*v).iter().collect::<BTreeSet<_>>(), *ids);
        }
    }

    #[test]
    fn segments_read_as_one_value_map_through_updates_deletes_and_merges() {
        use std::collections::{BTreeMap, BTreeSet};
        let mut rnd = crate::xorshift(0x9E37_79B9_7F4A_7C15u64);
        let mut n = NumField::default();
        // id → its values (a document's values are written and removed together).
        let mut docs: BTreeMap<u32, Vec<i64>> = BTreeMap::new();
        let mut pending: Option<(NumMerge, NumMerged)> = None;
        for batch in 0..400 {
            for _ in 0..1 + rnd(30) {
                let id = rnd(3000) as u32;
                if let Some(old) = docs.remove(&id) {
                    n.remove_doc(id, &old);
                }
                if rnd(5) > 0 {
                    // Mostly unique values (timestamps), some shared by many documents (flags).
                    let vals: Vec<i64> = (0..1 + rnd(3))
                        .map(|_| if rnd(3) == 0 { rnd(4) as i64 } else { rnd(1_000_000) as i64 - 500 })
                        .collect();
                    n.claim(id);
                    for v in &vals {
                        n.insert(*v, id);
                    }
                    docs.insert(id, vals);
                }
            }
            n.seal();
            if let Some((job, out)) = pending.take() {
                assert!(n.commit_merge(&job, out));
            }
            if let Some(job) = n.background_merge() {
                let out = job.run();
                pending = Some((job, out));
            }
            assert!(n.segs.len() <= 10, "batch {batch}: {} segments", n.segs.len());
        }
        let mut model: BTreeMap<i64, BTreeSet<u32>> = BTreeMap::new();
        for (id, vals) in &docs {
            for v in vals {
                model.entry(*v).or_default().insert(*id);
            }
        }
        let got: Vec<(i64, Vec<u32>)> = n.entries().map(|(v, b)| (v, b.iter().collect())).collect();
        let want: Vec<(i64, Vec<u32>)> = model.iter().map(|(v, ids)| (*v, ids.iter().copied().collect())).collect();
        assert_eq!(got, want);
        assert_eq!(n.len(), model.len());
        for v in [0i64, 1, 2, 3] {
            assert_eq!(n.count(v), model.get(&v).map_or(0, |m| m.len() as u64));
        }
        for (lo, hi) in [(-500, 0), (0, 3), (10, 400_000), (-1, -1), (0, 1_000_000)] {
            let want: BTreeSet<u32> = model.range(lo..=hi).flat_map(|(_, ids)| ids.iter().copied()).collect();
            assert_eq!(n.range(Included(lo), Included(hi)).iter().collect::<BTreeSet<_>>(), want, "{lo}..={hi}");
        }
        let mut buf = Vec::new();
        n.save(&mut buf, "n", None).expect("save");
        let loaded = NumField::load(&mut buf.as_slice(), None).expect("load");
        assert_eq!(loaded.entries().map(|(v, b)| (v, b.iter().collect())).collect::<Vec<(i64, Vec<u32>)>>(), want);
        // Through segment files, read back mapped.
        let dir = std::env::temp_dir().join(format!("ts-index-nseg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut files = crate::text::SegFiles::new(dir.clone(), "1-".into());
        let mut buf = Vec::new();
        n.save(&mut buf, "n", Some(&mut files)).expect("save with files");
        let mapped = NumField::load(&mut buf.as_slice(), Some(&dir)).expect("load mapped");
        assert_eq!(mapped.segments_in_files(), mapped.segs.len());
        assert!(mapped.segs.iter().all(|s| matches!(s.data.values, Arr::Mapped { .. })));
        assert_eq!(mapped.entries().map(|(v, b)| (v, b.iter().collect())).collect::<Vec<(i64, Vec<u32>)>>(), want);
        for (lo, hi) in [(-500, 0), (0, 3), (10, 400_000)] {
            assert_eq!(mapped.range(Included(lo), Included(hi)), n.range(Included(lo), Included(hi)));
        }
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A field of one value per document: `range_single_valued` (the values outside taken off a segment's documents
    /// when the range holds most of them) gives `range`'s documents, through updates, deletes, merges and bounds of
    /// every kind.
    #[test]
    fn a_wide_range_of_single_values_is_the_range() {
        use std::collections::BTreeMap;
        let mut rnd = crate::xorshift(0x2545_F491_4F6C_DD1Du64);
        let mut n = NumField::default();
        let mut docs: BTreeMap<u32, i64> = BTreeMap::new();
        let mut pending: Option<(NumMerge, NumMerged)> = None;
        for _ in 0..300 {
            for _ in 0..1 + rnd(40) {
                let id = rnd(4000) as u32;
                if let Some(old) = docs.remove(&id) {
                    n.remove_doc(id, &[old]);
                }
                if rnd(6) > 0 {
                    let v = if rnd(4) == 0 { rnd(5) as i64 } else { rnd(1_000_000) as i64 - 300_000 };
                    n.claim(id);
                    n.insert(v, id);
                    docs.insert(id, v);
                }
            }
            n.seal();
            if let Some((job, out)) = pending.take() {
                assert!(n.commit_merge(&job, out));
            }
            if let Some(job) = n.background_merge() {
                let out = job.run();
                pending = Some((job, out));
            }
        }
        // Some writes left in the open segment too.
        for id in 4000..4100u32 {
            n.claim(id);
            n.insert(id as i64, id);
        }
        use Bound::*;
        let bounds = [
            (Unbounded, Unbounded),
            (Excluded(0), Unbounded),
            (Included(0), Unbounded),
            (Unbounded, Included(400_000)),
            (Included(-300_000), Excluded(699_999)),
            (Included(2), Included(2)),
            (Excluded(2), Excluded(2)),
            (Included(10), Included(500)),
            (Included(-1_000), Included(600_000)),
            (Included(5), Included(1)),
        ];
        for (lo, hi) in bounds {
            assert_eq!(n.range_single_valued(lo, hi), n.range(lo, hi), "{lo:?}..{hi:?}");
        }
    }

    #[test]
    fn inline_then_bitmap_and_back() {
        let mut n = NumField::default();
        n.insert(10, 5);
        n.insert(10, 5);
        n.insert(10, 3);
        n.insert(20, 9);
        n.insert(-4, 1);
        assert_eq!(n.get(10).iter().collect::<Vec<_>>(), vec![3, 5]);
        assert_eq!(n.range(Included(-4), Excluded(20)).iter().collect::<Vec<_>>(), vec![1, 3, 5]);
        assert_eq!(n.range(Excluded(10), Unbounded).iter().collect::<Vec<_>>(), vec![9]);
        // An array document with two values in the range.
        n.insert(11, 3);
        assert_eq!(n.range(Included(10), Included(11)).iter().collect::<Vec<_>>(), vec![3, 5]);
        n.remove(11, 3);
        for id in 100..130 {
            n.insert(10, id);
        }
        assert!(matches!(n.values[&10], Ids::Many(_)));
        assert_eq!(n.get(10).len(), 32);
        for id in 100..130 {
            n.remove(10, id);
        }
        assert_eq!(n.values[&10], Ids::Few(vec![3, 5].into_boxed_slice()));
        n.remove(10, 5);
        assert_eq!(n.values[&10], Ids::One(3));
        n.remove(10, 3);
        n.remove(20, 1);
        assert_eq!(n.len(), 2);
        assert!(n.get(10).is_empty());
    }
}
