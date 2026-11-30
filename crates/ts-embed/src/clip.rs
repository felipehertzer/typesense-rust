//! CLIP models (`ts/clip-vit-b-p32`), as v31 runs them:
//! - text: `CLIPTokenizer` of typesense/clip_tokenizer_cpp @0ca1e2e (byte-level BPE over the model's merges file,
//!   ICU's `NFD; [:Mn:] Remove`, lower case, at most 77 tokens), and the model's `text_embeds`;
//! - images: `CLIPImageProcessor` (src/image_processor.cpp): the model's own preprocessing graph
//!   (`clip_image_processor.onnx`), whose first node is onnxruntime-extensions' `DecodeImage`, here an operator of
//!   ours (JPEG and PNG, decoded to BGR as OpenCV's `imdecode` gives them); then the model's `image_embeds`
//!   (`CLIPImageEmbedder`, src/image_embedder.cpp).

use crate::EmbedError;
use anyhow::{Result, anyhow};
use ort::operator::{
    BoxedKernel, ComputeContext, KernelContext, Operator, OperatorDomain, OperatorInput, OperatorOutput,
};
use ort::session::Session;
use ort::value::{Tensor, TensorElementType};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};

const MAX_LEN: usize = 77;
const START: &str = "<|startoftext|>";
const END: &str = "<|endoftext|>";

/// `bytes_to_unicode`: every byte as a printable character (the printable Latin-1 bytes as themselves, the rest
/// from U+0100 on).
fn byte_encoder() -> [char; 256] {
    let printable = |b: u32| !(b < 33 || (127..161).contains(&b) || b == 173);
    let mut out = ['\0'; 256];
    let mut n = 0;
    for b in 0..256u32 {
        out[b as usize] = if printable(b) {
            char::from_u32(b).expect("latin-1")
        } else {
            n += 1;
            char::from_u32(255 + n).expect("char")
        };
    }
    out
}

/// ICU `u_isWhitespace`: the separators but the no-break spaces, tab, line feed to carriage return, and the
/// information separators.
fn is_icu_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'
            ..='\u{1F}' | ' ' | '\u{1680}' | '\u{2028}' | '\u{2029}' | '\u{205F}' | '\u{3000}'
    ) || (('\u{2000}'..='\u{200A}').contains(&c) && c != '\u{2007}')
}

/// `CLIPTokenizer`.
pub struct ClipTokenizer {
    byte_encoder: [char; 256],
    encoder: HashMap<String, i64>,
    /// A merge's rank by its two parts joined (as the C++ keys them: a later merge with the same text wins).
    bpe_ranks: HashMap<String, usize>,
    pattern: regex::Regex,
    cache: Mutex<HashMap<String, Vec<String>>>,
}

impl ClipTokenizer {
    /// From the merges file (`vocab.txt`: a version line, then `first second` per line).
    pub fn load(path: &Path) -> Result<ClipTokenizer> {
        let text = std::fs::read_to_string(path)?;
        let lines: Vec<&str> = text.split('\n').collect();
        let n_merges = 49152 - 256 - 2;
        if lines.len() <= n_merges {
            return Err(anyhow!("the CLIP merges file has {} lines, {} needed", lines.len(), n_merges + 1));
        }
        let merges: Vec<(String, String)> = lines[1..=n_merges]
            .iter()
            .map(|l| {
                let mut it = l.split_whitespace();
                (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string())
            })
            .collect();
        let byte_encoder = byte_encoder();
        // The vocabulary: the byte characters in `bytes_to_unicode` order, the same with `</w>`, the merges, the
        // two special tokens.
        let mut order: Vec<u32> = (0..256u32).filter(|b| !(*b < 33 || (127..161).contains(b) || *b == 173)).collect();
        let mut n = 0;
        for b in 0..256u32 {
            if !order.contains(&b) {
                order.push(256 + n);
                n += 1;
            }
        }
        let mut vocab: Vec<String> = order.iter().map(|&c| char::from_u32(c).expect("char").to_string()).collect();
        let with_end: Vec<String> = vocab.iter().map(|v| format!("{v}</w>")).collect();
        vocab.extend(with_end);
        vocab.extend(merges.iter().map(|(a, b)| format!("{a}{b}")));
        vocab.push(START.to_string());
        vocab.push(END.to_string());
        let mut encoder = HashMap::new();
        for (i, v) in vocab.iter().enumerate() {
            encoder.insert(v.clone(), i as i64);
        }
        let mut bpe_ranks = HashMap::new();
        for (i, (a, b)) in merges.iter().enumerate() {
            bpe_ranks.insert(format!("{a}{b}"), i);
        }
        // ICU's `\s` is `[\t\n\f\r\p{Z}]`.
        let pattern = regex::Regex::new(
            r"<\|startoftext\|>|<\|endoftext\|>|'s|'t|'re|'ve|'m|'ll|'d|[\p{L}]+|[\p{N}]|[^\t\n\x0C\r\p{Z}\p{L}\p{N}]+",
        )?;
        let mut cache = HashMap::new();
        cache.insert(START.to_string(), vec![START.to_string()]);
        cache.insert(END.to_string(), vec![END.to_string()]);
        Ok(ClipTokenizer { byte_encoder, encoder, bpe_ranks, pattern, cache: Mutex::new(cache) })
    }

    fn rank(&self, a: &str, b: &str) -> usize {
        self.bpe_ranks.get(&format!("{a}{b}")).copied().unwrap_or(usize::MAX)
    }

    /// `CLIPTokenizer::bpe`.
    fn bpe(&self, text: &str) -> Vec<String> {
        if let Some(v) = self.cache.lock().expect("bpe cache").get(text) {
            return v.clone();
        }
        let chars: Vec<char> = text.chars().collect();
        let mut word: Vec<String> = chars[..chars.len() - 1].iter().map(std::string::ToString::to_string).collect();
        word.push(format!("{}</w>", chars[chars.len() - 1]));
        let pairs = |w: &[String]| -> BTreeSet<(String, String)> {
            w.windows(2).map(|p| (p[0].clone(), p[1].clone())).collect()
        };
        let mut ps = pairs(&word);
        if ps.is_empty() {
            return vec![format!("{text}</w>")];
        }
        loop {
            // `std::min_element` over the set: the first pair of the lowest rank.
            let mut best: Option<&(String, String)> = None;
            for p in &ps {
                if best.is_none_or(|b| self.rank(&p.0, &p.1) < self.rank(&b.0, &b.1)) {
                    best = Some(p);
                }
            }
            let (first, second) = best.cloned().expect("pairs");
            if !self.bpe_ranks.contains_key(&format!("{first}{second}")) {
                break;
            }
            let mut new_word = Vec::with_capacity(word.len());
            let mut i = 0;
            while i < word.len() {
                let j = word[i..].iter().position(|w| *w == first).map_or(word.len(), |p| i + p);
                new_word.extend_from_slice(&word[i..j]);
                if j == word.len() {
                    break;
                }
                i = j;
                if word[i] == first && i + 1 < word.len() && word[i + 1] == second {
                    new_word.push(format!("{first}{second}"));
                    i += 2;
                } else {
                    new_word.push(word[i].clone());
                    i += 1;
                }
            }
            word = new_word;
            if word.len() == 1 {
                break;
            }
            ps = pairs(&word);
        }
        self.cache.lock().expect("bpe cache").insert(text.to_string(), word.clone());
        word
    }

    /// `CLIPTokenizer::encode` of `"<|startoftext|> " + text + " <|endoftext|>"`.
    pub fn encode(&self, text: &str) -> (Vec<i64>, Vec<i64>) {
        let end_id = self.encoder[END];
        let full = format!("{START} {text} {END}");
        // `whitespace_clean`: each run of whitespace one space, none leading.
        let mut cleaned = String::with_capacity(full.len());
        for c in full.chars() {
            if is_icu_whitespace(c) {
                if !cleaned.is_empty() && !cleaned.ends_with(' ') {
                    cleaned.push(' ');
                }
            } else {
                cleaned.push(c);
            }
        }
        // ICU's `NFD; [:Mn:] Remove` (accents off), as v31 transliterates.
        let stripped = match ts_text::icu::icu() {
            Some(icu) => {
                let utf16: Vec<u16> = cleaned.encode_utf16().collect();
                String::from_utf16_lossy(&icu.transliterate("NFD; [:Mn:] Remove", &utf16))
            }
            None => cleaned,
        };
        let mut spaced = String::with_capacity(stripped.len());
        for c in stripped.chars() {
            if crate::tokenizer::is_cjk(u32::from(c)) {
                spaced.push(' ');
                spaced.push(c);
                spaced.push(' ');
            } else {
                spaced.push(c);
            }
        }
        let lowered = spaced.to_lowercase();
        let trimmed = lowered.trim_matches(|c: char| c.is_whitespace());
        let mut tokens: Vec<i64> = Vec::new();
        for m in self.pattern.find_iter(trimmed) {
            let encoded: String = m.as_str().bytes().map(|b| self.byte_encoder[b as usize]).collect();
            if encoded.is_empty() {
                continue;
            }
            for token in self.bpe(&encoded) {
                if tokens.len() >= MAX_LEN - 1 {
                    break;
                }
                tokens.push(self.encoder.get(&token).copied().unwrap_or(end_id));
            }
        }
        if tokens.last() != Some(&end_id) {
            tokens.push(end_id);
        }
        let mask = vec![1; tokens.len()];
        (tokens, mask)
    }
}

/// onnxruntime-extensions' `DecodeImage`: an encoded image (uint8, 1-D) to its pixels, `[height, width, 3]` uint8
/// in BGR order (OpenCV's `imdecode` with `IMREAD_COLOR`: alpha dropped, gray repeated, 16 bits to 8).
struct DecodeImage;

/// The image's pixels as RGB.
pub fn decode_rgb(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        use zune_jpeg::zune_core::bytestream::ZCursor;
        use zune_jpeg::zune_core::colorspace::ColorSpace;
        use zune_jpeg::zune_core::options::DecoderOptions;
        let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
        let pixels = d.decode().map_err(|e| anyhow!("{e:?}"))?;
        let (w, h) = d.dimensions().ok_or_else(|| anyhow!("no dimensions"))?;
        if pixels.len() != w * h * 3 {
            return Err(anyhow!("unexpected JPEG output"));
        }
        return Ok((w, h, pixels));
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
        d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = d.read_info()?;
        let mut buf = vec![0u8; reader.output_buffer_size().ok_or_else(|| anyhow!("image too large"))?];
        let info = reader.next_frame(&mut buf)?;
        let (w, h) = (info.width as usize, info.height as usize);
        let src = &buf[..info.buffer_size()];
        let channels = match info.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            png::ColorType::Indexed => return Err(anyhow!("unexpanded palette")),
        };
        let stride = info.line_size;
        let mut out = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            let row = &src[y * stride..y * stride + w * channels];
            for x in 0..w {
                let p = &row[x * channels..(x + 1) * channels];
                match channels {
                    1 | 2 => out.extend_from_slice(&[p[0], p[0], p[0]]),
                    _ => out.extend_from_slice(&p[..3]),
                }
            }
        }
        return Ok((w, h, out));
    }
    Err(anyhow!("unsupported image format"))
}

impl Operator for DecodeImage {
    type Kernel<'attr> = BoxedKernel<'attr>;

    fn name(&self) -> &str {
        "DecodeImage"
    }

    fn inputs(&self) -> impl IntoIterator<Item = OperatorInput> {
        [OperatorInput::required(TensorElementType::Uint8)]
    }

    fn outputs(&self) -> impl IntoIterator<Item = OperatorOutput> {
        [OperatorOutput::required(TensorElementType::Uint8)]
    }

    fn create_kernel<'attr>(&self, _: &KernelContext<'attr>) -> ort::Result<Self::Kernel<'attr>> {
        Ok(Box::new(|ctx: &ComputeContext| {
            let input = ctx.input(0)?.ok_or_else(|| ort::Error::new("DecodeImage: no input"))?;
            let (_, bytes) = input.try_extract_tensor::<u8>()?;
            let (w, h, rgb) = decode_rgb(bytes).map_err(|e| ort::Error::new(format!("DecodeImage: {e}")))?;
            let mut out =
                ctx.output(0, vec![h as i64, w as i64, 3])?.ok_or_else(|| ort::Error::new("DecodeImage: no output"))?;
            let (_, dst) = out.try_extract_tensor_mut::<u8>()?;
            for (d, s) in dst.as_chunks_mut::<3>().0.iter_mut().zip(rgb.as_chunks::<3>().0) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
            }
            Ok(())
        }))
    }
}

/// v31 `StringUtils::base64_decode`: the characters of the base64 alphabet decoded, stopping at `=` or at the
/// first character outside it.
pub fn base64_decode(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for &c in s.as_bytes() {
        let Some(v) = val(c) else { break };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

/// `CLIPImageEmbedder`: images through the preprocessing graph, then the model's `image_embeds`.
pub struct ImageEmbedder {
    processor: Mutex<Session>,
    model: Arc<Mutex<Session>>,
    /// The CLIP model's thread (`ModelThread`).
    thread: Arc<crate::ModelThread>,
    has_input_ids: bool,
    has_attention_mask: bool,
}

fn processing_error() -> EmbedError {
    EmbedError::new(400, "Error while processing image")
}

impl ImageEmbedder {
    /// The preprocessing graph `processor_file` of `dir`, with `DecodeImage` registered; `model` the CLIP session.
    pub(crate) fn load(
        dir: &Path,
        processor_file: &str,
        model: Arc<Mutex<Session>>,
        thread: Arc<crate::ModelThread>,
        model_inputs: &[String],
    ) -> Result<ImageEmbedder> {
        let env = crate::onnx_env()?;
        let domain = OperatorDomain::new("com.microsoft.extensions")?.add(DecodeImage)?;
        let e = |e: ort::Error<ort::session::builder::SessionBuilder>| anyhow!("{e}");
        let processor = Session::builder(&env)?
            .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()])
            .map_err(e)?
            .with_operators(domain)
            .map_err(e)?
            .commit_from_file(dir.join(processor_file))?;
        Ok(ImageEmbedder {
            processor: Mutex::new(processor),
            model,
            thread,
            has_input_ids: model_inputs.iter().any(|n| n == "input_ids"),
            has_attention_mask: model_inputs.iter().any(|n| n == "attention_mask"),
        })
    }

    /// `CLIPImageProcessor::process_image`: the base64 image to the model's `[3, 224, 224]` pixel values.
    fn process(&self, encoded: &str) -> Result<Vec<f32>, EmbedError> {
        let bytes = base64_decode(encoded);
        let input = Tensor::from_array(([bytes.len()], bytes)).map_err(|_| processing_error())?;
        let mut p = self.processor.lock().map_err(|_| processing_error())?;
        let outputs = p.run(ort::inputs!["image" => input]).map_err(|_| processing_error())?;
        let (shape, data) = outputs["last_hidden_state"].try_extract_tensor::<f32>().map_err(|_| processing_error())?;
        if shape.len() != 4 {
            return Err(processing_error());
        }
        Ok(data.to_vec())
    }

    fn run(&self, pixels: Vec<f32>, n: usize) -> Result<Vec<Vec<f32>>> {
        let (model, has_input_ids, has_attention_mask) =
            (self.model.clone(), self.has_input_ids, self.has_attention_mask);
        self.thread.run(move || Self::run_model(&model, has_input_ids, has_attention_mask, pixels, n))?
    }

    fn run_model(
        model: &Mutex<Session>,
        has_input_ids: bool,
        has_attention_mask: bool,
        pixels: Vec<f32>,
        n: usize,
    ) -> Result<Vec<Vec<f32>>> {
        let mut inputs: Vec<(String, ort::value::DynValue)> = Vec::new();
        if has_input_ids {
            inputs.push(("input_ids".into(), Tensor::from_array(([1usize, 1], vec![0i64]))?.into_dyn()));
        }
        inputs.push(("pixel_values".into(), Tensor::from_array(([n, 3, 224, 224], pixels))?.into_dyn()));
        if has_attention_mask {
            inputs.push(("attention_mask".into(), Tensor::from_array(([1usize, 1], vec![1i64]))?.into_dyn()));
        }
        let mut model = model.lock().map_err(|_| anyhow!("model lock poisoned"))?;
        let outputs = model.run(inputs)?;
        let (shape, data) = outputs["image_embeds"].try_extract_tensor::<f32>()?;
        if shape.len() != 2 {
            return Err(anyhow!("Invalid shape of output tensor"));
        }
        let dim = shape[1] as usize;
        Ok((0..n).map(|i| data[i * dim..(i + 1) * dim].to_vec()).collect())
    }

    /// `CLIPImageEmbedder::embed`.
    pub fn embed(&self, encoded: &str) -> Result<Vec<f32>, EmbedError> {
        let pixels = self.process(encoded)?;
        self.run(pixels, 1).map(|mut v| v.remove(0)).map_err(|e| EmbedError::new(400, format!("{e:#}")))
    }

    /// `CLIPImageEmbedder::embed_documents`: each image processed, the valid ones embedded in one batch.
    pub fn embed_documents(&self, images: &[String]) -> Vec<Result<Vec<f32>, EmbedError>> {
        let mut out: Vec<Option<Result<Vec<f32>, EmbedError>>> = vec![None; images.len()];
        let mut pixels = Vec::new();
        let mut valid = Vec::new();
        for (i, img) in images.iter().enumerate() {
            match self.process(img) {
                Ok(p) => {
                    pixels.extend(p);
                    valid.push(i);
                }
                Err(e) => out[i] = Some(Err(e)),
            }
        }
        if !valid.is_empty() {
            match self.run(pixels, valid.len()) {
                Ok(vs) => valid.iter().zip(vs).for_each(|(&i, v)| out[i] = Some(Ok(v))),
                Err(e) => valid.iter().for_each(|&i| out[i] = Some(Err(EmbedError::new(400, format!("{e:#}"))))),
            }
        }
        out.into_iter().map(|r| r.unwrap_or_else(|| Err(processing_error()))).collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_like_v31() {
        assert_eq!(super::base64_decode("aGVsbG8="), b"hello");
        assert_eq!(super::base64_decode("aGVsbG8"), b"hello");
        assert!(super::decode_rgb(&super::base64_decode("invalid")).is_err());
    }

    #[test]
    fn png_pixels() {
        // A 1x1 red PNG.
        let png = super::base64_decode(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC",
        );
        let (w, h, px) = super::decode_rgb(&png).unwrap();
        assert_eq!((w, h), (1, 1));
        assert_eq!(px, vec![255, 0, 0]);
    }
}
