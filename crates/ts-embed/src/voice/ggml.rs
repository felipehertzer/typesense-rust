//! The ggml pieces whisper.cpp's CPU graph uses (ggml.c and ggml-quants.c of whisper.cpp 022756a8, the commit v31
//! links): the tensor types of a model file, the fp16 lookup tables of GELU and `exp`, `ggml_norm`,
//! `ggml_soft_max` and `ggml_mul_mat` with the rounding it applies to its right operand (converted to the weight's
//! `vec_dot_type`: fp16 for an fp16 weight, q8_0 / q8_1 blocks for a quantized one).
//!
//! Products run in f32 over the rounded operands (`matrixmultiply`), so a result differs from ggml's only in the
//! order of the f32 additions.

use half::f16;
use half::slice::HalfFloatSliceExt;
use std::sync::OnceLock;

/// A tensor type of a ggml file (`enum ggml_type`): the ones whisper.cpp models are published in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GType {
    F32,
    F16,
    Q4_0,
    Q4_1,
    Q5_0,
    Q5_1,
    Q8_0,
}

impl GType {
    /// `ggml_type` by number; None for one this port does not read (k-quants).
    pub fn from_id(id: i32) -> Option<GType> {
        Some(match id {
            0 => GType::F32,
            1 => GType::F16,
            2 => GType::Q4_0,
            3 => GType::Q4_1,
            6 => GType::Q5_0,
            7 => GType::Q5_1,
            8 => GType::Q8_0,
            _ => return None,
        })
    }

    /// `ggml_ftype_to_ggml_type`: the type of a model's matrices from its `ftype`.
    pub fn from_ftype(ftype: i32) -> Option<GType> {
        Some(match ftype {
            0 => GType::F32,
            1 => GType::F16,
            2 => GType::Q4_0,
            3 => GType::Q4_1,
            7 => GType::Q8_0,
            8 => GType::Q5_0,
            9 => GType::Q5_1,
            _ => return None,
        })
    }

    /// (elements per block, bytes per block).
    fn block(self) -> (usize, usize) {
        match self {
            GType::F32 => (1, 4),
            GType::F16 => (1, 2),
            GType::Q4_0 => (32, 18),
            GType::Q4_1 => (32, 20),
            GType::Q5_0 => (32, 22),
            GType::Q5_1 => (32, 24),
            GType::Q8_0 => (32, 34),
        }
    }

    /// The bytes of `n` elements (None when `n` is not a whole number of blocks).
    pub fn nbytes(self, n: usize) -> Option<usize> {
        let (blk, bytes) = self.block();
        n.is_multiple_of(blk).then(|| n / blk * bytes)
    }
}

/// A matrix of a model: `rows` rows of `cols` elements (ggml `ne[0]` = `cols`), as stored in the file.
pub struct Mat {
    pub rows: usize,
    pub cols: usize,
    pub ty: GType,
    data: Store,
}

/// A matrix's values: f32 and fp16 ones typed, quantized blocks as bytes.
enum Store {
    F32(Vec<f32>),
    F16(Vec<f16>),
    Blocks(Vec<u8>),
}

fn rd_f16(b: &[u8]) -> f32 {
    f16::from_le_bytes([b[0], b[1]]).to_f32()
}

impl Mat {
    /// The matrix from the file's little-endian bytes.
    pub fn new(rows: usize, cols: usize, ty: GType, data: Vec<u8>) -> Mat {
        let data = match ty {
            GType::F32 => Store::F32(data.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()),
            GType::F16 => Store::F16(data.as_chunks::<2>().0.iter().map(|b| f16::from_le_bytes(*b)).collect()),
            _ => Store::Blocks(data),
        };
        Mat { rows, cols, ty, data }
    }

    /// Row `r` as f32 (ggml `dequantize_row_*`, `ggml_fp16_to_fp32_row`).
    pub fn row(&self, r: usize, out: &mut [f32]) {
        let n = self.cols;
        let src = match &self.data {
            Store::F32(v) => return out[..n].copy_from_slice(&v[r * n..(r + 1) * n]),
            Store::F16(v) => return v[r * n..(r + 1) * n].convert_to_f32_slice(&mut out[..n]),
            Store::Blocks(v) => {
                let (blk, bytes) = self.ty.block();
                let row_bytes = n / blk * bytes;
                &v[r * row_bytes..(r + 1) * row_bytes]
            }
        };
        let bytes = self.ty.block().1;
        match self.ty {
            GType::F32 | GType::F16 => unreachable!("typed stores return above"),
            GType::Q4_0 | GType::Q4_1 => {
                for (i, b) in src.chunks_exact(bytes).enumerate() {
                    let d = rd_f16(&b[0..2]);
                    let (m, qs) = if self.ty == GType::Q4_1 { (rd_f16(&b[2..4]), &b[4..20]) } else { (0.0, &b[2..18]) };
                    let y = &mut out[i * 32..(i + 1) * 32];
                    for j in 0..16 {
                        let (x0, x1) = ((qs[j] & 0x0F) as i32, (qs[j] >> 4) as i32);
                        if self.ty == GType::Q4_0 {
                            y[j] = (x0 - 8) as f32 * d;
                            y[j + 16] = (x1 - 8) as f32 * d;
                        } else {
                            y[j] = x0 as f32 * d + m;
                            y[j + 16] = x1 as f32 * d + m;
                        }
                    }
                }
            }
            GType::Q5_0 | GType::Q5_1 => {
                for (i, b) in src.chunks_exact(bytes).enumerate() {
                    let d = rd_f16(&b[0..2]);
                    let (m, rest) = if self.ty == GType::Q5_1 { (rd_f16(&b[2..4]), &b[4..]) } else { (0.0, &b[2..]) };
                    let qh = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]);
                    let qs = &rest[4..20];
                    let y = &mut out[i * 32..(i + 1) * 32];
                    for j in 0..16 {
                        let xh0 = (((qh >> j) << 4) & 0x10) as u8;
                        let xh1 = ((qh >> (j + 12)) & 0x10) as u8;
                        let x0 = ((qs[j] & 0x0F) | xh0) as i32;
                        let x1 = ((qs[j] >> 4) | xh1) as i32;
                        if self.ty == GType::Q5_0 {
                            y[j] = (x0 - 16) as f32 * d;
                            y[j + 16] = (x1 - 16) as f32 * d;
                        } else {
                            y[j] = x0 as f32 * d + m;
                            y[j + 16] = x1 as f32 * d + m;
                        }
                    }
                }
            }
            GType::Q8_0 => {
                for (i, b) in src.chunks_exact(bytes).enumerate() {
                    let d = rd_f16(&b[0..2]);
                    for j in 0..32 {
                        out[i * 32 + j] = (b[2 + j] as i8) as f32 * d;
                    }
                }
            }
        }
    }

    /// Every row as f32.
    pub fn to_f32(&self) -> Vec<f32> {
        let mut out = vec![0f32; self.rows * self.cols];
        let nt = threads().min(self.rows.max(1));
        let per = self.rows.div_ceil(nt);
        std::thread::scope(|s| {
            for (ci, chunk) in out.chunks_mut(per * self.cols).enumerate() {
                s.spawn(move || {
                    for (k, row) in chunk.chunks_mut(self.cols).enumerate() {
                        self.row(ci * per + k, row);
                    }
                });
            }
        });
        out
    }

    /// `x` rounded as `ggml_mul_mat` rounds its right operand for this matrix (to the type's `vec_dot_type`).
    pub fn round_input(&self, x: &mut [f32]) {
        match self.ty {
            GType::F32 => {}
            GType::F16 => round_f16(x),
            GType::Q4_0 | GType::Q5_0 | GType::Q8_0 => round_q8(x, true),
            GType::Q4_1 | GType::Q5_1 => round_q8(x, false),
        }
    }
}

/// Each value through fp16 and back.
pub fn round_f16(x: &mut [f32]) {
    for v in x {
        *v = f16::from_f32(*v).to_f32();
    }
}

/// `quantize_row_q8_0` (`d` kept as fp16) or `quantize_row_q8_1` (`d` as f32) and back, per block of 32. The
/// SIMD builds round to nearest even.
fn round_q8(x: &mut [f32], d_f16: bool) {
    for b in x.chunks_mut(32) {
        let amax = b.iter().fold(0f32, |m, v| m.max(v.abs()));
        let d = amax / 127.0;
        let id = if d != 0.0 { 1.0 / d } else { 0.0 };
        let dq = if d_f16 { f16::from_f32(d).to_f32() } else { d };
        for v in b.iter_mut() {
            *v = (*v * id).round_ties_even() * dq;
        }
    }
}

/// How many threads a product runs on (whisper.cpp: `min(4, hardware_concurrency)`).
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get).min(4)
}

/// `ggml_mul_mat(w, x)`: `n` rows of `w.cols` values times `w`'s rows; `n` rows of `w.rows` values.
pub fn mul_mat(x: &[f32], n: usize, w: &Mat) -> Vec<f32> {
    let (k, m) = (w.cols, w.rows);
    let mut xr = x.to_vec();
    for row in xr.chunks_mut(k) {
        w.round_input(row);
    }
    let mut out = vec![0f32; n * m];
    let nt = threads();
    if n <= 4 {
        // A few rows (the decoder): each weight row converted once, dotted with every input row.
        let per = m.div_ceil(nt);
        let parts: Vec<Vec<f32>> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..nt)
                .map(|t| {
                    let xr = &xr;
                    s.spawn(move || {
                        let (r0, r1) = ((t * per).min(m), ((t + 1) * per).min(m));
                        let mut buf = vec![0f32; k];
                        let mut part = vec![0f32; n * (r1 - r0)];
                        for r in r0..r1 {
                            w.row(r, &mut buf);
                            for i in 0..n {
                                part[i * (r1 - r0) + (r - r0)] = dot(&xr[i * k..(i + 1) * k], &buf);
                            }
                        }
                        part
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().expect("mul_mat thread")).collect()
        });
        for (t, part) in parts.into_iter().enumerate() {
            let (r0, r1) = ((t * per).min(m), ((t + 1) * per).min(m));
            for i in 0..n {
                out[i * m + r0..i * m + r1].copy_from_slice(&part[i * (r1 - r0)..(i + 1) * (r1 - r0)]);
            }
        }
        return out;
    }
    let wf = w.to_f32();
    sgemm_rows(&xr, n, k, &wf, m, &mut out);
    out
}

/// `out[n × m] = x[n × k] · wᵀ` (w row-major `m × k`), the rows of `x` split over the threads.
pub fn sgemm_rows(x: &[f32], n: usize, k: usize, w: &[f32], m: usize, out: &mut [f32]) {
    let nt = threads();
    let per = n.div_ceil(nt).max(1);
    std::thread::scope(|s| {
        for (ci, chunk) in out.chunks_mut(per * m).enumerate() {
            let rows = chunk.len() / m;
            let xs = &x[ci * per * k..(ci * per + rows) * k];
            // SAFETY: `xs` holds `rows × k`, `w` `m × k` and `chunk` `rows × m` floats, row-major with the strides given;
            // `chunk` is this thread's own part of `out`.
            s.spawn(move || unsafe {
                matrixmultiply::sgemm(
                    rows,
                    k,
                    m,
                    1.0,
                    xs.as_ptr(),
                    k as isize,
                    1,
                    w.as_ptr(),
                    1,
                    k as isize,
                    0.0,
                    chunk.as_mut_ptr(),
                    m as isize,
                    1,
                );
            });
        }
    });
}

/// f32 dot product.
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    let chunks = a.len() / 8;
    for c in 0..chunks {
        for l in 0..8 {
            acc[l] += a[c * 8 + l] * b[c * 8 + l];
        }
    }
    let mut s = (acc[0] + acc[4]) + (acc[1] + acc[5]) + (acc[2] + acc[6]) + (acc[3] + acc[7]);
    for i in chunks * 8..a.len() {
        s += a[i] * b[i];
    }
    s
}

const GELU_COEF_A: f32 = 0.044715;
const SQRT_2_OVER_PI: f32 = 0.797_884_6;

fn table(f: fn(f32) -> f32) -> Box<[f32]> {
    (0..=u16::MAX).map(|bits| f16::from_f32(f(f16::from_bits(bits).to_f32())).to_f32()).collect()
}

/// `ggml_vec_gelu_f32` with `GGML_GELU_FP16`: the value through fp16, then the fp16 table of `ggml_gelu_f32`.
pub fn gelu(x: &mut [f32]) {
    static T: OnceLock<Box<[f32]>> = OnceLock::new();
    let t = T.get_or_init(|| table(|x| 0.5 * x * (1.0 + (SQRT_2_OVER_PI * x * (1.0 + GELU_COEF_A * x * x)).tanh())));
    for v in x {
        *v = t[f16::from_f32(*v).to_bits() as usize];
    }
}

/// `ggml_soft_max` of one row: `exp` from the fp16 table (`ggml_table_exp_f16`), summed in f64.
pub fn soft_max(row: &mut [f32]) {
    static T: OnceLock<Box<[f32]>> = OnceLock::new();
    let t = T.get_or_init(|| table(f32::exp));
    let max = row.iter().fold(f32::NEG_INFINITY, |m, &v| m.max(v));
    let mut sum = 0f64;
    for v in row.iter_mut() {
        if *v == f32::NEG_INFINITY {
            *v = 0.0;
        } else {
            let e = t[f16::from_f32(*v - max).to_bits() as usize];
            sum += e as f64;
            *v = e;
        }
    }
    let inv = (1.0 / sum) as f32;
    for v in row {
        *v *= inv;
    }
}

/// `ggml_norm` of each row of `x` (width `n`), then `* w + b` (`ggml_mul`, `ggml_add`).
pub fn norm(x: &mut [f32], n: usize, w: &[f32], b: &[f32]) {
    const EPS: f32 = 1e-5;
    for row in x.chunks_mut(n) {
        let sum: f64 = row.iter().map(|&v| v as f64).sum();
        let mean = (sum / n as f64) as f32;
        let mut sum2 = 0f64;
        for v in row.iter_mut() {
            *v -= mean;
            sum2 += (*v * *v) as f64;
        }
        let variance = (sum2 / n as f64) as f32;
        let scale = 1.0 / (variance + EPS).sqrt();
        for ((v, wi), bi) in row.iter_mut().zip(w).zip(b) {
            *v = (*v * scale) * wi + bi;
        }
    }
}

/// `x += b` for each row of `x` (width `b.len()`).
pub fn add_rows(x: &mut [f32], b: &[f32]) {
    for row in x.chunks_mut(b.len()) {
        for (v, bi) in row.iter_mut().zip(b) {
            *v += bi;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q5_0_rows_like_ggml() {
        // One block: d = 0.5, qh bit j set for even j, nibbles j % 16.
        let mut b = vec![0u8; 22];
        b[0..2].copy_from_slice(&f16::from_f32(0.5).to_le_bytes());
        let qh: u32 = 0x5555_5555;
        b[2..6].copy_from_slice(&qh.to_le_bytes());
        for j in 0..16 {
            b[6 + j] = (j as u8) | ((15 - j as u8) << 4);
        }
        let m = Mat::new(1, 32, GType::Q5_0, b);
        let mut row = vec![0f32; 32];
        m.row(0, &mut row);
        for j in 0..16 {
            let x0 = (j as i32 | if (qh >> j) & 1 == 1 { 16 } else { 0 }) - 16;
            let x1 = ((15 - j as i32) | if (qh >> (j + 16)) & 1 == 1 { 16 } else { 0 }) - 16;
            assert_eq!(row[j], x0 as f32 * 0.5);
            assert_eq!(row[j + 16], x1 as f32 * 0.5);
        }
    }

    #[test]
    fn soft_max_sums_to_one() {
        let mut r = vec![1.0, 2.0, f32::NEG_INFINITY, 0.5];
        soft_max(&mut r);
        assert_eq!(r[2], 0.0);
        assert!((r.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        assert!(r[1] > r[0] && r[0] > r[3]);
    }

    #[test]
    fn mul_mat_rounds_like_f16() {
        let w = Mat::new(
            2,
            3,
            GType::F16,
            [1.0f32, 2.0, 3.0, -1.0, 0.5, 0.25].iter().flat_map(|v| f16::from_f32(*v).to_le_bytes()).collect(),
        );
        let x = [0.1f32, 0.2, 0.3];
        let y = mul_mat(&x, 1, &w);
        let r = |v: f32| f16::from_f32(v).to_f32();
        assert_eq!(y[0], dot(&[r(0.1), r(0.2), r(0.3)], &[1.0, 2.0, 3.0]));
        let many = mul_mat(&[x, x, x, x, x, x].concat(), 6, &w);
        assert!((many[5 * 2 + 1] - dot(&[r(0.1), r(0.2), r(0.3)], &[-1.0, 0.5, 0.25])).abs() < 1e-6);
    }
}
