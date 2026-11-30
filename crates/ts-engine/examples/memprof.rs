//! Where the index memory goes: loads a data dir as the server does, then drops each index structure in
//! turn and reports the bytes that came back to the allocator (a counting global allocator, so the
//! numbers are exact for Rust allocations; RocksDB and ONNX Runtime allocate outside it).
//!
//! `memprof <data-dir>`; the server must not have the store open.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed to the system allocator unchanged; the counter only adds and subtracts sizes.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size(), Ordering::Relaxed);
        // SAFETY: the caller's layout, as `GlobalAlloc::alloc` requires.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        // SAFETY: `p` came from this allocator (so from `System`) with layout `l`.
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size(), Ordering::Relaxed);
        // SAFETY: as for `alloc`.
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        LIVE.fetch_add(new, Ordering::Relaxed);
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        // SAFETY: `p` came from `System` with layout `l`; `new` is the caller's, as `GlobalAlloc::realloc` requires.
        unsafe { System.realloc(p, l, new) }
    }
}

#[global_allocator]
static A: Counting = Counting;

fn live() -> usize {
    LIVE.load(Ordering::Relaxed)
}

fn mib(b: usize) -> String {
    format!("{:9.1} MiB", b as f64 / 1048576.0)
}

/// Bytes freed by dropping `v`.
fn weigh<T>(v: T) -> usize {
    let before = live();
    drop(v);
    before.saturating_sub(live())
}

fn main() -> anyhow::Result<()> {
    let dir =
        std::path::PathBuf::from(std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: memprof <data-dir>"))?);
    let base = live();
    let t = std::time::Instant::now();
    let store = Arc::new(ts_store::Store::open(&dir.join("db"), &ts_store::StoreOptions::default())?);
    let manager = ts_engine::CollectionManager::open(store, Some(&dir))?;
    println!("loaded in {:.1}s; Rust heap {}", t.elapsed().as_secs_f64(), mib(live() - base));
    let mut rows: Vec<(String, usize)> = Vec::new();
    for c in manager.list() {
        let name = c.name();
        let mut ix = std::sync::Arc::try_unwrap(c.take_index()).unwrap_or_else(|a| (*a).clone());
        let mut text: Vec<_> = std::mem::take(&mut ix.text).into_iter().collect();
        text.sort_by(|a, b| a.0.cmp(&b.0));
        for (f, tf) in text {
            let terms = tf.num_terms();
            let postings: usize = tf.iter().map(|(_, p)| p.len()).sum();
            let heap: usize = tf.iter().map(|(_, p)| p.heap_bytes()).sum();
            let b = weigh(tf);
            rows.push((
                format!(
                    "{name}.text.{f} ({terms} terms, {postings} postings, {:.1} B/posting, encoded {:.1} B/posting)",
                    b as f64 / postings.max(1) as f64,
                    heap as f64 / postings.max(1) as f64
                ),
                b,
            ));
        }
        for (f, v) in std::mem::take(&mut ix.facets) {
            let docs = v.num_docs();
            let vals = v.num_values();
            rows.push((format!("{name}.facet.{f} ({vals} values, {docs} docs)"), weigh(v)));
        }
        for (f, v) in std::mem::take(&mut ix.num) {
            let vals = v.len();
            rows.push((format!("{name}.num.{f} ({vals} values)"), weigh(v)));
        }
        for (f, v) in std::mem::take(&mut ix.sort) {
            let n = v.len();
            rows.push((format!("{name}.sort.{f} ({n} docs)"), weigh(v)));
        }
        for (f, v) in std::mem::take(&mut ix.str_sort) {
            rows.push((format!("{name}.str_sort.{f}"), weigh(v)));
        }
        for (f, v) in std::mem::take(&mut ix.reference) {
            rows.push((format!("{name}.reference.{f}"), weigh(v)));
        }
        for (f, v) in std::mem::take(&mut ix.object_array_reference) {
            rows.push((format!("{name}.object_array_reference.{f}"), weigh(v)));
        }
        for (f, v) in std::mem::take(&mut ix.missing) {
            rows.push((format!("{name}.missing.{f}"), weigh(v)));
        }
        for (f, v) in std::mem::take(&mut ix.vectors) {
            let n = v.len();
            rows.push((format!("{name}.vectors.{f} ({n} vectors)"), weigh(v)));
        }
        rows.push((format!("{name}.seq_ids"), weigh(std::mem::take(&mut ix.seq_ids))));
    }
    let total: usize = rows.iter().map(|r| r.1).sum();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1));
    println!("index total {}", mib(total));
    for (k, b) in &rows {
        if *b >= 1 << 20 {
            println!("{} {:5.1}%  {k}", mib(*b), *b as f64 * 100.0 / total as f64);
        }
    }
    let small: usize = rows.iter().filter(|r| r.1 < 1 << 20).map(|r| r.1).sum();
    println!("{}         ({} structures under 1 MiB)", mib(small), rows.iter().filter(|r| r.1 < 1 << 20).count());
    println!("left after dropping the index: {}", mib(live() - base));
    Ok(())
}
