//! The BERT tokenizer v31 embeds with: onnxruntime-extensions' `BertTokenizer` (operators/tokenizer/
//! bert_tokenizer.cc, basic_tokenizer.cc, string_utils.cc at 81e7799c) as v31's `BertTokenizerWrapper`
//! calls it (src/text_embedder_tokenizer.cpp:16): lower case, accents stripped by a Latin-1 table, CJK and
//! punctuation split, WordPiece with `##`, no truncation before `[CLS]`/`[SEP]` are added and a cut to 512
//! ids after, which drops the final `[SEP]` of a long text. The stored document vectors were made this way,
//! so queries have to be too.

use std::collections::HashMap;

/// v31 cuts the ids to BERT's 512 after adding the special tokens.
pub const MAX_LEN: usize = 512;
const MAX_INPUT_CHARS_PER_WORD: usize = 100;

/// `IsCJK` (BERT's CJK ideograph blocks; CLIP's tokenizer splits around the same ones).
pub(crate) fn is_cjk(c: u32) -> bool {
    (0x4E00..=0x9FFF).contains(&c)
        || (0x3400..=0x4DBF).contains(&c)
        || (0x20000..=0x2A6DF).contains(&c)
        || (0x2A700..=0x2B73F).contains(&c)
        || (0x2B740..=0x2B81F).contains(&c)
        || (0x2B820..=0x2CEAF).contains(&c)
        || (0xF900..=0xFAFF).contains(&c)
        || (0x2F800..=0x2FA1F).contains(&c)
}

/// `IsSpace`.
fn is_space(c: u32) -> bool {
    matches!(c, 13 | 32 | 160 | 8239 | 8287 | 12288) || (9..=10).contains(&c) || (8192..=8202).contains(&c)
}

/// `IsPunct`.
fn is_punct(c: u32) -> bool {
    matches!(c, 161 | 167 | 171 | 187 | 191 | 894 | 903 | 12336 | 12349)
        || (33..=47).contains(&c)
        || (58..=64).contains(&c)
        || (91..=96).contains(&c)
        || (123..=126).contains(&c)
        || (182..=183).contains(&c)
        || (8208..=8231).contains(&c)
        || (8240..=8259).contains(&c)
        || (8261..=8273).contains(&c)
        || (8275..=8286).contains(&c)
        || (12289..=12291).contains(&c)
        || (12296..=12305).contains(&c)
        || (12308..=12319).contains(&c)
}

/// `IsControl`.
fn is_control(c: u32) -> bool {
    matches!(c, 173 | 907 | 909 | 930 | 11930 | 173790 | 195102)
        || c <= 8
        || (11..=12).contains(&c)
        || (14..=31).contains(&c)
        || (128..=159).contains(&c)
        || (888..=889).contains(&c)
        || (896..=899).contains(&c)
        || (8203..=8207).contains(&c)
        || (8234..=8238).contains(&c)
        || (8288..=8302).contains(&c)
        || (12020..=12030).contains(&c)
        || (40957..=40958).contains(&c)
        || (64110..=64111).contains(&c)
        || (64218..=64254).contains(&c)
        || (177973..=177982).contains(&c)
        || (178206..=178207).contains(&c)
        || (183970..=183982).contains(&c)
}

/// `IsAccent`: combining diacritical marks only.
fn is_accent(c: u32) -> bool {
    (0x300..=0x36F).contains(&c)
}

/// `ToLower`: ASCII and U+00C0..=U+00DE only (U+00D7 `×` becomes U+00F7 `÷`, as there).
fn to_lower(c: u32) -> u32 {
    if (u32::from(b'A')..=u32::from(b'Z')).contains(&c) || (0xC0..=0xDE).contains(&c) { c + 0x20 } else { c }
}

/// `StripAccent`: the Latin-1 letters 192..=255 by table.
fn strip_accent(c: u32) -> u32 {
    const TR: &str = "AAAAAAÆCEEEEIIIIÐNOOOOO×ØUUUUYÞßaaaaaaæceeeeiiiiðnooooo÷øuuuuyþy";
    if !(192..=255).contains(&c) {
        return c;
    }
    TR.chars().nth((c - 192) as usize).map_or(c, u32::from)
}

pub struct BertTokenizer {
    vocab: HashMap<String, i64>,
    unk: i64,
    cls: i64,
    sep: i64,
}

/// What the model gets: `input_ids`, `token_type_ids` and `attention_mask`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded {
    pub input_ids: Vec<i64>,
    pub token_type_ids: Vec<i64>,
    pub attention_mask: Vec<i64>,
}

impl BertTokenizer {
    /// `BertTokenizerVocab`: one token per non-empty line (`\r` and `\n` both split), ids counted over
    /// the non-empty lines.
    pub fn from_vocab(vocab: &str) -> anyhow::Result<Self> {
        let mut map = HashMap::new();
        for (i, tok) in vocab.split(['\r', '\n']).filter(|t| !t.is_empty()).enumerate() {
            map.insert(tok.to_string(), i as i64);
        }
        let id = |t: &str| map.get(t).copied().ok_or_else(|| anyhow::anyhow!("vocab has no {t}"));
        Ok(Self { unk: id("[UNK]")?, cls: id("[CLS]")?, sep: id("[SEP]")?, vocab: map })
    }

    /// `BasicTokenizer::Tokenize` (strip accents, lower case, CJK/punctuation split, controls removed).
    fn basic(text: &str) -> Vec<Vec<u32>> {
        let chars: Vec<u32> = text.chars().map(|c| to_lower(strip_accent(u32::from(c)))).collect();
        let mut out: Vec<Vec<u32>> = Vec::new();
        let mut token: Vec<u32> = Vec::new();
        for c in chars {
            if is_cjk(c) || is_punct(c) {
                if !token.is_empty() {
                    out.push(std::mem::take(&mut token));
                }
                out.push(vec![c]);
                continue;
            }
            if is_accent(c) {
                continue;
            }
            if is_space(c) {
                if !token.is_empty() {
                    out.push(std::mem::take(&mut token));
                }
                continue;
            }
            if is_control(c) {
                continue;
            }
            token.push(c);
        }
        if !token.is_empty() {
            out.push(token);
        }
        out
    }

    fn utf8(chars: &[u32]) -> String {
        chars.iter().filter_map(|c| char::from_u32(*c)).collect()
    }

    /// `WordpieceTokenizer::GreedySearch` straight to ids.
    fn wordpiece(&self, token: &[u32], out: &mut Vec<i64>) {
        if token.len() > MAX_INPUT_CHARS_PER_WORD {
            out.push(self.unk);
            return;
        }
        let mut start = 0;
        while start < token.len() {
            let mut end = token.len();
            let mut found = None;
            while start < end {
                let mut piece = Self::utf8(&token[start..end]);
                if start > 0 {
                    piece = format!("##{piece}");
                }
                if let Some(id) = self.vocab.get(&piece) {
                    found = Some(*id);
                    break;
                }
                end -= 1;
            }
            match found {
                Some(id) => out.push(id),
                None => {
                    out.push(self.unk);
                    break;
                }
            }
            start = end;
        }
    }

    /// v31 `BertTokenizerWrapper::Encode`.
    pub fn encode(&self, text: &str) -> Encoded {
        let mut ids = vec![self.cls];
        for token in Self::basic(text) {
            self.wordpiece(&token, &mut ids);
        }
        ids.push(self.sep);
        ids.truncate(MAX_LEN);
        let n = ids.len();
        Encoded { input_ids: ids, token_type_ids: vec![0; n], attention_mask: vec![1; n] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tok() -> BertTokenizer {
        let vocab = "[PAD]\n[UNK]\n[CLS]\n[SEP]\n[MASK]\nhello\n,\nworld\n!\nun\n##aff\n##able\ncafe\n÷\n";
        BertTokenizer::from_vocab(vocab).expect("vocab")
    }

    #[test]
    fn basic_and_wordpiece_like_ortx() {
        let t = tok();
        assert_eq!(t.encode("Hello, World!").input_ids, vec![2, 5, 6, 7, 8, 3]);
        assert_eq!(t.encode("unaffable").input_ids, vec![2, 9, 10, 11, 3]);
        // Accents go by the Latin-1 table, then lower case: "CAFÉ" -> "cafe".
        assert_eq!(t.encode("CAFÉ").input_ids, vec![2, 12, 3]);
        // `ToLower` maps × to ÷.
        assert_eq!(t.encode("×").input_ids, vec![2, 13, 3]);
        assert_eq!(t.encode("zzz").input_ids, vec![2, 1, 3]);
    }

    #[test]
    fn long_text_loses_its_sep() {
        let t = tok();
        let e = t.encode(&"hello ".repeat(600));
        assert_eq!(e.input_ids.len(), MAX_LEN);
        assert_eq!(*e.input_ids.last().expect("ids"), 5);
    }
}
