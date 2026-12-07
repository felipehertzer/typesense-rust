//! Compact posting lists: the documents holding one term and the term's offsets in each, as v31
//! `posting_list_t` keeps them (src/posting_list.cpp): ids in ascending order, cut into blocks so a change
//! rewrites one block only.
//!
//! A block holds up to `BLOCK` entries, each `varint(id)` (the block's first id in full, then the gap to
//! the previous id), `varint(number of offsets)` and the offsets as zigzag varints of their differences
//! (offsets are not monotonic: v31 marks the last token with 0 and array elements with a repeated position
//! followed by the element index). The first block lives inside the list, so a term with a single
//! document costs one allocation; the others (and the count) sit behind one pointer, so a list is 40 bytes.

use roaring::RoaringBitmap;

/// Entries per block (v31 `posting_t::MAX_BLOCK_ELEMENTS` is 256; 128 keeps a rewrite small).
pub const BLOCK: usize = 128;

/// Entries between a sealed block's skip pointers: a seek inside such a block passes at most this many entries
/// (v31 keeps each block's ids in an array and binary-searches it; here they are varints between the offsets).
const SKIP: usize = 32;

/// The largest buffer of `PostingList::pack` (a block's place in it is a u32, so at most 4 GiB). A buffer's blocks are
/// held twice while it is filled: 4 GiB buffers raised the first start's peak by that much when the `text` field of
/// 8.85M documents was sealed (23.8 GB), so 1 GiB.
const PACK_BUFFER: usize = 1 << 30;

/// A block written by `save` with a skip trailer carries this bit in its count.
const HAS_SKIPS: u32 = 1 << 31;

#[derive(Debug, Default, Clone)]
struct Block {
    last_id: u32,
    count: u16,
    /// With a skip trailer after the entries (a sealed block's, written by `pack` or `save`): where the entries
    /// end in `data`. 0: none. In the padding `last_id` and `count` leave, so a block stays 32 bytes.
    trailer: u16,
    data: Data,
}

impl PartialEq for Block {
    fn eq(&self, o: &Self) -> bool {
        self.last_id == o.last_id && self.count == o.count && self.entries() == o.entries()
    }
}

impl Eq for Block {}

/// Bytes shared by many blocks: a window of the index snapshot file mapped in memory (D1: the postings of an index
/// loaded from its snapshot live in the page cache, which the kernel can drop and read again, instead of the heap),
/// or the blocks of a sealed segment put together in the heap (`pack`), so a copy of the segment's lists for the
/// next index version copies no bytes.
pub enum Buf {
    Map(memmap2::Mmap),
    Heap(Box<[u8]>),
}

impl std::ops::Deref for Buf {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Buf::Map(m) => m,
            Buf::Heap(b) => b,
        }
    }
}

/// A block's encoded entries: its own bytes in the heap, or a range of a shared buffer. A shared block is copied to
/// its own bytes the first time it changes. The snapshot file is never written in place (a new one is renamed over
/// it, copies are hard links), so a mapping stays what was read.
#[derive(Clone)]
pub enum Data {
    Owned(Vec<u8>),
    /// `len` bytes at `start` of `buf`: 16 bytes, so `Data` stays the size of a `Vec` (24) and a posting list 40.
    Shared {
        buf: std::sync::Arc<Buf>,
        start: u32,
        len: u32,
    },
}

impl Default for Data {
    fn default() -> Self {
        Data::Owned(Vec::new())
    }
}

impl std::ops::Deref for Data {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Data::Owned(v) => v,
            Data::Shared { buf, start, len } => &buf[*start as usize..*start as usize + *len as usize],
        }
    }
}

impl PartialEq for Data {
    fn eq(&self, o: &Self) -> bool {
        **self == **o
    }
}

impl Eq for Data {}

impl std::fmt::Debug for Data {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Data::Owned(v) => write!(f, "Owned({} bytes)", v.len()),
            Data::Shared { len, .. } => write!(f, "Shared({len} bytes)"),
        }
    }
}

impl Data {
    /// The bytes to change, copied to its own first when shared.
    fn make_mut(&mut self) -> &mut Vec<u8> {
        if let Data::Shared { .. } = self {
            *self = Data::Owned(self.to_vec());
        }
        match self {
            Data::Owned(v) => v,
            Data::Shared { .. } => unreachable!("made owned above"),
        }
    }

    fn shrink_to_fit(&mut self) {
        if let Data::Owned(v) = self {
            v.shrink_to_fit();
        }
    }

    /// Heap bytes held of its own (a shared block's are counted with its buffer).
    fn heap_capacity(&self) -> usize {
        match self {
            Data::Owned(v) => v.capacity(),
            Data::Shared { .. } => 0,
        }
    }
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

#[inline]
fn get_varint(data: &[u8], pos: &mut usize) -> u64 {
    let mut v = 0u64;
    let mut shift = 0;
    loop {
        let b = data[*pos];
        *pos += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return v;
        }
        shift += 7;
    }
}

fn zigzag(d: i64) -> u64 {
    ((d << 1) ^ (d >> 63)) as u64
}

fn unzigzag(v: u64) -> i64 {
    ((v >> 1) as i64) ^ -((v & 1) as i64)
}

fn varint_len(v: u64) -> usize {
    (64 - (v | 1).leading_zeros() as usize).div_ceil(7)
}

/// An entry's offsets: their byte length, then each one as a zigzag gap from the one before. The length (not
/// the count) is what lets a seek pass over an entry in one step: inside a block it passes every entry before
/// its target, and a long text field's entries hold dozens of offsets.
fn put_offsets(out: &mut Vec<u8>, offsets: &[u32]) {
    let gaps = || {
        let mut prev = 0i64;
        offsets.iter().map(move |&o| {
            let g = zigzag(i64::from(o) - prev);
            prev = i64::from(o);
            g
        })
    };
    put_varint(out, gaps().map(varint_len).sum::<usize>() as u64);
    for g in gaps() {
        put_varint(out, g);
    }
}

#[inline]
fn get_offsets(data: &[u8], pos: &mut usize, out: &mut Vec<u32>) {
    let len = get_varint(data, pos) as usize;
    let end = *pos + len;
    let mut prev = 0i64;
    while *pos < end {
        prev += unzigzag(get_varint(data, pos));
        out.push(prev as u32);
    }
}

#[inline]
fn skip_offsets(data: &[u8], pos: &mut usize) {
    let len = get_varint(data, pos) as usize;
    *pos += len;
}

impl Block {
    fn encode(entries: &[(u32, Vec<u32>)]) -> Self {
        let mut data = Vec::new();
        let mut prev = 0u32;
        for (i, (id, offs)) in entries.iter().enumerate() {
            put_varint(&mut data, u64::from(if i == 0 { *id } else { id - prev }));
            put_offsets(&mut data, offs);
            prev = *id;
        }
        data.shrink_to_fit();
        Block { last_id: prev, count: entries.len() as u16, trailer: 0, data: Data::Owned(data) }
    }

    /// The encoded entries, without the skip trailer a sealed block carries.
    #[inline]
    fn entries(&self) -> &[u8] {
        if self.trailer == 0 { &self.data } else { &self.data[..usize::from(self.trailer)] }
    }

    /// The skip pointers a block of `count` entries carries: one at every `SKIP`-th entry after the first.
    fn skips(count: u16) -> usize {
        usize::from(count).saturating_sub(1) / SKIP
    }

    /// Skip pointer `k` (from 1): the id of entry `k·SKIP − 1` and where entry `k·SKIP` starts in the entries.
    fn skip(&self, k: usize) -> (u32, usize) {
        let at = usize::from(self.trailer) + (k - 1) * 8;
        let b = &self.data[at..at + 8];
        (u32::from_le_bytes([b[0], b[1], b[2], b[3]]), u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize)
    }

    /// The length of `skip_trailer`'s (0 for None).
    fn skip_trailer_len(&self) -> usize {
        let n = Block::skips(self.count);
        if n == 0 || self.entries().len() > usize::from(u16::MAX) { 0 } else { n * 8 }
    }

    /// The skip trailer of this block's entries; None when it carries no pointers or its entries pass 64 KiB.
    fn skip_trailer(&self) -> Option<Vec<u8>> {
        let n = Block::skips(self.count);
        let entries = self.entries();
        if n == 0 || entries.len() > usize::from(u16::MAX) {
            return None;
        }
        let mut out = Vec::with_capacity(n * 8);
        let (mut pos, mut id) = (0usize, 0u32);
        for i in 0..usize::from(self.count) {
            if i > 0 && i % SKIP == 0 {
                out.extend_from_slice(&id.to_le_bytes());
                out.extend_from_slice(&(pos as u32).to_le_bytes());
            }
            let v = get_varint(entries, &mut pos) as u32;
            id = if i == 0 { v } else { id + v };
            skip_offsets(entries, &mut pos);
        }
        Some(out)
    }

    /// Where a walk to `target` can start: (entries read, the last one's id, position of the next entry). The
    /// latest skip pointer whose id is below `target` (every entry before it is), else the block's start.
    fn start_for(&self, target: u32) -> (usize, u32, usize) {
        if self.trailer == 0 {
            return (0, 0, 0);
        }
        let n = Block::skips(self.count);
        let mut k = 0;
        while k < n && self.skip(k + 1).0 < target {
            k += 1;
        }
        if k == 0 {
            return (0, 0, 0);
        }
        let (id, pos) = self.skip(k);
        (k * SKIP, id, pos)
    }

    /// This block followed by `next` (whose ids all come after this block's) as one block: `next`'s first id,
    /// kept in full, becomes a gap.
    fn joined(&self, next: &Block) -> Block {
        let (a, b) = (self.entries(), next.entries());
        let mut data = Vec::with_capacity(a.len() + b.len());
        data.extend_from_slice(a);
        let mut pos = 0;
        let first = get_varint(b, &mut pos) as u32;
        put_varint(&mut data, u64::from(first - self.last_id));
        data.extend_from_slice(&b[pos..]);
        Block { last_id: next.last_id, count: self.count + next.count, trailer: 0, data: Data::Owned(data) }
    }

    fn decode(&self) -> Vec<(u32, Vec<u32>)> {
        let entries = self.entries();
        let mut out = Vec::with_capacity(usize::from(self.count));
        let mut pos = 0;
        let mut id = 0u32;
        for i in 0..self.count {
            let v = get_varint(entries, &mut pos) as u32;
            id = if i == 0 { v } else { id + v };
            let mut offs = Vec::new();
            get_offsets(entries, &mut pos, &mut offs);
            out.push((id, offs));
        }
        out
    }

    /// Adds an entry after the last one (`id` > `last_id`); a skip trailer goes first.
    fn append(&mut self, id: u32, offsets: &[u32]) {
        let keep = self.entries().len();
        let data = self.data.make_mut();
        data.truncate(keep);
        self.trailer = 0;
        put_varint(data, u64::from(if self.count == 0 { id } else { id - self.last_id }));
        put_offsets(data, offsets);
        self.last_id = id;
        self.count += 1;
        if usize::from(self.count) == BLOCK {
            self.data.shrink_to_fit();
        }
    }

    /// Whether the block holds `id`, its offsets left unread.
    fn has(&self, id: u32) -> bool {
        let entries = self.entries();
        let (from, mut cur, mut pos) = self.start_for(id);
        for i in from..usize::from(self.count) {
            let v = get_varint(entries, &mut pos) as u32;
            cur = if i == 0 { v } else { cur + v };
            if cur >= id {
                return cur == id;
            }
            skip_offsets(entries, &mut pos);
        }
        false
    }

    /// The offsets of `id` into `out`; false when the block does not hold it.
    fn offsets(&self, id: u32, out: &mut Vec<u32>) -> bool {
        let entries = self.entries();
        let (from, mut cur, mut pos) = self.start_for(id);
        for i in from..usize::from(self.count) {
            let v = get_varint(entries, &mut pos) as u32;
            cur = if i == 0 { v } else { cur + v };
            if cur == id {
                get_offsets(entries, &mut pos, out);
                return true;
            }
            if cur > id {
                return false;
            }
            skip_offsets(entries, &mut pos);
        }
        false
    }
}

/// The blocks after the first and the number of entries, for lists longer than one block.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct More {
    blocks: Vec<Block>,
    len: u32,
}

/// The postings of one term.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PostingList {
    first: Block,
    more: Option<Box<More>>,
}

impl PostingList {
    pub fn len(&self) -> usize {
        self.more.as_ref().map_or_else(|| usize::from(self.first.count), |m| m.len as usize)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn rest(&self) -> &[Block] {
        self.more.as_ref().map_or(&[], |m| &m.blocks)
    }

    fn rest_mut(&mut self) -> &mut Vec<Block> {
        &mut self.more.get_or_insert_with(Box::default).blocks
    }

    /// Records the number of entries after a change (only `More` keeps it; without it, it is the first
    /// block's count).
    fn set_len(&mut self, n: usize) {
        match &mut self.more {
            Some(m) if m.blocks.is_empty() => self.more = None,
            Some(m) => m.len = n as u32,
            None => {}
        }
        debug_assert_eq!(self.len(), n);
    }

    #[inline]
    fn num_blocks(&self) -> usize {
        if self.first.count == 0 { 0 } else { 1 + self.rest().len() }
    }

    #[inline]
    fn block(&self, i: usize) -> &Block {
        if i == 0 { &self.first } else { &self.rest()[i - 1] }
    }

    fn block_mut(&mut self, i: usize) -> &mut Block {
        if i == 0 { &mut self.first } else { &mut self.rest_mut()[i - 1] }
    }

    /// The block that holds or would hold `id`: the first whose last id is >= `id` (`num_blocks()` when
    /// `id` is past the end).
    fn block_of(&self, id: u32) -> usize {
        if self.first.count == 0 || self.first.last_id >= id {
            return 0;
        }
        1 + self.rest().partition_point(|b| b.last_id < id)
    }

    /// Adds `id` with `offsets`, or replaces its offsets (v31 `posting_t::upsert`).
    pub fn upsert(&mut self, id: u32, offsets: &[u32]) {
        let n = self.num_blocks();
        if n == 0 {
            self.first = Block::default();
            self.first.append(id, offsets);
            self.first.data.shrink_to_fit();
            self.more = None;
            return;
        }
        let total = self.len();
        let bi = self.block_of(id);
        if bi == n {
            let last = self.block_mut(n - 1);
            if usize::from(last.count) < BLOCK {
                last.append(id, offsets);
            } else {
                // A full block no longer grows: its spare capacity goes (a quarter of the postings' memory while a
                // load appends millions of documents).
                last.data.shrink_to_fit();
                let mut b = Block::default();
                b.append(id, offsets);
                self.rest_mut().push(b);
            }
            self.set_len(total + 1);
            return;
        }
        let mut entries = self.block(bi).decode();
        let added = match entries.binary_search_by_key(&id, |e| e.0) {
            Ok(i) => {
                entries[i].1 = offsets.to_vec();
                0
            }
            Err(i) => {
                entries.insert(i, (id, offsets.to_vec()));
                1
            }
        };
        if entries.len() > BLOCK {
            let right = entries.split_off(entries.len() / 2);
            *self.block_mut(bi) = Block::encode(&entries);
            self.rest_mut().insert(bi, Block::encode(&right));
        } else {
            *self.block_mut(bi) = Block::encode(&entries);
        }
        self.set_len(total + added);
    }

    /// The smallest id.
    pub fn first_id(&self) -> Option<u32> {
        (self.first.count > 0).then(|| get_varint(self.first.entries(), &mut 0) as u32)
    }

    /// The largest id.
    pub fn last_id(&self) -> Option<u32> {
        let n = self.num_blocks();
        (n > 0).then(|| self.block(n - 1).last_id)
    }

    /// Appends every entry of `other`, whose ids all come after this list's (a merge of segments). Its blocks move
    /// as they are (a mapped block stays mapped); a short last block is joined with the next one when both fit in one,
    /// so lists put together a batch at a time keep full blocks.
    pub fn append_list(&mut self, other: PostingList) {
        debug_assert!(match (self.last_id(), other.first_id()) {
            (Some(a), Some(b)) => a < b,
            _ => true,
        });
        let total = self.len() + other.len();
        let PostingList { first, more } = other;
        let rest = more.map(|m| {
            let More { blocks, .. } = *m;
            blocks
        });
        for b in std::iter::once(first).chain(rest.unwrap_or_default()).filter(|b| b.count > 0) {
            let n = self.num_blocks();
            if n == 0 {
                self.first = b;
                continue;
            }
            let last = self.block_mut(n - 1);
            let (a, c) = (usize::from(last.count), usize::from(b.count));
            if a + c <= BLOCK && (a < BLOCK / 2 || c < BLOCK / 2) {
                *last = last.joined(&b);
            } else {
                self.rest_mut().push(b);
            }
        }
        self.set_len(total);
    }

    /// Removes `id`; false when it was not there.
    pub fn remove(&mut self, id: u32) -> bool {
        let n = self.num_blocks();
        let bi = self.block_of(id);
        if bi == n {
            return false;
        }
        let total = self.len();
        let mut entries = self.block(bi).decode();
        let Ok(i) = entries.binary_search_by_key(&id, |e| e.0) else { return false };
        entries.remove(i);
        if !entries.is_empty() {
            *self.block_mut(bi) = Block::encode(&entries);
        } else if bi > 0 {
            self.rest_mut().remove(bi - 1);
        } else if self.rest().is_empty() {
            self.first = Block::default();
        } else {
            self.first = self.rest_mut().remove(0);
        }
        self.set_len(total - 1);
        true
    }

    pub fn contains(&self, id: u32) -> bool {
        let bi = self.block_of(id);
        bi < self.num_blocks() && self.block(bi).has(id)
    }

    /// The offsets of `id`, written into `out` (cleared first); false when the list does not hold it.
    pub fn offsets_into(&self, id: u32, out: &mut Vec<u32>) -> bool {
        out.clear();
        let bi = self.block_of(id);
        bi < self.num_blocks() && self.block(bi).offsets(id, out)
    }

    /// Appends the offsets of `id` to `out`; false when the list does not hold it.
    pub fn append_offsets(&self, id: u32, out: &mut Vec<u32>) -> bool {
        let bi = self.block_of(id);
        bi < self.num_blocks() && self.block(bi).offsets(id, out)
    }

    /// A forward-only reader (v31 `posting_list_t::iterator_t`), for walking documents in ascending order.
    pub fn cursor(&self) -> ListCursor<'_> {
        let done = self.num_blocks() == 0;
        ListCursor {
            list: self,
            block: 0,
            idx: 0,
            pos: 0,
            cur: 0,
            have_cur: false,
            last: if done { 0 } else { self.first.last_id },
            done,
        }
    }

    /// The offsets of `id`.
    pub fn offsets(&self, id: u32) -> Option<Vec<u32>> {
        let mut out = Vec::new();
        self.offsets_into(id, &mut out).then_some(out)
    }

    /// The document ids, ascending.
    pub fn ids(&self) -> Ids<'_> {
        Ids { list: self, block: 0, pos: 0, left: 0, cur: 0 }
    }

    /// Every entry, ascending: the id and its offsets.
    pub fn for_each(&self, mut f: impl FnMut(u32, &[u32])) {
        let mut offs = Vec::new();
        for bi in 0..self.num_blocks() {
            let b = self.block(bi);
            let mut pos = 0;
            let mut id = 0u32;
            let entries = b.entries();
            for i in 0..b.count {
                let v = get_varint(entries, &mut pos) as u32;
                id = if i == 0 { v } else { id + v };
                offs.clear();
                get_offsets(entries, &mut pos, &mut offs);
                f(id, &offs);
            }
        }
    }

    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::persist::*;
        // A block with skip pointers keeps them after its entries (`HAS_SKIPS` in the count).
        let save_block = |w: &mut dyn std::io::Write, b: &Block| -> std::io::Result<()> {
            put_u32(w, b.last_id)?;
            if b.trailer != 0 {
                put_u32(w, u32::from(b.count) | HAS_SKIPS)?;
                return put_bytes(w, &b.data);
            }
            match b.skip_trailer() {
                Some(t) => {
                    put_u32(w, u32::from(b.count) | HAS_SKIPS)?;
                    let mut bytes = Vec::with_capacity(b.data.len() + t.len());
                    bytes.extend_from_slice(&b.data);
                    bytes.extend_from_slice(&t);
                    put_bytes(w, &bytes)
                }
                None => {
                    put_u32(w, u32::from(b.count))?;
                    put_bytes(w, &b.data)
                }
            }
        };
        save_block(w, &self.first)?;
        let rest = self.rest();
        put_u32(w, rest.len() as u32)?;
        for b in rest {
            save_block(w, b)?;
        }
        put_u32(w, self.len() as u32)
    }

    /// A list written by `save`; from a mapped snapshot its blocks stay in the mapping (`Data::Mapped`).
    pub fn load(r: &mut crate::persist::Source<'_>) -> std::io::Result<Self> {
        use crate::persist::*;
        let load_block = |r: &mut Source<'_>| -> std::io::Result<Block> {
            let last_id = get_u32(r)?;
            let raw = get_u32(r)?;
            let count = raw & !HAS_SKIPS;
            if count as usize > BLOCK {
                return Err(bad("posting block too large"));
            }
            let data = r.data()?;
            let mut trailer = 0u16;
            if raw & HAS_SKIPS != 0 {
                let entries = data
                    .len()
                    .checked_sub(Block::skips(count as u16) * 8)
                    .filter(|&n| n > 0 && u16::try_from(n).is_ok());
                trailer = entries.ok_or_else(|| bad("posting block skip trailer"))? as u16;
            }
            Ok(Block { last_id, count: count as u16, trailer, data })
        };
        let first = load_block(r)?;
        let n = get_u32(r)? as usize;
        let blocks = (0..n).map(|_| load_block(r)).collect::<std::io::Result<Vec<_>>>()?;
        let len = get_u32(r)?;
        let more = (!blocks.is_empty()).then(|| Box::new(More { blocks, len }));
        let list = PostingList { first, more };
        if list.len() != len as usize {
            return Err(bad("posting list count"));
        }
        Ok(list)
    }

    /// Releases spare capacity (after a bulk load).
    pub fn shrink_to_fit(&mut self) {
        self.first.data.shrink_to_fit();
        if let Some(m) = &mut self.more {
            if let Some(b) = m.blocks.last_mut() {
                b.data.shrink_to_fit();
            }
            m.blocks.shrink_to_fit();
        }
    }

    /// Heap bytes held.
    pub fn heap_bytes(&self) -> usize {
        self.first.data.heap_capacity()
            + self.more.as_ref().map_or(0, |m| {
                std::mem::size_of::<More>()
                    + m.blocks.capacity() * std::mem::size_of::<Block>()
                    + m.blocks.iter().map(|b| b.data.heap_capacity()).sum::<usize>()
            })
    }
}

impl PostingList {
    /// Puts the blocks of `lists` in shared buffers (a sealed segment's): one allocation per up to `PACK_BUFFER` of
    /// blocks instead of one per block, and copies of the lists (the next index version's) share the bytes. Each block
    /// gets its skip pointers. Returns the buffers' size.
    pub fn pack(lists: &mut [PostingList]) -> usize {
        Self::pack_in(lists, PACK_BUFFER)
    }

    /// `pack` with buffers of at most `max` bytes (a block's place in its buffer is a u32). A buffer is filled and
    /// its blocks moved to it before the next one is made, so the blocks are held twice at most one buffer at a time.
    /// (A single buffer for every list, given up past 4 GiB, made a `text` field of 8.8M documents copy all of its
    /// blocks to throw the copy away, and left them without skip pointers.)
    fn pack_in(lists: &mut [PostingList], max: usize) -> usize {
        // A block's bytes in a buffer: its data, and the skip pointers of one that has none yet.
        fn packed_len(b: &Block) -> usize {
            b.data.len() + if b.trailer == 0 { b.skip_trailer_len() } else { 0 }
        }
        // The blocks from (list, block) `from` to `to` (excluded), in order.
        fn each(lists: &mut [PostingList], from: (usize, usize), to: (usize, usize), mut f: impl FnMut(&mut Block)) {
            let (mut li, mut bi) = from;
            while (li, bi) < to {
                if bi == lists[li].num_blocks() {
                    (li, bi) = (li + 1, 0);
                    continue;
                }
                f(lists[li].block_mut(bi));
                bi += 1;
            }
        }
        let mut total = 0;
        let mut from = (0usize, 0usize);
        while from.0 < lists.len() {
            // The blocks that fit in one buffer.
            let (mut to, mut size) = (from, 0usize);
            while to.0 < lists.len() {
                if to.1 == lists[to.0].num_blocks() {
                    to = (to.0 + 1, 0);
                    continue;
                }
                let n = packed_len(lists[to.0].block(to.1));
                if size > 0 && size + n > max {
                    break;
                }
                size += n;
                to.1 += 1;
            }
            if size == 0 {
                break;
            }
            let mut bytes = Vec::with_capacity(size);
            let mut spans: Vec<(u32, u16)> = Vec::new();
            each(lists, from, to, |b| {
                let start = bytes.len();
                bytes.extend_from_slice(&b.data);
                let mut trailer = b.trailer;
                if trailer == 0
                    && let Some(t) = b.skip_trailer()
                {
                    trailer = b.data.len() as u16;
                    bytes.extend_from_slice(&t);
                }
                spans.push(((bytes.len() - start) as u32, trailer));
            });
            debug_assert_eq!(bytes.len(), size);
            let buf = std::sync::Arc::new(Buf::Heap(bytes.into_boxed_slice()));
            let mut at = 0u32;
            let mut spans = spans.into_iter();
            each(lists, from, to, |b| {
                let (len, trailer) = spans.next().expect("a span per block");
                b.trailer = trailer;
                b.data = Data::Shared { buf: buf.clone(), start: at, len };
                at += len;
            });
            total += size;
            from = to;
            // The group's old blocks are freed: their pages go back before the next buffer is made.
            if from.0 < lists.len() {
                crate::purge_memory();
            }
        }
        for l in lists.iter_mut() {
            if let Some(m) = &mut l.more {
                m.blocks.shrink_to_fit();
            }
        }
        total
    }
}

/// A position in one posting list that only moves forward.
pub struct ListCursor<'a> {
    list: &'a PostingList,
    block: usize,
    /// Entries of the current block read so far.
    idx: u16,
    /// With `have_cur`, where the current entry's offsets start; else where the next entry starts.
    pos: usize,
    cur: u32,
    have_cur: bool,
    /// The current block's last id, and whether the list is passed: kept here so a seek that stays in the block, or
    /// finds the list done, reads only the cursor (the list's block count and blocks sit behind two pointers, and a
    /// search seeks every candidate in every token's cursor).
    last: u32,
    done: bool,
}

impl ListCursor<'_> {
    /// Moves to the first entry with an id >= `target` (never backwards); true when that entry is
    /// `target`.
    pub fn seek(&mut self, target: u32) -> bool {
        if self.have_cur && self.cur >= target {
            return self.cur == target;
        }
        if self.done {
            return false;
        }
        if self.last < target {
            self.block = self.list.block_of(target);
            self.idx = 0;
            self.pos = 0;
            self.have_cur = false;
            if self.block == self.list.num_blocks() {
                self.done = true;
                return false;
            }
            self.last = self.list.block(self.block).last_id;
        }
        // This block's last id is >= target, so the walk ends in it: its bytes are looked up once, the walk starts at
        // the latest skip pointer below the target when that is ahead of the cursor, and the entries before the target
        // are passed over in a tight loop (a seek's whole cost on long lists).
        let b = self.list.block(self.block);
        let data = b.entries();
        let (mut pos, mut idx, mut cur) = (self.pos, self.idx, self.cur);
        let (from, skip_id, skip_pos) = b.start_for(target);
        if from > 0 && from >= usize::from(idx) {
            (pos, idx, cur) = (skip_pos, from as u16, skip_id);
        } else if self.have_cur {
            skip_offsets(data, &mut pos);
        }
        loop {
            let v = get_varint(data, &mut pos) as u32;
            cur = if idx == 0 { v } else { cur + v };
            idx += 1;
            if cur >= target {
                break;
            }
            skip_offsets(data, &mut pos);
        }
        (self.pos, self.idx, self.cur, self.have_cur) = (pos, idx, cur, true);
        cur == target
    }

    /// Appends the current entry's offsets to `out` (after a `seek` that returned true).
    #[inline]
    pub fn append_offsets(&self, out: &mut Vec<u32>) {
        if self.have_cur {
            let mut pos = self.pos;
            get_offsets(self.list.block(self.block).entries(), &mut pos, out);
        }
    }

    /// Moves to the entry after the current one (the cursor on an entry: after a `seek` that stopped on one); its id,
    /// None past the end. A walk entry by entry reads each id and skips each offsets once, without the block lookup and
    /// skip pointers of a `seek`.
    #[inline]
    pub fn step(&mut self) -> Option<u32> {
        if self.done || !self.have_cur {
            return None;
        }
        let b = self.list.block(self.block);
        if self.idx < b.count {
            let data = b.entries();
            let mut pos = self.pos;
            skip_offsets(data, &mut pos);
            self.cur += get_varint(data, &mut pos) as u32;
            self.idx += 1;
            self.pos = pos;
            return Some(self.cur);
        }
        self.block += 1;
        if self.block == self.list.num_blocks() {
            self.done = true;
            return None;
        }
        let b = self.list.block(self.block);
        let mut pos = 0;
        self.cur = get_varint(b.entries(), &mut pos) as u32;
        (self.idx, self.pos, self.last) = (1, pos, b.last_id);
        Some(self.cur)
    }

    /// The id of the entry a `seek` stopped on (the first >= its target), None past the end.
    #[inline]
    pub fn current(&self) -> Option<u32> {
        (self.have_cur && !self.done).then_some(self.cur)
    }

    /// Moves to the first entry with an id >= `target` that `live` keeps and answers its id, None past the end.
    fn seek_live(&mut self, mut target: u32, deleted: Option<&RoaringBitmap>) -> Option<u32> {
        loop {
            self.seek(target);
            let id = self.current()?;
            if deleted.is_none_or(|d| !d.contains(id)) {
                return Some(id);
            }
            target = id.checked_add(1)?;
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// A term's postings across the segments of a text field (D1)

/// One segment's postings of a term: the list, the documents deleted from that segment since it froze, and how many
/// of this list's documents are among them (so the term's live count needs no scan).
#[derive(Clone, Copy, Debug)]
pub struct Part<'a> {
    pub list: &'a PostingList,
    pub deleted: Option<&'a RoaringBitmap>,
    pub dead: u32,
}

impl Part<'_> {
    #[inline]
    fn live(&self, id: u32) -> bool {
        self.deleted.is_none_or(|d| !d.contains(id))
    }

    pub fn live_len(&self) -> usize {
        self.list.len().saturating_sub(self.dead as usize)
    }

    /// Whether it holds a live entry: its count says so, or, when the count says none, an entry does. The count is
    /// exact while each removal names the terms the document was indexed under (`TextField::remove_docs`); were it
    /// ever too high, a live document would still be found.
    pub fn has_live(&self) -> bool {
        self.live_len() > 0 || self.list.ids().any(|id| self.live(id))
    }

    /// Each live entry, ids ascending.
    fn for_each_live(&self, mut f: impl FnMut(u32, &[u32])) {
        self.list.for_each(|id, offs| {
            if self.live(id) {
                f(id, offs);
            }
        });
    }
}

/// A term's postings: the parts of the segments that hold it, each document's entry in at most one of them alive
/// (an update deletes the document from the segment it was in and writes it again to the open one). Read through
/// as one list: ids ascending, the deleted entries left out.
#[derive(Clone, Debug)]
pub struct Postings<'a> {
    parts: PartsOf<'a>,
}

#[derive(Clone, Debug)]
enum PartsOf<'a> {
    One(Part<'a>),
    /// Two or more, ascending by first id, each with its id range. New documents get higher ids, so a term's parts
    /// are mostly runs of ids that do not cross (an updated document's id, written again to the open segment, is
    /// where they do): a reader takes a part's run in one go and turns to the others only at their range.
    Many(Vec<Ranged<'a>>),
}

/// A part with its smallest and largest id (deleted entries included).
#[derive(Clone, Copy, Debug)]
struct Ranged<'a> {
    part: Part<'a>,
    first: u32,
    last: u32,
}

impl Ranged<'_> {
    #[inline]
    fn holds(&self, id: u32) -> bool {
        self.first <= id && id <= self.last
    }
}

impl<'a> Postings<'a> {
    /// One list, nothing deleted.
    pub fn single(list: &'a PostingList) -> Self {
        Postings { parts: PartsOf::One(Part { list, deleted: None, dead: 0 }) }
    }

    /// The parts that hold any entry; None when there is none.
    pub fn from_parts(mut parts: Vec<Part<'a>>) -> Option<Self> {
        parts.retain(Part::has_live);
        match parts.len() {
            0 => None,
            1 => Some(Postings { parts: PartsOf::One(parts[0]) }),
            _ => {
                let mut v: Vec<Ranged<'a>> = parts
                    .into_iter()
                    .map(|part| Ranged {
                        part,
                        first: part.list.first_id().unwrap_or(0),
                        last: part.list.last_id().unwrap_or(0),
                    })
                    .collect();
                v.sort_by_key(|r| r.first);
                Some(Postings { parts: PartsOf::Many(v) })
            }
        }
    }

    fn each_part(&self) -> impl Iterator<Item = &Part<'a>> {
        let (one, many) = match &self.parts {
            PartsOf::One(p) => (Some(p), &[][..]),
            PartsOf::Many(v) => (None, &v[..]),
        };
        one.into_iter().chain(many.iter().map(|r| &r.part))
    }

    /// Whether `f` holds for a part whose id range holds `id` and in which `id` is not deleted.
    #[inline]
    fn any_holding(&self, id: u32, mut f: impl FnMut(&Part<'a>) -> bool) -> bool {
        match &self.parts {
            PartsOf::One(p) => p.live(id) && f(p),
            PartsOf::Many(v) => v.iter().any(|r| r.holds(id) && r.part.live(id) && f(&r.part)),
        }
    }

    /// The documents alive in it.
    pub fn len(&self) -> usize {
        self.each_part().map(Part::live_len).sum()
    }

    /// The smallest and largest ids its parts hold (deleted entries included: bounds, not the live ids).
    pub fn id_bounds(&self) -> Option<(u32, u32)> {
        match &self.parts {
            PartsOf::One(p) => Some((p.list.first_id()?, p.list.last_id()?)),
            PartsOf::Many(v) => Some((v[0].first, v.iter().map(|r| r.last).max()?)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains(&self, id: u32) -> bool {
        self.any_holding(id, |p| p.list.contains(id))
    }

    /// The offsets of `id`, written into `out` (cleared first); false when it holds no live entry for `id`.
    pub fn offsets_into(&self, id: u32, out: &mut Vec<u32>) -> bool {
        out.clear();
        self.any_holding(id, |p| p.list.offsets_into(id, out))
    }

    pub fn append_offsets(&self, id: u32, out: &mut Vec<u32>) -> bool {
        self.any_holding(id, |p| p.list.append_offsets(id, out))
    }

    pub fn offsets(&self, id: u32) -> Option<Vec<u32>> {
        let mut out = Vec::new();
        self.offsets_into(id, &mut out).then_some(out)
    }

    pub fn cursor(&self) -> Cursor<'a> {
        match &self.parts {
            PartsOf::One(p) => Cursor::One(p.list.cursor(), p.deleted),
            PartsOf::Many(v) => Cursor::Many(ManyCursor {
                parts: v
                    .iter()
                    .map(|r| PartCursor {
                        c: r.part.list.cursor(),
                        deleted: r.part.deleted,
                        first: r.first,
                        last: r.last,
                    })
                    .collect(),
                hit: 0,
                others: 0,
            }),
        }
    }

    /// The live ids, ascending.
    pub fn ids(&self) -> LiveIds<'a> {
        match &self.parts {
            PartsOf::One(p) if p.deleted.is_none() => LiveIds::Plain(p.list.ids()),
            PartsOf::One(p) => LiveIds::Merged(MergedIds::new(std::slice::from_ref(p).iter())),
            PartsOf::Many(v) => LiveIds::Merged(MergedIds::new(v.iter().map(|r| &r.part))),
        }
    }

    /// Each live entry, ids ascending.
    pub fn for_each(&self, mut f: impl FnMut(u32, &[u32])) {
        match &self.parts {
            PartsOf::One(p) => p.for_each_live(f),
            // Runs that do not cross: each part's entries in one pass, in turn.
            PartsOf::Many(v) if v.windows(2).all(|w| w[0].last < w[1].first) => {
                for r in v {
                    r.part.for_each_live(&mut f);
                }
            }
            PartsOf::Many(_) => {
                let mut c = self.cursor();
                let mut offs = Vec::new();
                let mut at = c.seek_next(0);
                while let Some(id) = at {
                    offs.clear();
                    c.append_offsets(&mut offs);
                    f(id, &offs);
                    at = c.next_after(id);
                }
            }
        }
    }

    pub fn heap_bytes(&self) -> usize {
        self.each_part().map(|p| p.list.heap_bytes()).sum()
    }
}

/// A position in a term's postings that only moves forward.
pub enum Cursor<'a> {
    One(ListCursor<'a>, Option<&'a RoaringBitmap>),
    Many(ManyCursor<'a>),
}

/// A cursor over two or more parts.
pub struct ManyCursor<'a> {
    /// Ascending by first id.
    parts: Vec<PartCursor<'a>>,
    /// The part the last true `seek` or `seek_next` found its id in.
    hit: usize,
    /// No other part holds a live id below this from the last `seek_next`'s target on (0 after a `seek`: not known),
    /// so `next_after` steps the hit part while under it.
    others: u64,
}

struct PartCursor<'a> {
    c: ListCursor<'a>,
    deleted: Option<&'a RoaringBitmap>,
    first: u32,
    last: u32,
}

impl PartCursor<'_> {
    /// Whether the part holds a live entry for `target` (the cursor moved to it); a part whose id range leaves
    /// `target` out is not read.
    #[inline]
    fn find(&mut self, target: u32) -> bool {
        self.first <= target
            && target <= self.last
            && self.c.seek(target)
            && self.deleted.is_none_or(|d| !d.contains(target))
    }
}

impl ManyCursor<'_> {
    fn seek(&mut self, target: u32) -> bool {
        self.others = 0;
        // The part that held the last id first: the next one is usually there. An id is live in one part at most, so
        // the order finds the same entry, and a part passed over now catches up on a later seek.
        if self.parts[self.hit].find(target) {
            return true;
        }
        let hit = self.hit;
        for (i, p) in self.parts.iter_mut().enumerate() {
            if i != hit && p.find(target) {
                self.hit = i;
                return true;
            }
        }
        false
    }

    fn seek_next(&mut self, target: u32) -> Option<u32> {
        let mut best: Option<(u32, usize)> = None;
        let mut others = u64::MAX;
        for (i, p) in self.parts.iter_mut().enumerate() {
            if p.last < target {
                continue;
            }
            // The parts from here on start past the best: none holds an id below it, and the first of them none
            // below its first id.
            if let Some((b, _)) = best
                && p.first > b
            {
                others = others.min(u64::from(p.first));
                break;
            }
            let Some(id) = p.c.seek_live(target, p.deleted) else { continue };
            match best {
                Some((b, _)) if id >= b => others = others.min(u64::from(id)),
                Some((b, _)) => {
                    others = others.min(u64::from(b));
                    best = Some((id, i));
                }
                None => best = Some((id, i)),
            }
        }
        let (id, i) = best?;
        (self.hit, self.others) = (i, others);
        Some(id)
    }

    #[inline]
    fn next_after(&mut self, d: u32) -> Option<u32> {
        let p = &mut self.parts[self.hit];
        while let Some(id) = p.c.step() {
            if u64::from(id) >= self.others {
                break;
            }
            if p.deleted.is_none_or(|x| !x.contains(id)) {
                return Some(id);
            }
        }
        // Past the others' bound, or the part is done: the parts are sought (the hit part's cursor, already on its
        // next entry or done, answers it again without reading).
        self.seek_next(d.checked_add(1)?)
    }
}

impl Cursor<'_> {
    /// Moves to `target` (never backwards); true when a live entry for it is there.
    pub fn seek(&mut self, target: u32) -> bool {
        match self {
            Cursor::One(c, d) => c.seek(target) && d.is_none_or(|d| !d.contains(target)),
            Cursor::Many(m) => m.seek(target),
        }
    }

    /// Appends the offsets of the entry the last true `seek` (or `seek_next`) found.
    #[inline]
    pub fn append_offsets(&self, out: &mut Vec<u32>) {
        match self {
            Cursor::One(c, _) => c.append_offsets(out),
            Cursor::Many(m) => m.parts[m.hit].c.append_offsets(out),
        }
    }

    /// The next live entry after `d`'s, the cursor being on it (a true `seek(d)` or `seek_next` that answered `d`):
    /// its id, None past the end. Steps the part `d` is in while no other part can hold the next id.
    #[inline]
    pub fn next_after(&mut self, d: u32) -> Option<u32> {
        match self {
            Cursor::One(c, deleted) => loop {
                let id = c.step()?;
                if deleted.is_none_or(|x| !x.contains(id)) {
                    return Some(id);
                }
            },
            Cursor::Many(m) => m.next_after(d),
        }
    }

    /// Moves to the first live entry with an id >= `target` (never backwards) and answers its id, None past the end;
    /// `append_offsets` then reads that entry. Walking a list by `seek_next(last + 1)` reads each entry once, and
    /// skips whole blocks to a far target.
    pub fn seek_next(&mut self, target: u32) -> Option<u32> {
        match self {
            Cursor::One(c, d) => c.seek_live(target, *d),
            Cursor::Many(m) => m.seek_next(target),
        }
    }
}

/// The live ids of a term's postings, ascending.
pub enum LiveIds<'a> {
    Plain(Ids<'a>),
    Merged(MergedIds<'a>),
}

impl Iterator for LiveIds<'_> {
    type Item = u32;

    #[inline]
    fn next(&mut self) -> Option<u32> {
        match self {
            LiveIds::Plain(i) => i.next(),
            LiveIds::Merged(m) => m.next(),
        }
    }
}

/// The live ids of parts (or of one part with deletions), ascending: a part's ids are read in a run while they stay
/// at or below the other parts' next ids, and only past that do the parts' next ids decide where the walk goes.
pub struct MergedIds<'a> {
    runs: Vec<Run<'a>>,
    /// The part being read.
    at: usize,
    /// The smallest next id of the other parts (u64::MAX when they are done).
    bound: u64,
}

struct Run<'a> {
    ids: Ids<'a>,
    deleted: Option<&'a RoaringBitmap>,
    /// The next id, read but not yet given (always set for a part not being read, unless it is done).
    head: Option<u32>,
}

impl<'a> MergedIds<'a> {
    fn new<'p>(parts: impl Iterator<Item = &'p Part<'a>>) -> Self
    where
        'a: 'p,
    {
        let mut runs: Vec<Run<'a>> = parts.map(|p| Run { ids: p.list.ids(), deleted: p.deleted, head: None }).collect();
        for r in runs.iter_mut().skip(1) {
            r.head = r.ids.next();
        }
        let bound = runs.iter().skip(1).filter_map(|r| r.head).min().map_or(u64::MAX, u64::from);
        MergedIds { runs, at: 0, bound }
    }
}

impl Iterator for MergedIds<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        loop {
            let r = &mut self.runs[self.at];
            match r.ids.next() {
                // An id equal to the bound is read here too: the other part's entry for it is read after (one of the
                // two is deleted).
                Some(id) if u64::from(id) <= self.bound => {
                    if r.deleted.is_none_or(|d| !d.contains(id)) {
                        return Some(id);
                    }
                }
                other => {
                    r.head = other;
                    let (at, id) =
                        self.runs.iter().enumerate().filter_map(|(i, r)| r.head.map(|h| (i, h))).min_by_key(|e| e.1)?;
                    self.runs[at].head = None;
                    self.at = at;
                    self.bound = self.runs.iter().filter_map(|r| r.head).min().map_or(u64::MAX, u64::from);
                    if self.runs[at].deleted.is_none_or(|d| !d.contains(id)) {
                        return Some(id);
                    }
                }
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.runs.iter().map(|r| r.ids.list.len()).sum()))
    }
}

/// The documents in every list, ascending, each with the offsets of every list in order (v31
/// `posting_list_t::intersect` + `get_offsets`): `f(id, offsets)`, where `offsets[i]` is from `lists[i]`.
pub fn for_each_common(lists: &[Postings<'_>], mut f: impl FnMut(u32, &[&[u32]])) {
    // One term (a one-token filter value, `type:=online`): its entries in one pass, instead of walking its ids and
    // seeking each in a cursor of the same list (every entry decoded twice).
    if let [only] = lists {
        return only.for_each(|id, offs| f(id, &[offs]));
    }
    let Some(smallest) = (0..lists.len()).min_by_key(|&i| lists[i].len()) else { return };
    walk_common(lists, lists[smallest].ids(), |id, offs| {
        f(id, offs);
        true
    });
}

/// Whether some document is in every list and `pred` holds for its offsets (in `for_each_common`'s layout): the
/// walk stops at the first one. (A check of whether two common words ever meet walked every document they share.)
pub fn any_common(lists: &[Postings<'_>], mut pred: impl FnMut(&[&[u32]]) -> bool) -> bool {
    let Some(smallest) = (0..lists.len()).min_by_key(|&i| lists[i].len()) else { return false };
    !walk_common(lists, lists[smallest].ids(), |_, offs| !pred(offs))
}

/// The documents of `ids` (ascending) that every list holds, each handed to `f` with the lists' offsets in order
/// (`for_each_common`'s layout) until `f` answers false; whether the walk went to the end.
fn walk_common(
    lists: &[Postings<'_>],
    ids: impl Iterator<Item = u32>,
    mut f: impl FnMut(u32, &[&[u32]]) -> bool,
) -> bool {
    let mut cursors: Vec<Cursor<'_>> = lists.iter().map(Postings::cursor).collect();
    let mut flat: Vec<u32> = Vec::new();
    let mut spans: Vec<(usize, usize)> = Vec::with_capacity(lists.len());
    'ids: for id in ids {
        for c in &mut cursors {
            if !c.seek(id) {
                continue 'ids;
            }
        }
        flat.clear();
        spans.clear();
        for c in &cursors {
            let start = flat.len();
            c.append_offsets(&mut flat);
            spans.push((start, flat.len()));
        }
        let mut go_on = true;
        with_spans(&flat, &spans, |offs| go_on = f(id, offs));
        if !go_on {
            return false;
        }
    }
    true
}

/// `f` on the slices of `flat` that `spans` mark, without an allocation for up to 8 of them (one per matching
/// document otherwise: a quarter of a filter's time over millions of documents).
fn with_spans(flat: &[u32], spans: &[(usize, usize)], f: impl FnOnce(&[&[u32]])) {
    const ON_STACK: usize = 8;
    if spans.len() <= ON_STACK {
        let mut offs: [&[u32]; ON_STACK] = [&[]; ON_STACK];
        for (o, &(a, b)) in offs.iter_mut().zip(spans) {
            *o = &flat[a..b];
        }
        f(&offs[..spans.len()]);
    } else {
        let offs: Vec<&[u32]> = spans.iter().map(|&(a, b)| &flat[a..b]).collect();
        f(&offs);
    }
}

/// `for_each_common` over the documents of `within` only: walks `within` and seeks each list when it is the
/// smaller side, else walks the smallest list and skips the documents outside `within`.
pub fn for_each_common_in(
    lists: &[Postings<'_>],
    within: Option<&roaring::RoaringBitmap>,
    mut f: impl FnMut(u32, &[&[u32]]),
) {
    let Some(w) = within else { return for_each_common(lists, f) };
    let Some(smallest) = (0..lists.len()).min_by_key(|&i| lists[i].len()) else { return };
    if (w.len() as usize) >= lists[smallest].len() {
        return for_each_common(lists, |id, offs| {
            if w.contains(id) {
                f(id, offs);
            }
        });
    }
    walk_common(lists, w.iter(), |id, offs| {
        f(id, offs);
        true
    });
}

/// The documents in every list, ascending, without their offsets (a match that needs no positions):
/// `for_each_common_in` minus the offsets.
pub fn for_each_common_id_in(lists: &[Postings<'_>], within: Option<&roaring::RoaringBitmap>, mut f: impl FnMut(u32)) {
    let Some(smallest) = (0..lists.len()).min_by_key(|&i| lists[i].len()) else { return };
    let mut cursors: Vec<Cursor<'_>> =
        lists.iter().enumerate().filter(|(i, _)| *i != smallest).map(|(_, l)| l.cursor()).collect();
    let mut each = |id: u32| {
        if cursors.iter_mut().all(|c| c.seek(id)) {
            f(id);
        }
    };
    match within {
        Some(w) if (w.len() as usize) < lists[smallest].len() => {
            let mut own = lists[smallest].cursor();
            for id in w {
                if own.seek(id) {
                    each(id);
                }
            }
        }
        Some(w) => lists[smallest].ids().filter(|id| w.contains(*id)).for_each(each),
        None => lists[smallest].ids().for_each(each),
    }
}

/// Ascending ids of a posting list.
pub struct Ids<'a> {
    list: &'a PostingList,
    block: usize,
    pos: usize,
    left: u16,
    cur: u32,
}

impl Iterator for Ids<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        loop {
            if self.left > 0 {
                let b = self.list.block(self.block - 1);
                let first = self.left == b.count;
                let entries = b.entries();
                let v = get_varint(entries, &mut self.pos) as u32;
                self.cur = if first { v } else { self.cur + v };
                skip_offsets(entries, &mut self.pos);
                self.left -= 1;
                return Some(self.cur);
            }
            if self.block >= self.list.num_blocks() {
                return None;
            }
            self.left = self.list.block(self.block).count;
            self.block += 1;
            self.pos = 0;
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.list.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn check(list: &PostingList, model: &BTreeMap<u32, Vec<u32>>) {
        assert_eq!(list.len(), model.len());
        assert_eq!(list.ids().collect::<Vec<_>>(), model.keys().copied().collect::<Vec<_>>());
        let mut seen = Vec::new();
        list.for_each(|id, offs| seen.push((id, offs.to_vec())));
        assert_eq!(seen, model.iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>());
        for (id, offs) in model {
            assert_eq!(list.offsets(*id).as_ref(), Some(offs));
            assert!(list.contains(*id));
        }
        // The ids next to each entry, and both ends of the range.
        for id in model.keys().flat_map(|&id| [id.saturating_sub(1), id + 1]).chain([0, u32::MAX]) {
            assert_eq!(list.contains(id), model.contains_key(&id), "contains {id}");
        }
    }

    #[test]
    fn matches_a_map_under_random_changes() {
        // xorshift, so the test needs no crate and repeats exactly.
        let mut rnd = crate::xorshift(0x9E37_79B9_7F4A_7C15u64);
        let mut list = PostingList::default();
        let mut model: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        // Appends, as a load writes them.
        for id in (0..2000u32).map(|i| i * 3 + 1) {
            let offs: Vec<u32> = (0..rnd(6)).map(|_| rnd(5000) as u32).collect();
            list.upsert(id, &offs);
            model.insert(id, offs);
        }
        check(&list, &model);
        // Updates, inserts in the middle and removes.
        for _ in 0..5000 {
            let id = rnd(7000) as u32;
            match rnd(3) {
                0 => {
                    assert_eq!(list.remove(id), model.remove(&id).is_some());
                }
                _ => {
                    let offs: Vec<u32> = (0..rnd(4)).map(|_| if rnd(4) == 0 { 0 } else { rnd(70000) as u32 }).collect();
                    list.upsert(id, &offs);
                    model.insert(id, offs);
                }
            }
        }
        check(&list, &model);
        assert!(!list.contains(7001));
        for id in model.keys().copied().collect::<Vec<_>>() {
            assert!(list.remove(id));
        }
        assert!(list.is_empty());
        assert_eq!(list.ids().count(), 0);
        list.upsert(5, &[1, 0]);
        assert_eq!(list.offsets(5), Some(vec![1, 0]));
    }

    #[test]
    fn cursors_and_common_documents() {
        let mut a = PostingList::default();
        let mut b = PostingList::default();
        for id in 0..1000u32 {
            a.upsert(id * 2, &[id, 0]);
            if id % 3 == 0 {
                b.upsert(id * 2, &[id + 1]);
            }
            b.upsert(id * 2 + 1, &[7]);
        }
        let mut c = a.cursor();
        assert!(c.seek(0));
        assert!(!c.seek(1));
        assert!(c.seek(1500));
        let mut out = Vec::new();
        c.append_offsets(&mut out);
        assert_eq!(out, vec![750, 0]);
        assert!(!c.seek(5000));
        let mut seen = Vec::new();
        for_each_common(&[Postings::single(&a), Postings::single(&b)], |id, offs| {
            seen.push((id, offs[0].to_vec(), offs[1].to_vec()));
        });
        assert_eq!(seen.len(), 334);
        assert_eq!(seen[1], (6, vec![3, 0], vec![4]));
    }

    #[test]
    fn a_cursor_seeks_like_a_search_of_the_sorted_ids() {
        let mut rnd = crate::xorshift(0x2545_F491_4F6C_DD1Du64);
        let mut list = PostingList::default();
        let mut model: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for _ in 0..3000 {
            let id = rnd(20_000) as u32;
            let offs: Vec<u32> = (0..rnd(40)).map(|_| rnd(100_000) as u32).collect();
            list.upsert(id, &offs);
            model.insert(id, offs);
        }
        for _ in 0..300 {
            let mut c = list.cursor();
            let mut target = rnd(50) as u32;
            while target < 20_100 {
                let want = model.range(target..).next();
                assert_eq!(c.seek(target), want.is_some_and(|(k, _)| *k == target), "seek {target}");
                if let Some((&k, offs)) = want.filter(|(k, _)| **k == target) {
                    let mut out = Vec::new();
                    c.append_offsets(&mut out);
                    assert_eq!((k, &out), (target, offs));
                }
                // Mostly short steps (inside a block), now and then long ones (past blocks) or none.
                target += [0, 1, 3, 17, 150, 2000][rnd(6) as usize];
            }
            assert!(!c.seek(u32::MAX));
        }
    }

    /// `seek_next` finds the next live entry, whatever the step, in a term's postings of two parts with entries
    /// deleted from each (an id lives in one part at most).
    #[test]
    fn seek_next_finds_the_next_live_entry() {
        let mut rnd = crate::xorshift(0x1234_5678_9ABC_DEF1u64);
        let (mut a, mut b) = (PostingList::default(), PostingList::default());
        let (mut da, mut db) = (RoaringBitmap::new(), RoaringBitmap::new());
        let mut live: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for id in 0..30_000u32 {
            if rnd(3) != 0 {
                continue;
            }
            let offs = vec![id % 97 + 1, 0];
            // Written to the old part, then maybe updated (deleted there, written to the new one) or deleted.
            a.upsert(id, &offs);
            match rnd(4) {
                0 => {
                    da.insert(id);
                    b.upsert(id, &[id % 89 + 1]);
                    live.insert(id, vec![id % 89 + 1]);
                }
                1 => {
                    da.insert(id);
                }
                _ => {
                    live.insert(id, offs);
                }
            }
        }
        for id in 30_000..31_000u32 {
            b.upsert(id, &[1]);
            if id % 7 == 0 {
                db.insert(id);
            } else {
                live.insert(id, vec![1]);
            }
        }
        let parts = vec![
            Part { list: &a, deleted: Some(&da), dead: da.len() as u32 },
            Part { list: &b, deleted: Some(&db), dead: db.len() as u32 },
        ];
        let p = Postings::from_parts(parts).expect("live entries");
        // A walk by `seek_next(last + 1)` reads every live entry once, in order, with its offsets.
        let (mut c, mut walked, mut at) = (p.cursor(), Vec::new(), 0u32);
        while let Some(id) = c.seek_next(at) {
            let mut out = Vec::new();
            c.append_offsets(&mut out);
            walked.push((id, out));
            at = id + 1;
        }
        assert_eq!(walked, live.iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>());
        // So does a walk by `next_after`, over the two parts and over one part with deletions.
        let mut c = p.cursor();
        let (mut stepped, mut at) = (Vec::new(), c.seek_next(0));
        while let Some(id) = at {
            let mut out = Vec::new();
            c.append_offsets(&mut out);
            stepped.push((id, out));
            at = c.next_after(id);
        }
        assert_eq!(stepped, walked);
        let one = Postings::from_parts(vec![Part { list: &a, deleted: Some(&da), dead: da.len() as u32 }])
            .expect("live entries");
        let mut c = one.cursor();
        let (mut ids, mut at) = (Vec::new(), c.seek_next(0));
        while let Some(id) = at {
            ids.push(id);
            at = c.next_after(id);
        }
        let want: Vec<u32> = a.ids().filter(|id| !da.contains(*id)).collect();
        assert!(want.len() > 1000 && a.num_blocks() > 4);
        assert_eq!(ids, want);
        // Steps of any size answer the first live id at or after the target.
        for _ in 0..50 {
            let (mut c, mut target) = (p.cursor(), rnd(30) as u32);
            while target < 31_100 {
                let want = live.range(target..).next().map(|(k, _)| *k);
                assert_eq!(c.seek_next(target), want, "target {target}");
                target += [0, 1, 5, 64, 900, 7000][rnd(6) as usize];
            }
        }
    }

    #[test]
    fn an_entry_records_the_byte_length_of_its_offsets() {
        for offs in [vec![], vec![0], vec![5, 3, 200_000, 0, u32::MAX], (0..300).map(|i| i * 97).collect()] {
            let mut data = Vec::new();
            put_offsets(&mut data, &offs);
            data.push(0xAA);
            let (mut a, mut b, mut out) = (0, 0, Vec::new());
            get_offsets(&data, &mut a, &mut out);
            skip_offsets(&data, &mut b);
            assert_eq!((out, a, b), (offs.clone(), data.len() - 1, data.len() - 1));
        }
        assert_eq!([0, 127, 128, 16_383, 16_384, u64::MAX].map(varint_len), [1, 1, 2, 2, 3, 10]);
    }

    /// Random seeks against the model, from short steps inside a block to long ones past blocks.
    fn seeks_like_the_model(list: &PostingList, model: &BTreeMap<u32, Vec<u32>>, rnd: &mut impl FnMut(u64) -> u64) {
        for _ in 0..200 {
            let mut c = list.cursor();
            let mut target = rnd(50) as u32;
            while target < 20_100 {
                let want = model.range(target..).next();
                assert_eq!(c.seek(target), want.is_some_and(|(k, _)| *k == target), "seek {target}");
                if let Some((_, offs)) = want.filter(|(k, _)| **k == target) {
                    let mut out = Vec::new();
                    c.append_offsets(&mut out);
                    assert_eq!(&out, offs);
                }
                target += [0, 1, 3, 17, 40, 150, 2000][rnd(7) as usize];
            }
        }
    }

    /// Sealed blocks (packed, or saved and loaded) carry skip pointers: every read and seek gives what the model holds,
    /// the pointers are used, and changes after sealing (appends, updates, removes, joins) drop them as needed.
    #[test]
    fn sealed_blocks_skip_and_still_change() {
        let mut rnd = crate::xorshift(0x1234_5678_9ABC_DEF1u64);
        let mut list = PostingList::default();
        let mut model: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for _ in 0..4000 {
            let id = rnd(20_000) as u32;
            let offs: Vec<u32> = (0..rnd(30)).map(|_| rnd(100_000) as u32).collect();
            list.upsert(id, &offs);
            model.insert(id, offs);
        }
        let mut packed = [list.clone()];
        assert!(PostingList::pack(&mut packed) > 0);
        let [packed] = packed;
        let with_skips = |l: &PostingList| (0..l.num_blocks()).filter(|&i| l.block(i).trailer != 0).count();
        assert!(with_skips(&packed) > 0 && with_skips(&list) == 0);
        assert_eq!(packed, list);
        let mut saved = Vec::new();
        list.save(&mut saved).unwrap();
        let loaded = PostingList::load(&mut crate::persist::Source::stream(&mut saved.as_slice())).unwrap();
        assert_eq!(with_skips(&loaded), with_skips(&packed));
        let mut again = Vec::new();
        loaded.save(&mut again).unwrap();
        assert_eq!(again, saved, "a loaded block writes its pointers as read");
        for l in [&packed, &loaded] {
            check(l, &model);
            seeks_like_the_model(l, &model, &mut rnd);
            // A skip lands where the walk from the block's start would.
            for i in 0..l.num_blocks() {
                let b = l.block(i);
                for k in 1..=if b.trailer == 0 { 0 } else { Block::skips(b.count) } {
                    let (id, pos) = b.skip(k);
                    let mut p = 0;
                    let mut cur = 0;
                    for e in 0..k * SKIP {
                        let v = get_varint(b.entries(), &mut p) as u32;
                        cur = if e == 0 { v } else { cur + v };
                        skip_offsets(b.entries(), &mut p);
                    }
                    assert_eq!((id, pos), (cur, p));
                }
            }
        }
        // Changes on sealed lists: appends past the end, updates and inserts in the middle, removes.
        let (mut a, mut m) = (loaded.clone(), model.clone());
        for step in 0..3000u32 {
            let id = if step % 3 == 0 { 20_000 + step } else { rnd(20_000) as u32 };
            if rnd(4) == 0 {
                assert_eq!(a.remove(id), m.remove(&id).is_some());
            } else {
                let offs: Vec<u32> = (0..rnd(5)).map(|_| rnd(9_000) as u32).collect();
                a.upsert(id, &offs);
                m.insert(id, offs);
            }
        }
        check(&a, &m);
        seeks_like_the_model(&a, &m, &mut rnd);
        // Joins: a sealed list followed by another, short blocks put together.
        let (low, high): (BTreeMap<u32, Vec<u32>>, BTreeMap<u32, Vec<u32>>) =
            model.iter().map(|(k, v)| (*k, v.clone())).partition(|(k, _)| *k < 9_990);
        let build = |m: &BTreeMap<u32, Vec<u32>>| {
            let mut l = PostingList::default();
            for (k, v) in m {
                l.upsert(*k, v);
            }
            let mut p = [l];
            PostingList::pack(&mut p);
            let [l] = p;
            l
        };
        let mut joined = build(&low);
        joined.append_list(build(&high));
        check(&joined, &model);
        seeks_like_the_model(&joined, &model, &mut rnd);
    }

    /// Packed in buffers of a few hundred bytes (as past 4 GiB), lists read as packed in one buffer: same entries,
    /// same skip pointers, the buffers' sizes adding up to the one buffer's.
    #[test]
    fn packed_in_many_buffers_is_packed_in_one() {
        let mut rnd = crate::xorshift(0x00DD_BA11_u64);
        let lists: Vec<PostingList> = (0..60)
            .map(|_| {
                let mut l = PostingList::default();
                for _ in 0..rnd(900) {
                    let offs: Vec<u32> = (0..rnd(4)).map(|_| rnd(5_000) as u32).collect();
                    l.upsert(rnd(30_000) as u32, &offs);
                }
                l
            })
            .collect();
        let (mut one, mut many) = (lists.clone(), lists.clone());
        let size = PostingList::pack(&mut one);
        assert_eq!(PostingList::pack_in(&mut many, 700), size);
        let bufs = |ls: &[PostingList]| {
            let mut v: Vec<*const Buf> = ls
                .iter()
                .flat_map(|l| {
                    (0..l.num_blocks()).map(move |i| match &l.block(i).data {
                        Data::Shared { buf, .. } => std::sync::Arc::as_ptr(buf),
                        Data::Owned(_) => std::ptr::null(),
                    })
                })
                .collect();
            v.dedup();
            v
        };
        assert_eq!(bufs(&one).len(), 1);
        assert!(bufs(&many).len() > 20 && !bufs(&many).contains(&std::ptr::null()));
        for ((a, b), l) in one.iter().zip(&many).zip(&lists) {
            assert_eq!(a, l);
            assert_eq!(b, l);
            for i in 0..a.num_blocks() {
                assert_eq!((a.block(i).trailer, &*a.block(i).data), (b.block(i).trailer, &*b.block(i).data));
            }
        }
    }

    /// `any_common` answers what a whole `for_each_common` walk finds, for predicates true often, rarely or never.
    #[test]
    fn any_common_is_a_walk_stopped_early() {
        let mut rnd = crate::xorshift(0xA11C0u64);
        for _ in 0..40 {
            let lists: Vec<PostingList> = (0..1 + rnd(3))
                .map(|_| {
                    let mut l = PostingList::default();
                    for _ in 0..rnd(3000) {
                        let offs: Vec<u32> = (0..1 + rnd(3)).map(|_| rnd(50) as u32).collect();
                        l.upsert(rnd(5000) as u32, &offs);
                    }
                    l
                })
                .collect();
            let ps: Vec<Postings<'_>> = lists.iter().map(Postings::single).collect();
            for want_offset in [0u32, 7, 49, 1000] {
                let pred = |offs: &[&[u32]]| offs.iter().all(|o| o.contains(&want_offset));
                let mut walked = false;
                for_each_common(&ps, |_, offs| walked |= pred(offs));
                assert_eq!(any_common(&ps, pred), walked);
            }
        }
    }

    /// A term's postings over segments, read through every way (ids, entries, lookups, cursor seeks and walks, common
    /// documents), answer what one list of its live entries answers: parts in id runs that do not cross, runs crossed
    /// by updates (an id deleted in one part and written to another), deleted entries, parts with every entry deleted,
    /// and deleted ids that are not the term's.
    #[test]
    fn parts_read_like_one_list_of_their_live_entries() {
        let mut rnd = crate::xorshift(0x0DDB_A11C_AFE5_0001u64);
        for round in 0..400u32 {
            let n = [40u32, 300, 3_000, 20_000][rnd(4) as usize];
            let k = 1 + rnd(6) as usize;
            let mut lists = vec![PostingList::default(); k];
            let mut dels = vec![RoaringBitmap::new(); k];
            let mut live: BTreeMap<u32, (usize, Vec<u32>)> = BTreeMap::new();
            // Written in id order, a run of ids per segment.
            let mut cuts: Vec<u32> = (0..k - 1).map(|_| rnd(u64::from(n)) as u32).collect();
            cuts.sort_unstable();
            for id in 0..n {
                if rnd(3) == 0 {
                    continue;
                }
                let s = cuts.partition_point(|&c| c <= id);
                let offs: Vec<u32> = (0..1 + rnd(3)).map(|_| rnd(500) as u32).collect();
                lists[s].upsert(id, &offs);
                live.insert(id, (s, offs));
            }
            // Updates (deleted where the id lives, written to a segment that never held it) and deletes.
            let changes = [0, 5, n / 20, n / 4][rnd(4) as usize];
            for _ in 0..changes {
                let id = rnd(u64::from(n)) as u32;
                let Some((s, _)) = live.get(&id).cloned() else { continue };
                dels[s].insert(id);
                live.remove(&id);
                if rnd(3) == 0 {
                    continue;
                }
                let free: Vec<usize> = (0..k).filter(|&t| !lists[t].contains(id)).collect();
                if free.is_empty() {
                    continue;
                }
                let t = free[rnd(free.len() as u64) as usize];
                let offs = vec![rnd(500) as u32 + 1_000];
                lists[t].upsert(id, &offs);
                live.insert(id, (t, offs));
            }
            // Sometimes a part loses every entry; segments' deleted ids also hold other terms' documents.
            if k > 1 && rnd(4) == 0 {
                let s = rnd(k as u64) as usize;
                for id in lists[s].ids().collect::<Vec<_>>() {
                    dels[s].insert(id);
                    if live.get(&id).is_some_and(|e| e.0 == s) {
                        live.remove(&id);
                    }
                }
            }
            for d in &mut dels {
                for _ in 0..rnd(20) {
                    let id = n + rnd(1_000) as u32;
                    d.insert(id);
                }
            }
            let mut parts: Vec<Part<'_>> = (0..k)
                .map(|s| {
                    let dead = lists[s].ids().filter(|id| dels[s].contains(*id)).count() as u32;
                    Part { list: &lists[s], deleted: (!dels[s].is_empty()).then_some(&dels[s]), dead }
                })
                .collect();
            // Callers hand the parts in segment order; any order reads the same.
            if rnd(2) == 0 {
                parts.reverse();
            }
            let want: BTreeMap<u32, Vec<u32>> = live.iter().map(|(id, (_, o))| (*id, o.clone())).collect();
            let Some(p) = Postings::from_parts(parts) else {
                assert!(want.is_empty(), "round {round}");
                continue;
            };
            let mut one = PostingList::default();
            for (id, o) in &want {
                one.upsert(*id, o);
            }
            let ctx = format!("round {round}: n {n}, parts {k}, changes {changes}");
            assert_eq!(p.len(), want.len(), "{ctx}");
            assert_eq!(p.ids().collect::<Vec<_>>(), want.keys().copied().collect::<Vec<_>>(), "{ctx}");
            let mut entries = Vec::new();
            p.for_each(|id, o| entries.push((id, o.to_vec())));
            assert_eq!(entries, want.iter().map(|(id, o)| (*id, o.clone())).collect::<Vec<_>>(), "{ctx}");
            let mut out = Vec::new();
            for id in (0..n + 50).step_by(1 + rnd(7) as usize) {
                assert_eq!(p.contains(id), want.contains_key(&id), "{ctx}: contains {id}");
                assert_eq!(
                    p.offsets_into(id, &mut out).then(|| out.clone()),
                    want.get(&id).cloned(),
                    "{ctx}: offsets {id}"
                );
                out.clear();
                assert_eq!(
                    p.append_offsets(id, &mut out).then(|| out.clone()),
                    want.get(&id).cloned(),
                    "{ctx}: append {id}"
                );
            }
            // Cursors: seeks of every step size, a `seek_next` walk, and `next_after` after either.
            for _ in 0..8 {
                let (mut c, mut target) = (p.cursor(), rnd(30) as u32);
                'walk: while target < n + 40 {
                    match rnd(3) {
                        0 => {
                            let held = c.seek(target);
                            assert_eq!(held, want.contains_key(&target), "{ctx}: seek {target}");
                            if held {
                                out.clear();
                                c.append_offsets(&mut out);
                                assert_eq!(Some(&out), want.get(&target), "{ctx}: seek offsets {target}");
                                let next = c.next_after(target);
                                assert_eq!(
                                    next,
                                    want.range(target + 1..).next().map(|e| *e.0),
                                    "{ctx}: after seek {target}"
                                );
                                match next {
                                    Some(id) => target = id,
                                    None => break,
                                }
                            }
                        }
                        _ => {
                            let got = c.seek_next(target);
                            assert_eq!(got, want.range(target..).next().map(|e| *e.0), "{ctx}: seek_next {target}");
                            let Some(mut id) = got else { break };
                            for _ in 0..rnd(300) {
                                out.clear();
                                c.append_offsets(&mut out);
                                assert_eq!(Some(&out), want.get(&id), "{ctx}: walk offsets {id}");
                                match c.next_after(id) {
                                    Some(next) => {
                                        assert_eq!(
                                            Some(next),
                                            want.range(id + 1..).next().map(|e| *e.0),
                                            "{ctx}: next_after {id}"
                                        );
                                        id = next;
                                    }
                                    None => {
                                        assert_eq!(want.range(id + 1..).next(), None, "{ctx}: end after {id}");
                                        break 'walk;
                                    }
                                }
                            }
                            target = id;
                        }
                    }
                    target += [0, 1, 2, 9, 130, 2_000][rnd(6) as usize];
                }
            }
            // Common documents with another term read the same as with the one list.
            let mut other = PostingList::default();
            for id in (0..n).filter(|_| rnd(2) == 0) {
                other.upsert(id, &[7]);
            }
            let common = |lists: &[Postings<'_>]| {
                let mut got = Vec::new();
                for_each_common(lists, |id, offs| got.push((id, offs.iter().map(|o| o.to_vec()).collect::<Vec<_>>())));
                got
            };
            let plain = Postings::single(&one);
            if !other.is_empty() {
                let o = Postings::single(&other);
                assert_eq!(common(&[p.clone(), o.clone()]), common(&[plain.clone(), o.clone()]), "{ctx}: common");
                assert_eq!(common(&[o.clone(), p.clone()]), common(&[o, plain]), "{ctx}: common, other first");
            }
        }
    }

    #[test]
    fn a_list_is_forty_bytes() {
        assert_eq!(std::mem::size_of::<PostingList>(), 40);
        assert_eq!(std::mem::size_of::<Block>(), 32);
    }

    #[test]
    fn single_posting_is_small() {
        let mut l = PostingList::default();
        l.upsert(174_116, &[1, 0]);
        l.shrink_to_fit();
        assert!(l.heap_bytes() <= 8, "{}", l.heap_bytes());
    }
}
