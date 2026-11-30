//! Vector index for `float[]` fields: an HNSW graph over f32, f16 or int8 storage, plus exact search.

pub mod hnsw;
pub mod persist;
pub mod store;

pub use hnsw::{Cand, Hnsw, Params};

/// Asks Linux for transparent huge pages under `v` (`MADV_HUGEPAGE`), before its pages are first touched: the graph's
/// links and the int8 codes are read at random, millions of vectors over gigabytes, and with 4 KiB pages most reads
/// also miss the TLB. A host whose `transparent_hugepage/enabled` is `always` gets them anyway; `madvise`
/// (Ubuntu's default) only where asked. A hint: no effect elsewhere or on failure.
pub fn advise_huge_pages<T>(v: &[T]) {
    #[cfg(target_os = "linux")]
    {
        const HUGE: usize = 2 << 20;
        let start = v.as_ptr() as usize;
        let end = start + std::mem::size_of_val(v);
        let (a, b) = (start.next_multiple_of(HUGE), end / HUGE * HUGE);
        if b > a {
            // SAFETY: the range lies inside `v`'s allocation; MADV_HUGEPAGE changes no contents.
            unsafe {
                libc::madvise(a as *mut libc::c_void, b - a, libc::MADV_HUGEPAGE);
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = v;
}

/// `len` atomics set to 0, in memory not touched yet (zeroed pages), huge pages asked for (`advise_huge_pages`).
pub(crate) fn zeroed_atomics(len: usize) -> Vec<std::sync::atomic::AtomicU32> {
    let v: Vec<u32> = vec![0; len];
    advise_huge_pages(&v);
    let mut v = std::mem::ManuallyDrop::new(v);
    // SAFETY: `AtomicU32` has the size, alignment and bit validity of `u32`; the allocation is handed over whole.
    unsafe { Vec::from_raw_parts(v.as_mut_ptr().cast::<std::sync::atomic::AtomicU32>(), v.len(), v.capacity()) }
}
pub use store::{F16Store, F32Store, GrowStore, I8Params, I8Store, Store};

/// Exact k nearest by brute force, sorted by distance.
pub fn exact<S: Store>(store: &S, unit_query: &[f32], k: usize, accept: &dyn Fn(u32) -> bool) -> Vec<Cand> {
    let q = store.prepare(unit_query);
    let mut heap: std::collections::BinaryHeap<Cand> = std::collections::BinaryHeap::with_capacity(k + 1);
    for id in 0..store.len() as u32 {
        if !accept(id) {
            continue;
        }
        let d = store.dist(&q, id);
        if heap.len() < k {
            heap.push(Cand { d, id });
        } else if let Some(t) = heap.peek()
            && d < t.d
        {
            heap.pop();
            heap.push(Cand { d, id });
        }
    }
    let mut v = heap.into_vec();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random_vectors(n: usize, dim: usize, seed: u64) -> Vec<f32> {
        let mut s = seed;
        (0..n * dim)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (s % 2000) as f32 / 1000.0 - 1.0
            })
            .collect()
    }

    #[test]
    fn hnsw_finds_exact_neighbors_on_random_data() {
        let (n, dim, k) = (3000, 32, 10);
        let store = F32Store::new(dim, random_vectors(n, dim, 7));
        let h = Hnsw::new(store, Params::default());
        h.build();
        let mut hits = 0;
        for qid in (0..n as u32).step_by(30) {
            let q = h.store().vector(qid).to_vec();
            let want: Vec<u32> = exact(h.store(), &q, k, &|_| true).iter().map(|c| c.id).collect();
            let got: Vec<u32> = h.search(&q, k, 64, &|_| true).iter().map(|c| c.id).collect();
            hits += got.iter().filter(|g| want.contains(g)).count();
        }
        let recall = hits as f64 / (100 * k) as f64;
        assert!(recall > 0.98, "recall {recall}");
    }

    #[test]
    fn build_is_the_same_on_any_thread_count() {
        let (n, dim) = (2500, 16);
        let results = |threads: usize| -> Vec<Vec<u32>> {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().expect("pool");
            pool.install(|| {
                let h = Hnsw::new(F32Store::new(dim, random_vectors(n, dim, 5)), Params::default());
                h.build();
                (0..n as u32)
                    .step_by(97)
                    .map(|q| h.search(h.store().vector(q), 10, 40, &|_| true).iter().map(|c| c.id).collect())
                    .collect()
            })
        };
        assert_eq!(results(1), results(4));
    }

    #[test]
    fn appended_vectors_are_found_like_built_ones() {
        let (n, extra, dim, k) = (2000, 1000, 32, 10);
        let all = F32Store::new(dim, random_vectors(n + extra, dim, 13));
        let mut h = Hnsw::new(F32Store::new(dim, all.data_prefix(n)), Params::default());
        h.build();
        let added: Vec<&[f32]> = (n..n + extra).map(|i| all.vector(i as u32)).collect();
        assert_eq!(h.append(&added), n as u32);
        assert_eq!(h.len(), n + extra);
        // Recall of the appended vectors' queries against the built ones', and against one graph built
        // from all of them.
        let whole = Hnsw::new(F32Store::new(dim, all.data_prefix(n + extra)), Params::default());
        whole.build();
        let recall = |g: &Hnsw<F32Store>, ids: std::ops::Range<usize>| -> f64 {
            let mut hits = 0;
            let mut total = 0;
            for qid in ids.step_by(7) {
                let q = all.vector(qid as u32).to_vec();
                let want: Vec<u32> = exact(&all, &q, k, &|_| true).iter().map(|c| c.id).collect();
                let got: Vec<u32> = g.search(&q, k, 64, &|_| true).iter().map(|c| c.id).collect();
                hits += got.iter().filter(|x| want.contains(x)).count();
                total += k;
            }
            hits as f64 / total as f64
        };
        let (old_part, new_part) = (recall(&h, 0..n), recall(&h, n..n + extra));
        let built_new_part = recall(&whole, n..n + extra);
        assert!(new_part > 0.97 && old_part > 0.97, "appended {new_part}, built {old_part}");
        assert!((new_part - built_new_part).abs() < 0.02, "appended {new_part} vs one build {built_new_part}");
    }

    #[test]
    fn a_saved_graph_searches_the_same() {
        let (n, dim) = (1500, 16);
        let f = F32Store::new(dim, random_vectors(n, dim, 21));
        let h = Hnsw::new(I8Store::from_unit(&f, 0.999), Params::default());
        h.build();
        let mut buf = Vec::new();
        h.store().save(&mut buf).expect("store");
        h.save_graph(&mut buf).expect("graph");
        let mut r = buf.as_slice();
        let store = I8Store::load(&mut r).expect("store");
        let mut g = Hnsw::load_graph(store, &mut r).expect("graph");
        assert!(r.is_empty());
        for q in (0..n as u32).step_by(50) {
            let v = f.vector(q).to_vec();
            assert_eq!(h.search(&v, 10, 40, &|_| true), g.search(&v, 10, 40, &|_| true));
        }
        // It keeps growing the same way after a reload.
        let extra: Vec<f32> = random_vectors(10, dim, 5)
            .chunks_exact(dim)
            .flat_map(|c| {
                let mut c = c.to_vec();
                store::normalize(&mut c);
                c
            })
            .collect();
        let added: Vec<&[f32]> = extra.chunks_exact(dim).collect();
        assert_eq!(g.append(&added), n as u32);
    }

    #[test]
    fn filtered_search_returns_only_accepted_ids() {
        let (n, dim) = (2000, 16);
        let h = Hnsw::new(F32Store::new(dim, random_vectors(n, dim, 3)), Params::default());
        h.build();
        let q = h.store().vector(5).to_vec();
        let got = h.search(&q, 20, 50, &|id| id % 2 == 0);
        assert_eq!(got.len(), 20);
        assert!(got.iter().all(|c| c.id % 2 == 0));
    }

    #[test]
    fn quantized_distances_stay_close_to_f32() {
        let (n, dim) = (500, 64);
        let f = F32Store::new(dim, random_vectors(n, dim, 11));
        let h16 = F16Store::from_unit(&f);
        let i8s = I8Store::from_unit(&f, 0.999);
        let q = f.vector(0).to_vec();
        for id in 0..n as u32 {
            let exact = f.dist(&f.prepare(&q), id);
            assert!((h16.dist(&h16.prepare(&q), id) - exact).abs() < 2e-3);
            assert!((i8s.dist(&i8s.prepare(&q), id) - exact).abs() < 3e-2);
        }
    }
}
