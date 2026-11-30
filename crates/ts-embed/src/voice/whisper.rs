//! v31's whisper voice-query model (`WhisperModel`, src/aq_model.cpp, over whisper.cpp 022756a8): a ggml model
//! file loaded as `whisper_model_load` does, audio turned into its log-mel spectrogram (`log_mel_spectrogram`),
//! the encoder and decoder graphs (`whisper_build_graph_conv/encoder/cross/decoder`) evaluated with ggml's
//! roundings (`super::ggml`), and `whisper_full` with v31's parameters (greedy, `best_of` 5 when the temperature
//! falls back, timestamps on, non-speech tokens suppressed).
//!
//! Deviations:
//! - a multilingual model: v31 sets `detect_language`, with which `whisper_full` returns right after detecting
//!   the language, so every transcription is empty; here the detected language is transcribed;
//! - sampling at a fallback temperature: v31's first decoder keeps one random generator for the life of the model
//!   (results depend on earlier queries); here every transcription starts from the seed (libstdc++'s
//!   `mt19937(0)` and `discrete_distribution`), so the same audio gives the same text;
//! - an f32 model: v31's ggml asserts in the convolution (fp16 kernels only); here it runs.

use super::ggml::{self, GType, Mat, mul_mat};
use std::collections::HashMap;
use std::io::Read;

const SAMPLE_RATE: usize = 16000;
const N_FFT: usize = 400;
const HOP_LENGTH: usize = 160;
const CHUNK_SIZE: usize = 30;
const GGML_FILE_MAGIC: u32 = 0x6767_6d6c;
const QNT_VERSION_FACTOR: i32 = 1000;
/// whisper.cpp's `g_lang` (the number of languages; a language's token is `sot + 1 + id`).
const N_LANG: usize = 100;
/// whisper.cpp's `non_speech_tokens` with v31's punctuation (bazel/whisper.patch: queries are transcribed without it).
const NON_SPEECH: &[&str] = &[
    "\"",
    "#",
    "(",
    ")",
    "*",
    "+",
    "/",
    ":",
    ";",
    "<",
    "=",
    ">",
    "@",
    "[",
    "\\",
    "]",
    "^",
    "_",
    "`",
    "{",
    "|",
    "}",
    "~",
    "「",
    "」",
    "『",
    "』",
    "<<",
    ">>",
    "<<<",
    ">>>",
    "--",
    "---",
    "-(",
    "-[",
    "('",
    "(\"",
    "((",
    "))",
    "(((",
    ")))",
    "[[",
    "]]",
    "{{",
    "}}",
    "♪♪",
    "♪♪♪",
    "♩",
    "♪",
    "♫",
    "♬",
    "♭",
    "♮",
    "♯",
    "!",
    ".",
    ",",
    "?",
    "!",
    "¡",
    "¿",
    "‼",
    "⁉",
];

#[derive(Clone, Copy, Debug)]
struct HParams {
    n_vocab: usize,
    n_audio_ctx: usize,
    n_audio_state: usize,
    n_audio_head: usize,
    n_audio_layer: usize,
    n_text_ctx: usize,
    n_text_state: usize,
    n_text_head: usize,
    n_text_layer: usize,
    n_mels: usize,
}

/// `whisper_vocab`: the tokens as bytes and the special ids.
struct Vocab {
    id_to_token: Vec<Vec<u8>>,
    token_to_id: HashMap<Vec<u8>, usize>,
    eot: usize,
    sot: usize,
    translate: usize,
    transcribe: usize,
    solm: usize,
    prev: usize,
    nosp: usize,
    not: usize,
    beg: usize,
    multilingual: bool,
}

struct EncLayer {
    attn_ln_w: Vec<f32>,
    attn_ln_b: Vec<f32>,
    q_w: Mat,
    q_b: Vec<f32>,
    k_w: Mat,
    v_w: Mat,
    v_b: Vec<f32>,
    o_w: Mat,
    o_b: Vec<f32>,
    mlp_ln_w: Vec<f32>,
    mlp_ln_b: Vec<f32>,
    mlp0_w: Mat,
    mlp0_b: Vec<f32>,
    mlp1_w: Mat,
    mlp1_b: Vec<f32>,
}

struct DecLayer {
    s: EncLayer,
    cross_ln_w: Vec<f32>,
    cross_ln_b: Vec<f32>,
    cross_q_w: Mat,
    cross_q_b: Vec<f32>,
    cross_k_w: Mat,
    cross_v_w: Mat,
    cross_v_b: Vec<f32>,
    cross_o_w: Mat,
    cross_o_b: Vec<f32>,
}

/// A loaded model.
pub struct Whisper {
    hp: HParams,
    filters: Vec<f32>,
    n_fft_bins: usize,
    vocab: Vocab,
    e_pe: Vec<f32>,
    conv1_w: Vec<f32>,
    conv1_b: Vec<f32>,
    conv2_w: Vec<f32>,
    conv2_b: Vec<f32>,
    e_ln_w: Vec<f32>,
    e_ln_b: Vec<f32>,
    enc: Vec<EncLayer>,
    d_pe: Vec<f32>,
    d_te: Mat,
    d_ln_w: Vec<f32>,
    d_ln_b: Vec<f32>,
    dec: Vec<DecLayer>,
}

fn rd_i32(r: &mut impl Read) -> Option<i32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(i32::from_le_bytes(b))
}

fn rd_bytes(r: &mut impl Read, n: usize) -> Option<Vec<u8>> {
    let mut v = vec![0u8; n];
    r.read_exact(&mut v).ok()?;
    Some(v)
}

/// The tensors of the file by name: shape (`ne`), type, bytes.
type Tensors = HashMap<String, ([usize; 3], GType, Vec<u8>)>;

/// The tensor `name`, if the file has it with this shape and type (whisper.cpp fails the load otherwise).
fn take(t: &mut Tensors, name: &str, ne: [usize; 3], ty: GType) -> Option<Vec<u8>> {
    let (fne, fty, data) = t.remove(name)?;
    (fne == ne && fty == ty).then_some(data)
}

fn f32v(b: Vec<u8>) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

fn vec_f32(t: &mut Tensors, name: &str, n: usize) -> Option<Vec<f32>> {
    take(t, name, [n, 1, 1], GType::F32).map(f32v)
}

fn mat(t: &mut Tensors, name: &str, cols: usize, rows: usize, wtype: GType) -> Option<Mat> {
    take(t, name, [cols, rows, 1], wtype).map(|d| Mat::new(rows, cols, wtype, d))
}

/// An attention block's tensors (`attn` or `cross_attn`; the MLP with `attn`).
fn layer(t: &mut Tensors, p: &str, attn: &str, n: usize, wtype: GType) -> Option<EncLayer> {
    let attn_ln_w = vec_f32(t, &format!("{p}.{attn}_ln.weight"), n)?;
    let attn_ln_b = vec_f32(t, &format!("{p}.{attn}_ln.bias"), n)?;
    let q_w = mat(t, &format!("{p}.{attn}.query.weight"), n, n, wtype)?;
    let q_b = vec_f32(t, &format!("{p}.{attn}.query.bias"), n)?;
    let k_w = mat(t, &format!("{p}.{attn}.key.weight"), n, n, wtype)?;
    let v_w = mat(t, &format!("{p}.{attn}.value.weight"), n, n, wtype)?;
    let v_b = vec_f32(t, &format!("{p}.{attn}.value.bias"), n)?;
    let o_w = mat(t, &format!("{p}.{attn}.out.weight"), n, n, wtype)?;
    let o_b = vec_f32(t, &format!("{p}.{attn}.out.bias"), n)?;
    let empty = || Mat::new(0, 0, GType::F32, Vec::new());
    let (mlp_ln_w, mlp_ln_b, mlp0_w, mlp0_b, mlp1_w, mlp1_b) = if attn == "attn" {
        (
            vec_f32(t, &format!("{p}.mlp_ln.weight"), n)?,
            vec_f32(t, &format!("{p}.mlp_ln.bias"), n)?,
            mat(t, &format!("{p}.mlp.0.weight"), n, 4 * n, wtype)?,
            vec_f32(t, &format!("{p}.mlp.0.bias"), 4 * n)?,
            mat(t, &format!("{p}.mlp.2.weight"), 4 * n, n, wtype)?,
            vec_f32(t, &format!("{p}.mlp.2.bias"), n)?,
        )
    } else {
        (Vec::new(), Vec::new(), empty(), Vec::new(), empty(), Vec::new())
    };
    Some(EncLayer {
        attn_ln_w,
        attn_ln_b,
        q_w,
        q_b,
        k_w,
        v_w,
        v_b,
        o_w,
        o_b,
        mlp_ln_w,
        mlp_ln_b,
        mlp0_w,
        mlp0_b,
        mlp1_w,
        mlp1_b,
    })
}

impl Whisper {
    /// `whisper_init_from_file`: None when the file is not a whisper model this port reads.
    pub fn load(path: &std::path::Path) -> Option<Whisper> {
        let mut r = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(path).ok()?);
        if rd_i32(&mut r)? as u32 != GGML_FILE_MAGIC {
            return None;
        }
        let mut h = [0i32; 11];
        for v in &mut h {
            *v = rd_i32(&mut r)?;
        }
        if h[..10].iter().any(|&v| v <= 0) {
            return None;
        }
        let u = |i: usize| h[i] as usize;
        let hp = HParams {
            n_vocab: u(0),
            n_audio_ctx: u(1),
            n_audio_state: u(2),
            n_audio_head: u(3),
            n_audio_layer: u(4),
            n_text_ctx: u(5),
            n_text_state: u(6),
            n_text_head: u(7),
            n_text_layer: u(8),
            n_mels: u(9),
        };
        if hp.n_text_state != hp.n_audio_state
            || !hp.n_audio_state.is_multiple_of(hp.n_audio_head)
            || !hp.n_text_state.is_multiple_of(hp.n_text_head)
        {
            return None;
        }
        let wtype = GType::from_ftype(h[10] % QNT_VERSION_FACTOR)?;
        // The convolutions are fp16 unless the model is f32.
        let vtype = if wtype == GType::F32 { GType::F32 } else { GType::F16 };

        // Mel filters.
        let (n_mel, n_fft) = (usize::try_from(rd_i32(&mut r)?).ok()?, usize::try_from(rd_i32(&mut r)?).ok()?);
        let fb = rd_bytes(&mut r, n_mel.checked_mul(n_fft)?.checked_mul(4)?)?;
        let filters: Vec<f32> = fb.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();

        // Vocabulary.
        let n_words = usize::try_from(rd_i32(&mut r)?).ok()?;
        let mut id_to_token = vec![Vec::new(); n_words.max(hp.n_vocab)];
        let mut token_to_id = HashMap::new();
        for (i, slot) in id_to_token.iter_mut().enumerate().take(n_words) {
            let len = rd_i32(&mut r)? as u32 as usize;
            let w = rd_bytes(&mut r, len)?;
            token_to_id.insert(w.clone(), i);
            *slot = w;
        }
        let multilingual = hp.n_vocab >= 51865;
        let mut v = Vocab {
            id_to_token,
            token_to_id,
            eot: 50256,
            sot: 50257,
            translate: 50357,
            transcribe: 50358,
            solm: 50359,
            prev: 50360,
            nosp: 50361,
            not: 50362,
            beg: 50363,
            multilingual,
        };
        if multilingual {
            v.eot += 1;
            v.sot += 1;
            let num_languages = hp.n_vocab as i64 - 51765 - 1;
            let dt = num_languages - 98;
            for t in
                [&mut v.translate, &mut v.transcribe, &mut v.solm, &mut v.prev, &mut v.nosp, &mut v.not, &mut v.beg]
            {
                *t = (*t as i64 + dt) as usize;
            }
        }
        if v.beg >= hp.n_vocab {
            return None;
        }
        for i in n_words..hp.n_vocab {
            let w = if i > v.beg {
                format!("[_TT_{}]", i - v.beg)
            } else if i == v.eot {
                "[_EOT_]".into()
            } else if i == v.sot {
                "[_SOT_]".into()
            } else if i == v.translate {
                "[_TRANSLATE_]".into()
            } else if i == v.transcribe {
                "[_TRANSCRIBE_]".into()
            } else if i == v.solm {
                "[_SOLM_]".into()
            } else if i == v.prev {
                "[_PREV_]".into()
            } else if i == v.nosp {
                "[_NOSP_]".into()
            } else if i == v.not {
                "[_NOT_]".into()
            } else if i == v.beg {
                "[_BEG_]".into()
            } else {
                // Language tokens are named after their language in whisper.cpp; only the text matters here.
                format!("[_extra_token_{i}]")
            };
            v.token_to_id.insert(w.clone().into_bytes(), i);
            v.id_to_token[i] = w.into_bytes();
        }
        if !v.token_to_id.contains_key(&b" "[..]) {
            return None;
        }

        // Tensors.
        let mut tensors: Tensors = HashMap::new();
        while let Some(n_dims) = rd_i32(&mut r) {
            let (len, ttype) = (rd_i32(&mut r)?, rd_i32(&mut r)?);
            if !(1..=3).contains(&n_dims) || len < 0 {
                return None;
            }
            let mut ne = [1usize; 3];
            for d in ne.iter_mut().take(n_dims as usize) {
                *d = usize::try_from(rd_i32(&mut r)?).ok()?;
            }
            let name = String::from_utf8(rd_bytes(&mut r, len as usize)?).ok()?;
            let ty = GType::from_id(ttype)?;
            let bytes = ty.nbytes(ne[0].checked_mul(ne[1])?.checked_mul(ne[2])?)?;
            tensors.insert(name, (ne, ty, rd_bytes(&mut r, bytes)?));
        }
        Self::build(hp, filters, n_fft, v, wtype, vtype, tensors)
    }

    fn build(
        hp: HParams,
        filters: Vec<f32>,
        n_fft_bins: usize,
        vocab: Vocab,
        wtype: GType,
        vtype: GType,
        mut t: Tensors,
    ) -> Option<Whisper> {
        let expected = 11 + 15 * hp.n_audio_layer + 24 * hp.n_text_layer;
        if t.len() != expected || filters.len() != hp.n_mels * n_fft_bins || n_fft_bins != 1 + N_FFT / 2 {
            return None;
        }
        let (ns, na, nt, nv) = (hp.n_audio_state, hp.n_audio_ctx, hp.n_text_ctx, hp.n_vocab);
        let t = &mut t;
        let e_pe = take(t, "encoder.positional_embedding", [ns, na, 1], GType::F32).map(f32v)?;
        // Convolution kernels as f32 values of their fp16 (ggml's im2col converts both operands to fp16).
        let conv = |data: Vec<u8>, rows: usize, cols: usize| -> Vec<f32> {
            let mut w = Mat::new(rows, cols, vtype, data).to_f32();
            ggml::round_f16(&mut w);
            w
        };
        let conv1_w = conv(take(t, "encoder.conv1.weight", [3, hp.n_mels, ns], vtype)?, ns, 3 * hp.n_mels);
        let conv1_b = take(t, "encoder.conv1.bias", [1, ns, 1], GType::F32).map(f32v)?;
        let conv2_w = conv(take(t, "encoder.conv2.weight", [3, ns, ns], vtype)?, ns, 3 * ns);
        let conv2_b = take(t, "encoder.conv2.bias", [1, ns, 1], GType::F32).map(f32v)?;
        let e_ln_w = vec_f32(t, "encoder.ln_post.weight", ns)?;
        let e_ln_b = vec_f32(t, "encoder.ln_post.bias", ns)?;
        let mut enc = Vec::new();
        for i in 0..hp.n_audio_layer {
            enc.push(layer(t, &format!("encoder.blocks.{i}"), "attn", ns, wtype)?);
        }
        let d_pe = take(t, "decoder.positional_embedding", [ns, nt, 1], GType::F32).map(f32v)?;
        let d_te = take(t, "decoder.token_embedding.weight", [ns, nv, 1], wtype).map(|d| Mat::new(nv, ns, wtype, d))?;
        let d_ln_w = vec_f32(t, "decoder.ln.weight", ns)?;
        let d_ln_b = vec_f32(t, "decoder.ln.bias", ns)?;
        let mut dec = Vec::new();
        for i in 0..hp.n_text_layer {
            let p = format!("decoder.blocks.{i}");
            let s = layer(t, &p, "attn", ns, wtype)?;
            let c = layer(t, &p, "cross_attn", ns, wtype)?;
            dec.push(DecLayer {
                s,
                cross_ln_w: c.attn_ln_w,
                cross_ln_b: c.attn_ln_b,
                cross_q_w: c.q_w,
                cross_q_b: c.q_b,
                cross_k_w: c.k_w,
                cross_v_w: c.v_w,
                cross_v_b: c.v_b,
                cross_o_w: c.o_w,
                cross_o_b: c.o_b,
            });
        }
        if !t.is_empty() {
            return None;
        }
        Some(Whisper {
            hp,
            filters,
            n_fft_bins,
            vocab,
            e_pe,
            conv1_w,
            conv1_b,
            conv2_w,
            conv2_b,
            e_ln_w,
            e_ln_b,
            enc,
            d_pe,
            d_te,
            d_ln_w,
            d_ln_b,
            dec,
        })
    }
}

// ---------------------------------------------------------------------------------------------------
// Log-mel spectrogram (whisper.cpp `log_mel_spectrogram`).

struct Mel {
    n_len: usize,
    n_len_org: usize,
    n_mel: usize,
    data: Vec<f32>,
}

struct Trig {
    sin: Vec<f32>,
    cos: Vec<f32>,
}

fn trig() -> &'static Trig {
    static T: std::sync::OnceLock<Trig> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let theta = |i: usize| (2.0 * std::f64::consts::PI * i as f64) / N_FFT as f64;
        Trig {
            sin: (0..N_FFT).map(|i| (theta(i) as f32).sin()).collect(),
            cos: (0..N_FFT).map(|i| (theta(i) as f32).cos()).collect(),
        }
    })
}

/// whisper.cpp's naive DFT (odd lengths).
fn dft(input: &[f32], out: &mut Vec<f32>) {
    let n = input.len();
    let t = trig();
    let step = N_FFT / n;
    out.clear();
    out.resize(n * 2, 0.0);
    for k in 0..n {
        let (mut re, mut im) = (0f32, 0f32);
        for (j, x) in input.iter().enumerate() {
            let idx = (k * j * step) % N_FFT;
            re += x * t.cos[idx];
            im -= x * t.sin[idx];
        }
        out[k * 2] = re;
        out[k * 2 + 1] = im;
    }
}

/// whisper.cpp's Cooley-Tukey FFT of a real input.
fn fft(input: &[f32], out: &mut Vec<f32>) {
    let n = input.len();
    if n == 1 {
        out.clear();
        out.extend([input[0], 0.0]);
        return;
    }
    if n % 2 == 1 {
        return dft(input, out);
    }
    let even: Vec<f32> = input.iter().step_by(2).copied().collect();
    let odd: Vec<f32> = input.iter().skip(1).step_by(2).copied().collect();
    let (mut ef, mut of) = (Vec::new(), Vec::new());
    fft(&even, &mut ef);
    fft(&odd, &mut of);
    let t = trig();
    let step = N_FFT / n;
    out.clear();
    out.resize(n * 2, 0.0);
    for k in 0..n / 2 {
        let idx = k * step;
        let (re, im) = (t.cos[idx], -t.sin[idx]);
        let (re_odd, im_odd) = (of[2 * k], of[2 * k + 1]);
        out[2 * k] = ef[2 * k] + re * re_odd - im * im_odd;
        out[2 * k + 1] = ef[2 * k + 1] + re * im_odd + im * re_odd;
        out[2 * (k + n / 2)] = ef[2 * k] - re * re_odd + im * im_odd;
        out[2 * (k + n / 2) + 1] = ef[2 * k + 1] - re * im_odd - im * re_odd;
    }
}

impl Whisper {
    fn log_mel(&self, samples: &[f32]) -> Mel {
        let n = samples.len();
        // `0.5*(1.0 - cosf((2.0*M_PI*i)/length))`: cosf of the f32 angle, the rest in f64.
        let hann: Vec<f32> = (0..N_FFT)
            .map(|i| {
                let c = (((2.0 * std::f64::consts::PI * i as f64) / N_FFT as f64) as f32).cos();
                (0.5 * (1.0 - c as f64)) as f32
            })
            .collect();
        let pad1 = SAMPLE_RATE * 30;
        let pad2 = N_FFT / 2;
        let mut padded = vec![0f32; n + pad1 + pad2 * 2];
        padded[pad2..pad2 + n].copy_from_slice(samples);
        // Reflect the first 200 samples (`reverse_copy(samples + 1, samples + 201)`).
        for i in 0..pad2 {
            padded[pad2 - 1 - i] = samples.get(1 + i).copied().unwrap_or(0.0);
        }
        let n_mel = self.hp.n_mels;
        let n_len = (padded.len() - N_FFT) / HOP_LENGTH;
        let n_len_org = (1 + (n + pad2).saturating_sub(N_FFT) / HOP_LENGTH).min(n_len);
        let n_samples = n + pad2;
        let n_frames = (n_samples / HOP_LENGTH + 1).min(n_len);
        let mut data = vec![(1e-10f64).log10() as f32; n_mel * n_len];
        let nt = ggml::threads();
        let n_fft = self.n_fft_bins;
        let cols: Vec<Vec<f32>> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..nt)
                .map(|ith| {
                    let (hann, padded) = (&hann, &padded);
                    s.spawn(move || {
                        let mut out = Vec::new();
                        let mut fft_in = vec![0f32; N_FFT];
                        let mut fft_out = Vec::new();
                        let mut i = ith;
                        while i < n_frames {
                            let offset = i * HOP_LENGTH;
                            let m = N_FFT.min(n_samples - offset);
                            for j in 0..m {
                                fft_in[j] = hann[j] * padded[offset + j];
                            }
                            fft_in[m..].iter_mut().for_each(|v| *v = 0.0);
                            fft(&fft_in, &mut fft_out);
                            for j in 0..N_FFT {
                                fft_out[j] = fft_out[2 * j] * fft_out[2 * j] + fft_out[2 * j + 1] * fft_out[2 * j + 1];
                            }
                            for j in 0..n_mel {
                                let f = &self.filters[j * n_fft..(j + 1) * n_fft];
                                let mut sum = 0f64;
                                let mut k = 0;
                                while k + 3 < n_fft {
                                    sum += (fft_out[k] * f[k]
                                        + fft_out[k + 1] * f[k + 1]
                                        + fft_out[k + 2] * f[k + 2]
                                        + fft_out[k + 3] * f[k + 3]) as f64;
                                    k += 4;
                                }
                                while k < n_fft {
                                    sum += (fft_out[k] * f[k]) as f64;
                                    k += 1;
                                }
                                out.push(sum.max(1e-10).log10() as f32);
                            }
                            i += nt;
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().expect("mel thread")).collect()
        });
        for (ith, col) in cols.into_iter().enumerate() {
            for (c, frame) in col.chunks(n_mel).enumerate() {
                let i = ith + c * nt;
                for (j, v) in frame.iter().enumerate() {
                    data[j * n_len + i] = *v;
                }
            }
        }
        let mut mmax = -1e20f64;
        for &v in &data {
            if v as f64 > mmax {
                mmax = v as f64;
            }
        }
        mmax -= 8.0;
        for v in &mut data {
            if (*v as f64) < mmax {
                *v = mmax as f32;
            }
            *v = ((*v as f64 + 4.0) / 4.0) as f32;
        }
        Mel { n_len, n_len_org, n_mel, data }
    }
}

// ---------------------------------------------------------------------------------------------------
// Encoder (`whisper_build_graph_conv`, `_encoder`, `_cross`).

/// The cross-attention memory of an encoded window: per decoder layer, keys (scaled) and values, fp16-rounded,
/// `n_audio_ctx` rows of `n_state`.
struct Cross {
    k: Vec<Vec<f32>>,
    v: Vec<Vec<f32>>,
}

/// `out[i × m]` = im2col(x) · wᵀ: a 1-D convolution of `x` (`len` rows of `ic` channels) with kernel width 3,
/// padding 1 and `stride`, the input rounded to fp16 as `ggml_im2col` stores it.
fn conv1d(x: &[f32], len: usize, ic: usize, w: &[f32], oc: usize, stride: usize) -> (Vec<f32>, usize) {
    let ol = (len + 2 - 3) / stride + 1;
    let k = ic * 3;
    let mut cols = vec![0f32; ol * k];
    for t in 0..ol {
        let row = &mut cols[t * k..(t + 1) * k];
        for c in 0..ic {
            for kk in 0..3 {
                let idx = (t * stride + kk) as isize - 1;
                if idx >= 0 && (idx as usize) < len {
                    row[c * 3 + kk] = x[idx as usize * ic + c];
                }
            }
        }
    }
    ggml::round_f16(&mut cols);
    let mut out = vec![0f32; ol * oc];
    ggml::sgemm_rows(&cols, ol, k, w, oc, &mut out);
    (out, ol)
}

impl Whisper {
    fn encode(&self, mel: &Mel, seek: usize) -> Cross {
        let hp = &self.hp;
        let (n_ctx, ns, nh) = (hp.n_audio_ctx, hp.n_audio_state, hp.n_audio_head);
        let d = ns / nh;
        // The window of 2·n_ctx frames from `seek`, zeros past the spectrogram, as [frame][mel].
        let mut x = vec![0f32; 2 * n_ctx * mel.n_mel];
        let (i0, i1) = (seek.min(mel.n_len), (seek + 2 * n_ctx).min(mel.n_len));
        for j in 0..mel.n_mel {
            for i in i0..i1 {
                x[(i - i0) * mel.n_mel + j] = mel.data[j * mel.n_len + i];
            }
        }
        let (mut h, l1) = conv1d(&x, 2 * n_ctx, mel.n_mel, &self.conv1_w, ns, 1);
        ggml::add_rows(&mut h, &self.conv1_b);
        ggml::gelu(&mut h);
        let (mut h, l2) = conv1d(&h, l1, ns, &self.conv2_w, ns, 2);
        ggml::add_rows(&mut h, &self.conv2_b);
        ggml::gelu(&mut h);
        debug_assert_eq!(l2, n_ctx);
        for (v, p) in h.iter_mut().zip(&self.e_pe[..n_ctx * ns]) {
            *v += p;
        }
        let mut inp = h;
        let kq_scale = 1.0f32 / (ns as f32 / nh as f32).sqrt();
        for layer in &self.enc {
            let mut cur = inp.clone();
            ggml::norm(&mut cur, ns, &layer.attn_ln_w, &layer.attn_ln_b);
            let mut q = mul_mat(&cur, n_ctx, &layer.q_w);
            ggml::add_rows(&mut q, &layer.q_b);
            let mut k = mul_mat(&cur, n_ctx, &layer.k_w);
            let mut v = mul_mat(&cur, n_ctx, &layer.v_w);
            ggml::add_rows(&mut v, &layer.v_b);
            // K and V are copied to fp16; Q is converted to fp16 by the product with K.
            ggml::round_f16(&mut q);
            ggml::round_f16(&mut k);
            ggml::round_f16(&mut v);
            let att = self.attention_full(&q, &k, &v, n_ctx, ns, nh, d, kq_scale);
            let mut proj = mul_mat(&att, n_ctx, &layer.o_w);
            ggml::add_rows(&mut proj, &layer.o_b);
            for (p, i) in proj.iter_mut().zip(&inp) {
                *p += i;
            }
            inp = feed_forward(proj, n_ctx, ns, layer);
        }
        ggml::norm(&mut inp, ns, &self.e_ln_w, &self.e_ln_b);
        // Cross-attention memory.
        // `pow(float(n_state)/n_head, -0.25)`, in f64.
        let k_scale = ((ns as f32 / nh as f32) as f64).powf(-0.25) as f32;
        let mut cross = Cross { k: Vec::new(), v: Vec::new() };
        for layer in &self.dec {
            let mut k = mul_mat(&inp, n_ctx, &layer.cross_k_w);
            for x in &mut k {
                *x *= k_scale;
            }
            ggml::round_f16(&mut k);
            let mut v = mul_mat(&inp, n_ctx, &layer.cross_v_w);
            ggml::add_rows(&mut v, &layer.cross_v_b);
            ggml::round_f16(&mut v);
            cross.k.push(k);
            cross.v.push(v);
        }
        cross
    }

    /// The encoder's self-attention over `n` rows (heads in parallel): softmax(scale·Q·Kᵀ)·V, the probabilities
    /// rounded to fp16 for the product with V.
    #[allow(clippy::too_many_arguments)]
    fn attention_full(
        &self,
        q: &[f32],
        k: &[f32],
        v: &[f32],
        n: usize,
        ns: usize,
        nh: usize,
        d: usize,
        scale: f32,
    ) -> Vec<f32> {
        let nt = ggml::threads().min(nh);
        let heads: Vec<(usize, Vec<f32>)> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..nt)
                .map(|t| {
                    s.spawn(move || {
                        let mut out = Vec::new();
                        let mut sc = vec![0f32; n * n];
                        let mut h = t;
                        while h < nh {
                            // SAFETY: `q` and `k` hold `n` rows of `ns` floats; head `h`'s `d` columns start at `h × d`
                            // (`(h + 1) × d ≤ ns`), so the reads end inside them; `sc` holds `n × n`.
                            unsafe {
                                matrixmultiply::sgemm(
                                    n,
                                    d,
                                    n,
                                    1.0,
                                    q[h * d..].as_ptr(),
                                    ns as isize,
                                    1,
                                    k[h * d..].as_ptr(),
                                    1,
                                    ns as isize,
                                    0.0,
                                    sc.as_mut_ptr(),
                                    n as isize,
                                    1,
                                );
                            }
                            for row in sc.chunks_mut(n) {
                                for x in row.iter_mut() {
                                    *x *= scale;
                                }
                                ggml::soft_max(row);
                                ggml::round_f16(row);
                            }
                            let mut o = vec![0f32; n * d];
                            // SAFETY: as above for `v`; `sc` holds `n × n` and `o` `n × d`.
                            unsafe {
                                matrixmultiply::sgemm(
                                    n,
                                    n,
                                    d,
                                    1.0,
                                    sc.as_ptr(),
                                    n as isize,
                                    1,
                                    v[h * d..].as_ptr(),
                                    ns as isize,
                                    1,
                                    0.0,
                                    o.as_mut_ptr(),
                                    d as isize,
                                    1,
                                );
                            }
                            out.push((h, o));
                            h += nt;
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().expect("attention thread")).collect()
        });
        let mut out = vec![0f32; n * ns];
        for (h, o) in heads {
            for i in 0..n {
                out[i * ns + h * d..i * ns + (h + 1) * d].copy_from_slice(&o[i * d..(i + 1) * d]);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------
// Decoder (`whisper_build_graph_decoder`).

/// One sequence's self-attention memory: per layer, the keys (scaled) and values of its tokens, fp16-rounded.
#[derive(Clone, Default)]
struct KvCache {
    k: Vec<Vec<f32>>,
    v: Vec<Vec<f32>>,
}

/// softmax(q·Kᵀ)·V for one head (`q.len()` wide) over `rows` keys (row stride `ns`, offset `off`), q and K
/// fp16-rounded.
/// A layer's feed-forward block over `inp` (`n` rows of `ns`): norm, `mlp0`, GELU, `mlp1`, plus `inp` (whisper.cpp's
/// `ffn` of the encoder and decoder layers alike).
fn feed_forward(inp: Vec<f32>, n: usize, ns: usize, layer: &EncLayer) -> Vec<f32> {
    let mut cur = inp.clone();
    ggml::norm(&mut cur, ns, &layer.mlp_ln_w, &layer.mlp_ln_b);
    let mut f = mul_mat(&cur, n, &layer.mlp0_w);
    ggml::add_rows(&mut f, &layer.mlp0_b);
    ggml::gelu(&mut f);
    let mut f = mul_mat(&f, n, &layer.mlp1_w);
    ggml::add_rows(&mut f, &layer.mlp1_b);
    for (a, b) in f.iter_mut().zip(&inp) {
        *a += b;
    }
    f
}

fn attend(q: &[f32], k: &[f32], v: &[f32], rows: usize, ns: usize, off: usize, out: &mut [f32]) {
    let d = q.len();
    let mut s: Vec<f32> = (0..rows).map(|j| ggml::dot(q, &k[j * ns + off..j * ns + off + d])).collect();
    ggml::soft_max(&mut s);
    ggml::round_f16(&mut s);
    out.iter_mut().for_each(|o| *o = 0.0);
    for (j, p) in s.iter().enumerate() {
        if *p == 0.0 {
            continue;
        }
        let vr = &v[j * ns + off..j * ns + off + d];
        for (o, x) in out.iter_mut().zip(vr) {
            *o += p * x;
        }
    }
}

impl Whisper {
    /// The decoder over `tokens` at positions `pos0..`, appending to `kv`; the logits of the last token.
    fn decode(&self, tokens: &[usize], pos0: usize, kv: &mut KvCache, cross: &Cross) -> Vec<f32> {
        let hp = &self.hp;
        let (ns, nh, n) = (hp.n_text_state, hp.n_text_head, tokens.len());
        let d = ns / nh;
        let n_audio = hp.n_audio_ctx;
        let kq_scale = ((ns as f32 / nh as f32) as f64).powf(-0.25) as f32;
        if kv.k.is_empty() {
            kv.k = vec![Vec::new(); self.dec.len()];
            kv.v = vec![Vec::new(); self.dec.len()];
        }
        let mut x = vec![0f32; n * ns];
        let mut row = vec![0f32; ns];
        for (t, &tok) in tokens.iter().enumerate() {
            self.d_te.row(tok, &mut row);
            let pe = &self.d_pe[(pos0 + t) * ns..(pos0 + t + 1) * ns];
            for ((o, a), b) in x[t * ns..(t + 1) * ns].iter_mut().zip(&row).zip(pe) {
                *o = a + b;
            }
        }
        let mut inp = x;
        for (il, layer) in self.dec.iter().enumerate() {
            let s = &layer.s;
            let mut cur = inp.clone();
            ggml::norm(&mut cur, ns, &s.attn_ln_w, &s.attn_ln_b);
            let mut q = mul_mat(&cur, n, &s.q_w);
            ggml::add_rows(&mut q, &s.q_b);
            q.iter_mut().for_each(|v| *v *= kq_scale);
            let mut k = mul_mat(&cur, n, &s.k_w);
            k.iter_mut().for_each(|v| *v *= kq_scale);
            ggml::round_f16(&mut k);
            let mut v = mul_mat(&cur, n, &s.v_w);
            ggml::add_rows(&mut v, &s.v_b);
            ggml::round_f16(&mut v);
            kv.k[il].extend_from_slice(&k);
            kv.v[il].extend_from_slice(&v);
            ggml::round_f16(&mut q);
            let past = kv.k[il].len() / ns - n;
            let mut att = vec![0f32; n * ns];
            for t in 0..n {
                for h in 0..nh {
                    let (qs, os) = (&q[t * ns + h * d..t * ns + (h + 1) * d], h * d);
                    attend(qs, &kv.k[il], &kv.v[il], past + t + 1, ns, os, &mut att[t * ns + os..t * ns + os + d]);
                }
            }
            let mut proj = mul_mat(&att, n, &s.o_w);
            ggml::add_rows(&mut proj, &s.o_b);
            for (p, i) in proj.iter_mut().zip(&inp) {
                *p += i;
            }
            let inp_ca = proj;
            // Cross-attention.
            let mut cur = inp_ca.clone();
            ggml::norm(&mut cur, ns, &layer.cross_ln_w, &layer.cross_ln_b);
            let mut q = mul_mat(&cur, n, &layer.cross_q_w);
            ggml::add_rows(&mut q, &layer.cross_q_b);
            q.iter_mut().for_each(|v| *v *= kq_scale);
            ggml::round_f16(&mut q);
            let mut att = vec![0f32; n * ns];
            for t in 0..n {
                for h in 0..nh {
                    let (qs, os) = (&q[t * ns + h * d..t * ns + (h + 1) * d], h * d);
                    attend(qs, &cross.k[il], &cross.v[il], n_audio, ns, os, &mut att[t * ns + os..t * ns + os + d]);
                }
            }
            let mut proj = mul_mat(&att, n, &layer.cross_o_w);
            ggml::add_rows(&mut proj, &layer.cross_o_b);
            for (p, i) in proj.iter_mut().zip(&inp_ca) {
                *p += i;
            }
            inp = feed_forward(proj, n, ns, s);
        }
        let mut last = inp[(n - 1) * ns..].to_vec();
        ggml::norm(&mut last, ns, &self.d_ln_w, &self.d_ln_b);
        mul_mat(&last, 1, &self.d_te)
    }
}

// ---------------------------------------------------------------------------------------------------
// Decoding (`whisper_full_with_state`, `whisper_process_logits`, `whisper_sample_token`).

/// libstdc++'s `std::mt19937`.
#[derive(Clone)]
struct Mt19937 {
    mt: [u32; 624],
    idx: usize,
}

impl Mt19937 {
    fn new(seed: u32) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = seed;
        for i in 1..624 {
            mt[i] = 1_812_433_253u32.wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_add(i as u32);
        }
        Mt19937 { mt, idx: 624 }
    }

    fn next_u32(&mut self) -> u32 {
        if self.idx >= 624 {
            for i in 0..624 {
                let y = (self.mt[i] & 0x8000_0000) | (self.mt[(i + 1) % 624] & 0x7fff_ffff);
                let mut v = self.mt[(i + 397) % 624] ^ (y >> 1);
                if y & 1 != 0 {
                    v ^= 0x9908_b0df;
                }
                self.mt[i] = v;
            }
            self.idx = 0;
        }
        let mut y = self.mt[self.idx];
        self.idx += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    /// libstdc++'s `generate_canonical<double, 53>` over a 32-bit engine (two draws).
    fn canonical(&mut self) -> f64 {
        let r = 4_294_967_296.0f64;
        let mut sum = 0f64;
        let mut tmp = 1f64;
        for _ in 0..2 {
            sum += self.next_u32() as f64 * tmp;
            tmp *= r;
        }
        let ret = sum / tmp;
        if ret >= 1.0 { 1.0 - f64::EPSILON / 2.0 } else { ret }
    }

    /// libstdc++'s `discrete_distribution<int>` over `weights`.
    fn discrete(&mut self, weights: &[f32]) -> usize {
        if weights.len() < 2 {
            return 0;
        }
        let sum: f64 = weights.iter().map(|&w| w as f64).sum();
        let mut cp = Vec::with_capacity(weights.len());
        let mut acc = 0f64;
        for &w in weights {
            acc += w as f64 / sum;
            cp.push(acc);
        }
        *cp.last_mut().expect("weights") = 1.0;
        let p = self.canonical();
        cp.partition_point(|&c| c < p)
    }
}

#[derive(Clone, Copy)]
struct TokenData {
    id: usize,
    plog: f32,
}

#[derive(Clone, Default)]
struct Sequence {
    tokens: Vec<TokenData>,
    result_len: usize,
    sum_logprobs_all: f64,
    sum_logprobs: f64,
    avg_logprobs: f64,
    entropy: f64,
    score: f64,
}

#[derive(Clone)]
struct Decoder {
    seq: Sequence,
    kv: KvCache,
    seek_delta: usize,
    failed: bool,
    completed: bool,
    has_ts: bool,
    probs: Vec<f32>,
    logprobs: Vec<f32>,
    rng: Mt19937,
}

/// v31's parameters (`whisper_full_default_params(GREEDY)` with `suppress_non_speech_tokens`).
const BEST_OF: usize = 5;
const MAX_INITIAL_TS: f32 = 1.0;
const ENTROPY_THOLD: f64 = 2.4;
const LOGPROB_THOLD: f64 = -1.0;
const TEMPERATURE_INC: f32 = 0.2;

impl Whisper {
    /// `whisper_process_logits`: the filters, then log-probabilities and probabilities.
    fn process_logits(
        &self,
        logits: &mut [f32],
        tokens: &[TokenData],
        has_ts: bool,
        seek_delta: usize,
        temperature: f32,
    ) -> (Vec<f32>, Vec<f32>) {
        let v = &self.vocab;
        let n = logits.len();
        let ninf = f32::NEG_INFINITY;
        if temperature > 0.0 {
            logits.iter_mut().for_each(|l| *l /= temperature);
        }
        if tokens.is_empty() {
            logits[v.eot] = ninf;
            logits[v.token_to_id[&b" "[..]]] = ninf;
        }
        logits[v.not] = ninf;
        logits[v.sot] = ninf;
        logits[v.nosp] = ninf;
        logits[v.solm] = ninf;
        logits[v.translate] = ninf;
        logits[v.transcribe] = ninf;
        logits[v.prev] = ninf;
        for i in 0..N_LANG {
            if let Some(l) = logits.get_mut(v.sot + 1 + i) {
                *l = ninf;
            }
        }
        for t in NON_SPEECH {
            for s in [t.as_bytes().to_vec(), [b" ", t.as_bytes()].concat()] {
                if let Some(&id) = v.token_to_id.get(&s) {
                    logits[id] = ninf;
                }
            }
        }
        for s in [&b" -"[..], &b" '"[..]] {
            if let Some(&id) = v.token_to_id.get(s) {
                logits[id] = ninf;
            }
        }
        let last_ts = tokens.last().is_some_and(|t| t.id >= v.beg);
        let penult_ts = tokens.len() < 2 || tokens[tokens.len() - 2].id >= v.beg;
        if last_ts {
            if penult_ts {
                logits[v.beg..].iter_mut().for_each(|l| *l = ninf);
            } else {
                logits[..v.eot].iter_mut().for_each(|l| *l = ninf);
            }
        }
        if tokens.is_empty() && MAX_INITIAL_TS > 0.0 {
            let precision = CHUNK_SIZE as f32 / self.hp.n_audio_ctx as f32;
            let tid0 = (MAX_INITIAL_TS / precision).round() as usize;
            for l in logits.iter_mut().skip(v.beg + tid0 + 1) {
                *l = ninf;
            }
        }
        if has_ts {
            let tid0 = seek_delta / 2;
            for l in &mut logits[v.beg..(v.beg + tid0).min(n)] {
                *l = ninf;
            }
        }
        let log_softmax = |logits: &[f32]| -> Vec<f32> {
            let max = logits.iter().fold(ninf, |m, &l| m.max(l));
            let mut lse = 0f32;
            for &l in logits {
                if l > ninf {
                    lse += (l - max).exp();
                }
            }
            let lse = lse.ln() + max;
            logits.iter().map(|&l| if l > ninf { l - lse } else { ninf }).collect()
        };
        let mut logprobs = log_softmax(logits);
        {
            let mut ts_logprob = ninf;
            let max = logprobs[v.beg..].iter().fold(ninf, |m, &l| m.max(l));
            let mut lse = 0f32;
            for &l in &logprobs[v.beg..] {
                if l > ninf {
                    lse += (l - max).exp();
                }
            }
            if lse > 0.0 {
                ts_logprob = lse.ln() + max;
            }
            let max_text = logprobs[..v.beg].iter().fold(ninf, |m, &l| m.max(l));
            if ts_logprob > max_text {
                for i in 0..v.beg {
                    logits[i] = ninf;
                    logprobs[i] = ninf;
                }
            }
        }
        let probs = logits.iter().zip(&logprobs).map(|(&l, &lp)| if l == ninf { 0.0 } else { lp.exp() }).collect();
        (probs, logprobs)
    }

    /// `whisper_sample_token`: the most likely token, or one drawn from the probabilities.
    fn sample(probs: &[f32], logprobs: &[f32], best: bool, rng: &mut Mt19937) -> TokenData {
        if best {
            let (mut id, mut p, mut plog) = (0, 0f32, 0f32);
            for (i, &pi) in probs.iter().enumerate() {
                if p < pi {
                    (id, p, plog) = (i, pi, logprobs[i]);
                }
            }
            TokenData { id, plog }
        } else {
            let id = rng.discrete(probs);
            TokenData { id, plog: logprobs[id] }
        }
    }

    /// `whisper_sequence_score`.
    fn score(seq: &mut Sequence) {
        if seq.result_len == 0 {
            return;
        }
        let sum: f64 = seq.tokens[..seq.result_len].iter().map(|t| t.plog as f64).sum();
        seq.sum_logprobs = sum;
        seq.avg_logprobs = sum / seq.result_len as f64;
        // length_penalty -1: the length itself.
        seq.score = sum / seq.result_len as f64;
        let n = 32;
        let start = seq.result_len.saturating_sub(n);
        let mut counts: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
        for t in &seq.tokens[start..seq.result_len] {
            *counts.entry(t.id).or_default() += 1;
        }
        let cnt = (seq.result_len - start) as f64;
        seq.entropy = counts.values().map(|&c| c as f64 / cnt).map(|p| -p * p.ln()).sum();
    }

    /// `whisper_lang_auto_detect`: the language whose token the decoder finds most likely after `sot`.
    fn detect_language(&self, cross: &Cross) -> usize {
        let mut kv = KvCache::default();
        let logits = self.decode(&[self.vocab.sot], 0, &mut kv, cross);
        let mut best = (f32::NEG_INFINITY, 0);
        for id in 0..N_LANG {
            if let Some(&l) = logits.get(self.vocab.sot + 1 + id)
                && l > best.0
            {
                best = (l, id);
            }
        }
        best.1
    }

    /// `whisper_full` + the segments' text, trimmed of spaces (v31 `WhisperModel::transcribe`).
    pub fn transcribe(&self, pcm: &[f32]) -> String {
        let mel = self.log_mel(pcm);
        let v = &self.vocab;
        let (seek_start, seek_end) = (0usize, mel.n_len_org);
        if seek_end < seek_start + 100 {
            return String::new();
        }
        let mut temperatures = Vec::new();
        let mut t = 0.0f32;
        while t < 1.0 + 1e-6 {
            temperatures.push(t);
            t += TEMPERATURE_INC;
        }
        let mut prompt_init = vec![v.sot];
        let mut lang: Option<usize> = None;
        let rng = Mt19937::new(0);
        let fresh = |rng: &Mt19937| Decoder {
            seq: Sequence::default(),
            kv: KvCache::default(),
            seek_delta: 100 * CHUNK_SIZE,
            failed: false,
            completed: false,
            has_ts: false,
            probs: Vec::new(),
            logprobs: Vec::new(),
            rng: rng.clone(),
        };
        let mut decoders: Vec<Decoder> = (0..BEST_OF).map(|_| fresh(&rng)).collect();
        let mut prompt_past: Vec<usize> = Vec::new();
        let mut text: Vec<u8> = Vec::new();
        let mut seek = seek_start;
        let n_max = self.hp.n_text_ctx / 2 - 4;
        while seek + 100 < seek_end {
            let cross = self.encode(&mel, seek);
            if v.multilingual && lang.is_none() {
                let id = self.detect_language(&cross);
                lang = Some(id);
                prompt_init.extend([v.sot + 1 + id, v.transcribe]);
            }
            if seek > seek_start && seek + 500 >= seek_end {
                prompt_past.clear();
            }
            let mut best_id = 0;
            let mut prompt = Vec::new();
            for (it, &t_cur) in temperatures.iter().enumerate() {
                let n_cur = if t_cur > 0.0 { BEST_OF } else { 1 };
                for dcd in decoders.iter_mut().take(n_cur) {
                    dcd.seq = Sequence {
                        sum_logprobs: f64::NEG_INFINITY,
                        avg_logprobs: f64::NEG_INFINITY,
                        score: f64::NEG_INFINITY,
                        ..Sequence::default()
                    };
                    dcd.seek_delta = 100 * CHUNK_SIZE;
                    dcd.failed = false;
                    dcd.completed = false;
                    dcd.has_ts = false;
                }
                prompt.clear();
                if !prompt_past.is_empty() && t_cur < 0.5 {
                    let n_take = (self.hp.n_text_ctx / 2).min(prompt_past.len());
                    prompt.push(v.prev);
                    prompt.extend_from_slice(&prompt_past[prompt_past.len() - n_take..]);
                }
                prompt.extend_from_slice(&prompt_init);
                let mut kv0 = KvCache::default();
                let mut logits = self.decode(&prompt, 0, &mut kv0, &cross);
                let (probs, logprobs) = self.process_logits(&mut logits, &[], false, 100 * CHUNK_SIZE, t_cur);
                for dcd in decoders.iter_mut().take(n_cur) {
                    dcd.kv = kv0.clone();
                    dcd.probs.clone_from(&probs);
                    dcd.logprobs.clone_from(&logprobs);
                }
                for i in 0..n_max {
                    for dcd in decoders.iter_mut().take(n_cur) {
                        if dcd.completed || dcd.failed {
                            continue;
                        }
                        let tok = Self::sample(&dcd.probs, &dcd.logprobs, t_cur < 1e-6, &mut dcd.rng);
                        dcd.seq.sum_logprobs_all += tok.plog as f64;
                        dcd.seq.tokens.push(tok);
                    }
                    for dcd in decoders.iter_mut().take(n_cur) {
                        if dcd.completed || dcd.failed {
                            continue;
                        }
                        let tok = *dcd.seq.tokens.last().expect("sampled");
                        if tok.id > v.beg {
                            let new_delta = 2 * (tok.id - v.beg);
                            if dcd.has_ts && dcd.seek_delta > new_delta && dcd.seq.result_len < i {
                                dcd.failed = true;
                                continue;
                            }
                            dcd.seek_delta = new_delta;
                            dcd.seq.result_len = i + 1;
                            dcd.has_ts = true;
                        }
                        if tok.id == v.eot || (dcd.has_ts && seek + dcd.seek_delta + 100 >= seek_end) {
                            if dcd.seq.result_len == 0 {
                                if seek + dcd.seek_delta + 100 >= seek_end {
                                    dcd.seq.result_len = i + 1;
                                } else {
                                    dcd.failed = true;
                                    continue;
                                }
                            }
                            dcd.completed = true;
                            continue;
                        }
                        if i == n_max - 1 && (dcd.seq.result_len == 0 || dcd.seek_delta < 100 * CHUNK_SIZE / 2) {
                            dcd.failed = true;
                        }
                    }
                    if decoders.iter().take(n_cur).all(|d| d.completed || d.failed) {
                        break;
                    }
                    let n_past = prompt.len() + i;
                    // Each active decoder's next logits (independent sequences, run side by side).
                    let step = |dcd: &mut Decoder| {
                        let tok = dcd.seq.tokens.last().expect("sampled").id;
                        let mut logits = self.decode(&[tok], n_past, &mut dcd.kv, &cross);
                        (dcd.probs, dcd.logprobs) =
                            self.process_logits(&mut logits, &dcd.seq.tokens, dcd.has_ts, dcd.seek_delta, t_cur);
                    };
                    let mut active: Vec<&mut Decoder> =
                        decoders.iter_mut().take(n_cur).filter(|d| !(d.completed || d.failed)).collect();
                    if active.len() == 1 {
                        step(active[0]);
                    } else {
                        std::thread::scope(|s| {
                            for dcd in active {
                                s.spawn(|| step(dcd));
                            }
                        });
                    }
                }
                let mut best_score = f64::NEG_INFINITY;
                for (j, dcd) in decoders.iter_mut().enumerate().take(n_cur) {
                    if dcd.failed {
                        continue;
                    }
                    dcd.seq.tokens.truncate(dcd.seq.result_len);
                    Self::score(&mut dcd.seq);
                    if dcd.seq.result_len > 32 && dcd.seq.entropy < ENTROPY_THOLD {
                        dcd.failed = true;
                        continue;
                    }
                    if best_score < dcd.seq.score {
                        best_score = dcd.seq.score;
                        best_id = j;
                    }
                }
                let best = &decoders[best_id];
                if it == temperatures.len() - 1 || !(best.failed || best.seq.avg_logprobs < LOGPROB_THOLD) {
                    break;
                }
            }
            let best = &decoders[best_id];
            prompt_past.clear();
            if prompt.first() == Some(&v.prev) {
                prompt_past.extend_from_slice(&prompt[1..prompt.len() - prompt_init.len()]);
            }
            prompt_past.extend(best.seq.tokens.iter().take(best.seq.result_len).map(|t| t.id));
            for t in &best.seq.tokens {
                if t.id < v.eot {
                    text.extend_from_slice(&v.id_to_token[t.id]);
                }
            }
            seek += best.seek_delta;
        }
        let s = String::from_utf8_lossy(&text).into_owned();
        s.trim_matches(' ').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mt19937_like_libstdcxx() {
        // std::mt19937(0): the first outputs.
        let mut r = Mt19937::new(0);
        assert_eq!([r.next_u32(), r.next_u32(), r.next_u32()], [2_357_136_044, 2_546_248_239, 3_071_714_933]);
        let mut r = Mt19937::new(5489);
        let mut last = 0;
        for _ in 0..10_000 {
            last = r.next_u32();
        }
        assert_eq!(last, 4_123_659_995);
    }

    #[test]
    fn fft_matches_dft() {
        let x: Vec<f32> = (0..N_FFT).map(|i| ((i * 7919) % 97) as f32 / 97.0 - 0.5).collect();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        fft(&x, &mut a);
        dft(&x, &mut b);
        for (p, q) in a.iter().zip(&b) {
            assert!((p - q).abs() < 1e-2, "{p} {q}");
        }
    }
}

#[cfg(test)]
mod model_tests {
    /// A real model on real audio: `TS_WHISPER_MODEL` (a ggml file) and `TS_WHISPER_AUDIO` (a base64 WAV file).
    #[test]
    #[ignore = "needs TS_WHISPER_MODEL and TS_WHISPER_AUDIO"]
    fn transcribes() {
        let model = super::Whisper::load(std::path::Path::new(&std::env::var("TS_WHISPER_MODEL").expect("model")))
            .expect("loads");
        let b64 = std::fs::read_to_string(std::env::var("TS_WHISPER_AUDIO").expect("audio")).expect("audio");
        let pcm = crate::voice::wav::read_wav(&crate::clip::base64_decode(b64.trim())).expect("wav");
        let t = std::time::Instant::now();
        let text = model.transcribe(&pcm);
        eprintln!("{text:?} in {:?}", t.elapsed());
        if let Ok(want) = std::env::var("TS_WHISPER_EXPECT") {
            assert_eq!(text, want);
        }
    }
}
