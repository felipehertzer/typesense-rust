//! SentencePiece (unigram), as the C++ library v31 links (`sentencepiece::SentencePieceProcessor`) encodes: the
//! `.model` file read (a `ModelProto`), the text normalized with the model's precompiled character map
//! (`normalizer.cc`: longest-prefix rules from a darts-clone trie, extra whitespace removed, a dummy prefix,
//! spaces as `▁`), then segmented with the unigram model's best path (`unigram_model.cc`
//! `EncodeOptimized`). Used by the XLM-RoBERTa tokenizer (`XLMRobertaTokenizer`, text_embedder_tokenizer.cpp:50).

use anyhow::{Result, anyhow};
use std::collections::HashMap;

const SPACE_SYMBOL: &str = "\u{2581}";
/// `kUnkPenalty`.
const UNK_PENALTY: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PieceType {
    Normal,
    Unknown,
    Control,
    UserDefined,
    Unused,
    Byte,
}

impl PieceType {
    fn from(v: u64) -> PieceType {
        match v {
            2 => PieceType::Unknown,
            3 => PieceType::Control,
            4 => PieceType::UserDefined,
            5 => PieceType::Unused,
            6 => PieceType::Byte,
            _ => PieceType::Normal,
        }
    }
}

/// The protobuf wire format, as far as `ModelProto` needs it.
struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Self {
        Reader { b, i: 0 }
    }

    fn done(&self) -> bool {
        self.i >= self.b.len()
    }

    fn varint(&mut self) -> Result<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *self.b.get(self.i).ok_or_else(|| anyhow!("truncated varint"))?;
            self.i += 1;
            v |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(anyhow!("varint too long"))
    }

    fn bytes(&mut self) -> Result<&'a [u8]> {
        let n = self.varint()? as usize;
        let end = self.i.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(|| anyhow!("truncated field"))?;
        let s = &self.b[self.i..end];
        self.i = end;
        Ok(s)
    }

    fn fixed32(&mut self) -> Result<u32> {
        let s = self.b.get(self.i..self.i + 4).ok_or_else(|| anyhow!("truncated fixed32"))?;
        self.i += 4;
        Ok(u32::from_le_bytes(s.try_into().expect("4 bytes")))
    }

    /// The next field's number and wire type.
    fn key(&mut self) -> Result<(u64, u64)> {
        let k = self.varint()?;
        Ok((k >> 3, k & 7))
    }

    fn skip(&mut self, wire: u64) -> Result<()> {
        match wire {
            0 => {
                self.varint()?;
            }
            1 => self.i += 8,
            2 => {
                self.bytes()?;
            }
            5 => self.i += 4,
            _ => return Err(anyhow!("unsupported wire type {wire}")),
        }
        Ok(())
    }
}

/// darts-clone's double array (the precompiled character map's trie).
struct DoubleArray {
    units: Vec<u32>,
}

impl DoubleArray {
    /// `commonPrefixSearch`: every key that is a prefix of `key`, as (value, length), shortest first.
    fn common_prefix_search(&self, key: &[u8]) -> Vec<(u32, usize)> {
        let mut out = Vec::new();
        let Some(&root) = self.units.first() else { return out };
        let offset = |u: u32| ((u >> 10) << ((u & (1 << 9)) >> 6)) as usize;
        let mut pos = offset(root);
        for (i, &c) in key.iter().enumerate() {
            pos ^= c as usize;
            let Some(&unit) = self.units.get(pos) else { break };
            // `label()`: the low byte, with the leaf bit kept so a leaf never matches a label.
            if unit & ((1 << 31) | 0xff) != u32::from(c) {
                break;
            }
            pos ^= offset(unit);
            if (unit >> 8) & 1 == 1
                && let Some(&leaf) = self.units.get(pos)
            {
                out.push((leaf & ((1u32 << 31) - 1), i + 1));
            }
        }
        out
    }
}

struct Normalizer {
    trie: Option<DoubleArray>,
    normalized: Vec<u8>,
    add_dummy_prefix: bool,
    remove_extra_whitespaces: bool,
    escape_whitespaces: bool,
    treat_whitespace_as_suffix: bool,
}

/// The length of the valid UTF-8 character at the start of `s`, if any.
fn utf8_char_len(s: &[u8]) -> Option<usize> {
    let n = match s.first()? {
        0x00..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    std::str::from_utf8(s.get(..n)?).ok().map(|_| n)
}

impl Normalizer {
    /// `Normalizer::NormalizePrefix`: the replacement of the longest rule matching the start of `input` and how
    /// many bytes it consumes; without a rule, the first character (a malformed byte becomes U+FFFD).
    fn normalize_prefix<'a>(&'a self, input: &'a [u8]) -> (&'a [u8], usize) {
        if let Some(trie) = &self.trie {
            let mut longest: Option<(u32, usize)> = None;
            for (value, len) in trie.common_prefix_search(input) {
                if longest.is_none_or(|(_, l)| len > l) {
                    longest = Some((value, len));
                }
            }
            if let Some((value, len)) = longest {
                let start = value as usize;
                let end =
                    self.normalized[start..].iter().position(|&b| b == 0).map_or(self.normalized.len(), |p| start + p);
                return (&self.normalized[start..end], len);
            }
        }
        match utf8_char_len(input) {
            Some(n) => (&input[..n], n),
            None => ("\u{FFFD}".as_bytes(), 1),
        }
    }

    /// `Normalizer::Normalize`.
    fn normalize(&self, text: &str) -> String {
        let mut input = text.as_bytes();
        if self.remove_extra_whitespaces {
            while !input.is_empty() {
                let (p, n) = self.normalize_prefix(input);
                if p != b" " {
                    break;
                }
                input = &input[n..];
            }
        }
        if input.is_empty() {
            return String::new();
        }
        let space: &[u8] = if self.escape_whitespaces { SPACE_SYMBOL.as_bytes() } else { b" " };
        let mut out: Vec<u8> = Vec::with_capacity(input.len() * 3);
        if !self.treat_whitespace_as_suffix && self.add_dummy_prefix {
            out.extend_from_slice(space);
        }
        let mut is_prev_space = self.remove_extra_whitespaces;
        while !input.is_empty() {
            let (mut sp, n) = self.normalize_prefix(input);
            if is_prev_space && self.remove_extra_whitespaces {
                while let Some(rest) = sp.strip_prefix(b" ") {
                    sp = rest;
                }
            }
            if !sp.is_empty() {
                for &c in sp {
                    if self.escape_whitespaces && c == b' ' {
                        out.extend_from_slice(SPACE_SYMBOL.as_bytes());
                    } else {
                        out.push(c);
                    }
                }
                is_prev_space = sp.ends_with(b" ");
            }
            input = &input[n..];
            if !self.remove_extra_whitespaces {
                is_prev_space = false;
            }
        }
        if self.remove_extra_whitespaces {
            while out.ends_with(space) {
                out.truncate(out.len() - space.len());
            }
        }
        if self.treat_whitespace_as_suffix && self.add_dummy_prefix {
            out.extend_from_slice(space);
        }
        String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
    }
}

/// A SentencePiece unigram model.
pub struct SentencePiece {
    pieces: Vec<(String, f32, PieceType)>,
    /// The pieces the segmentation may use (normal, user-defined, unused), by text.
    vocab: HashMap<String, u32>,
    /// Every piece by text (`PieceToId`: the reserved ones too).
    ids: HashMap<String, u32>,
    max_piece_len: usize,
    unk_id: u32,
    min_score: f32,
    max_score: f32,
    normalizer: Normalizer,
    pub bos_piece: String,
    pub eos_piece: String,
}

impl SentencePiece {
    /// Reads a `.model` file (a serialized `ModelProto`).
    pub fn from_bytes(b: &[u8]) -> Result<SentencePiece> {
        let mut pieces = Vec::new();
        let (mut model_type, mut treat_ws_suffix) = (1u64, false);
        let (mut bos_piece, mut eos_piece, mut unk_piece) =
            ("<s>".to_string(), "</s>".to_string(), "<unk>".to_string());
        let mut charsmap: Vec<u8> = Vec::new();
        let (mut add_dummy_prefix, mut remove_extra_ws, mut escape_ws) = (true, true, true);
        let mut r = Reader::new(b);
        while !r.done() {
            let (field, wire) = r.key()?;
            match (field, wire) {
                (1, 2) => {
                    let mut p = Reader::new(r.bytes()?);
                    let (mut piece, mut score, mut ty) = (String::new(), 0.0f32, 1u64);
                    while !p.done() {
                        match p.key()? {
                            (1, 2) => piece = String::from_utf8_lossy(p.bytes()?).into_owned(),
                            (2, 5) => score = f32::from_bits(p.fixed32()?),
                            (3, 0) => ty = p.varint()?,
                            (_, w) => p.skip(w)?,
                        }
                    }
                    pieces.push((piece, score, PieceType::from(ty)));
                }
                (2, 2) => {
                    let mut t = Reader::new(r.bytes()?);
                    while !t.done() {
                        match t.key()? {
                            (3, 0) => model_type = t.varint()?,
                            (24, 0) => treat_ws_suffix = t.varint()? != 0,
                            (45, 2) => unk_piece = String::from_utf8_lossy(t.bytes()?).into_owned(),
                            (46, 2) => bos_piece = String::from_utf8_lossy(t.bytes()?).into_owned(),
                            (47, 2) => eos_piece = String::from_utf8_lossy(t.bytes()?).into_owned(),
                            (_, w) => t.skip(w)?,
                        }
                    }
                }
                (3, 2) => {
                    let mut n = Reader::new(r.bytes()?);
                    while !n.done() {
                        match n.key()? {
                            (2, 2) => charsmap = n.bytes()?.to_vec(),
                            (3, 0) => add_dummy_prefix = n.varint()? != 0,
                            (4, 0) => remove_extra_ws = n.varint()? != 0,
                            (5, 0) => escape_ws = n.varint()? != 0,
                            (_, w) => n.skip(w)?,
                        }
                    }
                }
                (_, w) => r.skip(w)?,
            }
        }
        if model_type != 1 {
            return Err(anyhow!("SentencePiece model type {model_type} is not supported (only unigram)"));
        }
        let _ = unk_piece;
        // The precompiled map: the trie's size (u32), the trie, then the NUL-terminated replacements.
        let (trie, normalized) = if charsmap.len() >= 4 {
            let n = u32::from_le_bytes(charsmap[..4].try_into().expect("4 bytes")) as usize;
            let blob = charsmap.get(4..4 + n).ok_or_else(|| anyhow!("bad precompiled charsmap"))?;
            let units = blob.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
            (Some(DoubleArray { units }), charsmap[4 + n..].to_vec())
        } else {
            (None, Vec::new())
        };
        let mut vocab = HashMap::new();
        let mut ids = HashMap::new();
        let (mut min_score, mut max_score) = (f32::MAX, f32::MIN);
        let mut unk_id = 0u32;
        let mut max_piece_len = 0;
        for (i, (p, s, t)) in pieces.iter().enumerate() {
            ids.insert(p.clone(), i as u32);
            match t {
                PieceType::Normal | PieceType::UserDefined | PieceType::Unused => {
                    vocab.insert(p.clone(), i as u32);
                    max_piece_len = max_piece_len.max(p.len());
                }
                PieceType::Unknown => unk_id = i as u32,
                _ => {}
            }
            if *t == PieceType::Normal {
                min_score = min_score.min(*s);
                max_score = max_score.max(*s);
            }
        }
        Ok(SentencePiece {
            pieces,
            vocab,
            ids,
            max_piece_len,
            unk_id,
            min_score,
            max_score,
            normalizer: Normalizer {
                trie,
                normalized,
                add_dummy_prefix,
                remove_extra_whitespaces: remove_extra_ws,
                escape_whitespaces: escape_ws,
                treat_whitespace_as_suffix: treat_ws_suffix,
            },
            bos_piece,
            eos_piece,
        })
    }

    pub fn normalize(&self, text: &str) -> String {
        self.normalizer.normalize(text)
    }

    /// `PieceToId`: the piece's id, else the unknown piece's.
    pub fn piece_to_id(&self, piece: &str) -> u32 {
        self.ids.get(piece).copied().unwrap_or(self.unk_id)
    }

    pub fn unk_id(&self) -> u32 {
        self.unk_id
    }

    pub fn piece_size(&self) -> usize {
        self.pieces.len()
    }

    /// `Encode(text, &pieces)`: the pieces of the normalized text along the best path (`EncodeOptimized`):
    /// for each character position, every vocabulary piece starting there; a character no piece covers is an
    /// unknown piece scored `min_score - 10`; ties keep the first path found.
    pub fn encode(&self, text: &str) -> Vec<(String, u32)> {
        let normalized = self.normalize(text);
        let s = normalized.as_bytes();
        let size = s.len();
        #[derive(Clone, Copy)]
        struct Node {
            id: u32,
            score: f32,
            starts_at: Option<usize>,
        }
        let unk_score = self.min_score - UNK_PENALTY;
        let mut best = vec![Node { id: 0, score: 0.0, starts_at: None }; size + 1];
        let mut starts_at = 0;
        while starts_at < size {
            let till_here = best[starts_at].score;
            let mblen = utf8_char_len(&s[starts_at..]).unwrap_or(1).min(size - starts_at);
            let mut has_single_node = false;
            let max_end = (starts_at + self.max_piece_len).min(size);
            for end in starts_at + 1..=max_end {
                let Ok(piece) = std::str::from_utf8(&s[starts_at..end]) else { continue };
                let Some(&id) = self.vocab.get(piece) else { continue };
                let (_, score, ty) = &self.pieces[id as usize];
                if *ty == PieceType::Unused {
                    continue;
                }
                let length = end - starts_at;
                // A user-defined symbol always wins.
                let score = if *ty == PieceType::UserDefined { length as f32 * self.max_score - 0.1 } else { *score };
                let candidate = score + till_here;
                let target = &mut best[end];
                if target.starts_at.is_none() || candidate > target.score {
                    *target = Node { id, score: candidate, starts_at: Some(starts_at) };
                }
                if length == mblen {
                    has_single_node = true;
                }
            }
            if !has_single_node {
                let candidate = unk_score + till_here;
                let target = &mut best[starts_at + mblen];
                if target.starts_at.is_none() || candidate > target.score {
                    *target = Node { id: self.unk_id, score: candidate, starts_at: Some(starts_at) };
                }
            }
            starts_at += mblen;
        }
        let mut out = Vec::new();
        let mut ends_at = size;
        while ends_at > 0 {
            let node = best[ends_at];
            let start = node.starts_at.unwrap_or(0);
            out.push((String::from_utf8_lossy(&s[start..ends_at]).into_owned(), node.id));
            ends_at = start;
        }
        out.reverse();
        out
    }
}

/// v31 `XLMRobertaTokenizer`: SentencePiece pieces with `<s>`/`</s>` around (`bos:eos`), mapped to the fairseq
/// ids (`<s>` 0, `<pad>` 1, `</s>` 2, `<unk>` 3, a piece's SentencePiece id + 1), at most `max_len` tokens (the
/// last one `</s>`). Deviation (v31 issue #3004): `max_len` is the model's `max_seq_length` when its files give one,
/// else 512 (XLM-RoBERTa's 514 positions less two); v31 cut every text at 128 tokens, so the multilingual E5 models
/// (512) never saw past a short paragraph.
pub struct XlmRobertaTokenizer {
    sp: SentencePiece,
    max_len: usize,
}

/// XLM-RoBERTa's longest input: 514 position embeddings, two of them offsets.
pub const XLM_ROBERTA_MAX_LEN: usize = 512;

const FAIRSEQ_OFFSET: i64 = 1;

impl XlmRobertaTokenizer {
    pub fn load(path: &std::path::Path) -> Result<XlmRobertaTokenizer> {
        Ok(XlmRobertaTokenizer { sp: SentencePiece::from_bytes(&std::fs::read(path)?)?, max_len: XLM_ROBERTA_MAX_LEN })
    }

    /// The same tokenizer cutting at `max_len` tokens (kept within 2..=512).
    pub fn with_max_len(mut self, max_len: usize) -> Self {
        self.max_len = max_len.clamp(2, XLM_ROBERTA_MAX_LEN);
        self
    }

    fn token_to_id(&self, token: &str) -> i64 {
        match token {
            "<s>" => 0,
            "<pad>" => 1,
            "</s>" => 2,
            "<unk>" => 3,
            "<mask>" => self.sp.piece_size() as i64 + FAIRSEQ_OFFSET,
            _ => match self.sp.piece_to_id(token) {
                0 => 3,
                id => i64::from(id) + FAIRSEQ_OFFSET,
            },
        }
    }

    /// The token ids and attention mask of `text`.
    pub fn encode(&self, text: &str) -> (Vec<i64>, Vec<i64>) {
        let mut tokens: Vec<String> = Vec::new();
        tokens.push(self.sp.bos_piece.clone());
        tokens.extend(self.sp.encode(text).into_iter().map(|(p, _)| p));
        tokens.push(self.sp.eos_piece.clone());
        let mut ids: Vec<i64> = tokens.iter().map(|t| self.token_to_id(t)).collect();
        if ids.len() > self.max_len {
            ids.truncate(self.max_len);
            ids[self.max_len - 1] = 2;
        }
        let mask = vec![1; ids.len()];
        (ids, mask)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn varints_and_utf8() {
        let mut r = super::Reader::new(&[0xac, 0x02]);
        assert_eq!(300, r.varint().unwrap());
        assert_eq!(Some(3), super::utf8_char_len("€x".as_bytes()));
        assert_eq!(None, super::utf8_char_len(&[0xff]));
    }
}
