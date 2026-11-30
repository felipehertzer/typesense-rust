//! Vector storage. Distances are `1 - dot(q, v)` on unit vectors, which is what Typesense returns as
//! `vector_distance` for cosine fields (it normalizes and uses an inner-product space).

use half::f16;

pub trait Store: Send + Sync {
    /// A query prepared for fast asymmetric distance against stored vectors.
    type Query: Send + Sync;

    fn dim(&self) -> usize;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn prepare(&self, unit_query: &[f32]) -> Self::Query;
    /// The stored vector `id`, decoded as a query (used while building the graph).
    fn query_for(&self, id: u32) -> Self::Query;
    /// `query_for(id)` into `q`, reusing its buffers.
    fn query_into(&self, id: u32, q: &mut Self::Query) {
        *q = self.query_for(id);
    }
    fn dist(&self, q: &Self::Query, id: u32) -> f32;
    /// Asks the CPU to bring the vector `id` into its cache ahead of `dist` (a hint: results do not change).
    #[inline]
    fn prefetch(&self, _id: u32) {}
    /// Heap bytes held by the store.
    fn bytes(&self) -> usize;
}

/// A store vectors can be added to after the graph was built (`Hnsw::append`).
pub trait GrowStore: Store {
    /// Adds `v` (as given: callers normalize cosine vectors) as the next id.
    fn push(&mut self, v: &[f32]);
    /// Puts `v` in place of the vector `id` (`Hnsw::replace`).
    fn replace(&mut self, id: u32, v: &[f32]);
}

pub fn normalize(v: &mut [f32]) {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        let inv = 1.0 / norm;
        v.iter_mut().for_each(|x| *x *= inv);
    }
}

/// Asks the CPU to bring `bytes` into its cache (a hint: never faults, changes nothing).
#[inline]
fn prefetch_bytes(bytes: &[u8]) {
    for line in bytes.chunks(64) {
        let p = line.as_ptr();
        #[cfg(target_arch = "x86_64")]
        // SAFETY: a prefetch reads nothing and cannot fault; `p` points into `bytes`.
        unsafe {
            std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(p.cast());
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: as above (`prfm` is a hint).
        unsafe {
            std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) p, options(nostack, readonly, preserves_flags));
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        let _ = p;
    }
}

/// `sum(q[i] * to(v[i]))` in 8 lanes, then the tail.
#[inline]
fn dot_with<T: Copy>(q: &[f32], v: &[T], to: impl Fn(T) -> f32) -> f32 {
    let (qc, qr) = q.as_chunks::<8>();
    let (vc, vr) = v.as_chunks::<8>();
    let mut acc = [0f32; 8];
    for (x, y) in qc.iter().zip(vc) {
        for ((a, &xq), &yv) in acc.iter_mut().zip(x).zip(y) {
            *a += xq * to(yv);
        }
    }
    let mut s: f32 = acc.iter().sum();
    for (&x, &y) in qr.iter().zip(vr) {
        s += x * to(y);
    }
    s
}

#[inline]
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    dot_with(a, b, |x| x)
}

pub struct F32Store {
    dim: usize,
    data: Vec<f32>,
}

impl F32Store {
    /// `data` holds `n * dim` values, normalized here.
    pub fn new(dim: usize, mut data: Vec<f32>) -> Self {
        data.chunks_exact_mut(dim).for_each(normalize);
        data.shrink_to_fit();
        Self { dim, data }
    }

    pub fn vector(&self, id: u32) -> &[f32] {
        let s = id as usize * self.dim;
        &self.data[s..s + self.dim]
    }

    /// The first `n` vectors' values.
    pub fn data_prefix(&self, n: usize) -> Vec<f32> {
        self.data[..n * self.dim].to_vec()
    }
}

impl Store for F32Store {
    type Query = Vec<f32>;
    fn dim(&self) -> usize {
        self.dim
    }
    fn len(&self) -> usize {
        self.data.len() / self.dim
    }
    fn prepare(&self, q: &[f32]) -> Vec<f32> {
        q.to_vec()
    }
    fn query_for(&self, id: u32) -> Vec<f32> {
        self.vector(id).to_vec()
    }
    #[inline]
    fn dist(&self, q: &Vec<f32>, id: u32) -> f32 {
        1.0 - dot(q, self.vector(id))
    }
    fn bytes(&self) -> usize {
        self.data.capacity() * 4
    }
}

impl GrowStore for F32Store {
    fn push(&mut self, v: &[f32]) {
        let mut v = v.to_vec();
        normalize(&mut v);
        self.data.extend_from_slice(&v);
    }
    fn replace(&mut self, id: u32, v: &[f32]) {
        let mut v = v.to_vec();
        normalize(&mut v);
        let s = id as usize * self.dim;
        self.data[s..s + self.dim].copy_from_slice(&v);
    }
}

pub struct F16Store {
    dim: usize,
    data: Vec<f16>,
}

impl F16Store {
    pub fn from_unit(f: &F32Store) -> Self {
        let mut data: Vec<f16> = f.data.iter().map(|&x| f16::from_f32(x)).collect();
        data.shrink_to_fit();
        Self { dim: f.dim, data }
    }
}

impl Store for F16Store {
    type Query = Vec<f32>;
    fn dim(&self) -> usize {
        self.dim
    }
    fn len(&self) -> usize {
        self.data.len() / self.dim
    }
    fn prepare(&self, q: &[f32]) -> Vec<f32> {
        q.to_vec()
    }
    fn query_for(&self, id: u32) -> Vec<f32> {
        let s = id as usize * self.dim;
        self.data[s..s + self.dim].iter().map(|x| x.to_f32()).collect()
    }
    #[inline]
    fn dist(&self, q: &Vec<f32>, id: u32) -> f32 {
        let s = id as usize * self.dim;
        let v = &self.data[s..s + self.dim];
        1.0 - dot_with(q, v, f16::to_f32)
    }
    fn bytes(&self) -> usize {
        self.data.capacity() * 2
    }
}

/// Per-dimension scalar quantization to one byte, clipped at the given quantile of each dimension.
#[derive(Debug, Clone)]
pub struct I8Params {
    min: Vec<f32>,
    step: Vec<f32>,
}

impl I8Params {
    /// Fits each dimension's range to `sample` (row-major, `dim` values per vector), clipped at the
    /// `clip_quantile` and `1 - clip_quantile` quantiles.
    pub fn fit(dim: usize, sample: &[f32], clip_quantile: f32) -> Self {
        let n = sample.len() / dim;
        let mut min = vec![0f32; dim];
        let mut step = vec![1f32; dim];
        if n == 0 {
            return Self { min, step };
        }
        let mut col = Vec::with_capacity(n);
        for d in 0..dim {
            col.clear();
            col.extend((0..n).map(|i| sample[i * dim + d]));
            col.sort_by(f32::total_cmp);
            let lo = col[((1.0 - clip_quantile) * (n - 1) as f32) as usize];
            let hi = col[(clip_quantile * (n - 1) as f32) as usize];
            min[d] = lo;
            step[d] = if hi > lo { (hi - lo) / 255.0 } else { 1.0 };
        }
        Self { min, step }
    }

    /// Appends the codes of `v`.
    pub fn encode(&self, v: &[f32], out: &mut Vec<u8>) {
        for (d, &x) in v.iter().enumerate() {
            out.push(self.code(d, x));
        }
    }

    /// `encode` into `out`, one byte per dimension.
    pub fn encode_into(&self, v: &[f32], out: &mut [u8]) {
        for (d, (&x, o)) in v.iter().zip(out).enumerate() {
            *o = self.code(d, x);
        }
    }

    fn code(&self, d: usize, x: f32) -> u8 {
        ((x - self.min[d]) / self.step[d]).round().clamp(0.0, 255.0) as u8
    }
}

pub struct I8Store {
    dim: usize,
    params: I8Params,
    codes: Vec<u8>,
}

pub struct I8Query {
    /// q[i] * step[i]
    scaled: Vec<f32>,
    /// sum of q[i] * min[i]
    offset: f32,
}

impl I8Store {
    pub fn save(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::persist::*;
        put_u64(w, self.dim as u64)?;
        put_f32s(w, &self.params.min)?;
        put_f32s(w, &self.params.step)?;
        put_bytes(w, &self.codes)
    }

    pub fn load(r: &mut dyn std::io::Read) -> std::io::Result<Self> {
        use crate::persist::*;
        let dim = get_len(r)?;
        let min = get_f32s(r)?;
        let step = get_f32s(r)?;
        let codes = get_bytes(r)?;
        if min.len() != dim || step.len() != dim || (dim > 0 && codes.len() % dim != 0) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "int8 store does not match its dimensions",
            ));
        }
        Ok(Self { dim, params: I8Params { min, step }, codes })
    }

    /// `codes` holds `n * dim` codes made with `params`.
    pub fn new(dim: usize, params: I8Params, mut codes: Vec<u8>) -> Self {
        codes.shrink_to_fit();
        Self { dim, params, codes }
    }

    pub fn from_unit(f: &F32Store, clip_quantile: f32) -> Self {
        let params = I8Params::fit(f.dim, &f.data, clip_quantile);
        let mut codes = Vec::with_capacity(f.data.len());
        for v in f.data.chunks_exact(f.dim) {
            params.encode(v, &mut codes);
        }
        Self::new(f.dim, params, codes)
    }
}

impl GrowStore for I8Store {
    fn push(&mut self, v: &[f32]) {
        self.params.encode(v, &mut self.codes);
    }
    fn replace(&mut self, id: u32, v: &[f32]) {
        let mut code = Vec::with_capacity(self.dim);
        self.params.encode(v, &mut code);
        let s = id as usize * self.dim;
        self.codes[s..s + self.dim].copy_from_slice(&code);
    }
}

impl Store for I8Store {
    type Query = I8Query;
    fn dim(&self) -> usize {
        self.dim
    }
    fn len(&self) -> usize {
        self.codes.len() / self.dim
    }
    fn prepare(&self, q: &[f32]) -> I8Query {
        I8Query {
            scaled: q.iter().zip(&self.params.step).map(|(a, b)| a * b).collect(),
            offset: q.iter().zip(&self.params.min).map(|(a, b)| a * b).sum(),
        }
    }
    fn query_for(&self, id: u32) -> I8Query {
        let s = id as usize * self.dim;
        let v: Vec<f32> = self.codes[s..s + self.dim]
            .iter()
            .enumerate()
            .map(|(d, &c)| self.params.min[d] + self.params.step[d] * c as f32)
            .collect();
        self.prepare(&v)
    }
    fn query_into(&self, id: u32, q: &mut I8Query) {
        // The arithmetic of `query_for` (decode, then `prepare`), into the existing buffers.
        let s = id as usize * self.dim;
        q.scaled.clear();
        let mut offset = 0.0f32;
        for (d, &c) in self.codes[s..s + self.dim].iter().enumerate() {
            let x = self.params.min[d] + self.params.step[d] * c as f32;
            q.scaled.push(x * self.params.step[d]);
            offset += x * self.params.min[d];
        }
        q.offset = offset;
    }
    #[inline]
    fn dist(&self, q: &I8Query, id: u32) -> f32 {
        let s = id as usize * self.dim;
        let v = &self.codes[s..s + self.dim];
        1.0 - (q.offset + dot_with(&q.scaled, v, f32::from))
    }
    #[inline]
    fn prefetch(&self, id: u32) {
        let s = id as usize * self.dim;
        if let Some(v) = self.codes.get(s..s + self.dim) {
            prefetch_bytes(v);
        }
    }
    fn bytes(&self) -> usize {
        self.codes.capacity() + (self.params.min.capacity() + self.params.step.capacity()) * 4
    }
}
