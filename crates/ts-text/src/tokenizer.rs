//! Port of v31 `Tokenizer` for the default locale (src/tokenizer.cpp, include/tokenizer.h).

use std::fmt;
use std::iter::FusedIterator;

use crate::translit::transliterate;

/// Word stemmer applied to finished tokens, as v31 `Stemmer::stem`: a stemming dictionary
/// (`ts_engine::stemming`), or Snowball (`ts_snowball`).
pub trait Stemmer: Send + Sync {
    fn stem(&self, word: &str) -> String;
}

impl fmt::Debug for dyn Stemmer + '_ {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stemmer")
    }
}

/// Constructor arguments of v31 `Tokenizer` (include/tokenizer.h:64-71), with the same defaults.
#[derive(Clone, Copy)]
pub struct TokenizerOptions<'a> {
    /// Lowercase ASCII and transliterate non-ASCII. Default `true`.
    pub normalize: bool,
    /// Return the whole text as one untouched token. Default `false`.
    pub no_op: bool,
    /// Field locale. Only `""`, `"en"` and `"de_en"` are supported until Phase 5. Default `""`.
    pub locale: &'a str,
    /// Bytes kept inside tokens (`symbols_to_index`). v31 only accepts one-byte symbols.
    pub symbols_to_index: &'a [u8],
    /// Bytes that end a token, besides space and newline (`token_separators`).
    pub separators: &'a [u8],
    /// Not applied inside a `"` phrase when `"` is in `symbols_to_index`.
    pub stemmer: Option<&'a dyn Stemmer>,
    /// Keep `{...}` placeholders unnormalized (curation rule queries, collection.cpp:1503).
    pub is_placeholder: bool,
    /// Only read by the cyrillic locales (Phase 5).
    pub do_transliterate: bool,
}

impl Default for TokenizerOptions<'_> {
    fn default() -> Self {
        Self {
            normalize: true,
            no_op: false,
            locale: "",
            symbols_to_index: &[],
            separators: &[],
            stemmer: None,
            is_placeholder: false,
            do_transliterate: true,
        }
    }
}

/// One token with v31's `next()` outputs (src/tokenizer.cpp:97).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    /// `token_index`: position among the tokens emitted so far.
    pub index: usize,
    /// `start_index`: byte offset of the token's first character.
    pub start: usize,
    /// `end_index`: byte offset of the token's last byte, inclusive. v31 sets it to the byte before
    /// the separator that ended the token, so it covers skipped trailing punctuation: in
    /// `"U.S. x"`, `us` spans 0..=3 (tokenizer.cpp:264).
    pub end: usize,
}

/// A locale that needs the ICU word-break path, not ported yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsupportedLocale(pub String);

impl fmt::Display for UnsupportedLocale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tokenizer locale `{}` is not supported yet", self.0)
    }
}

impl std::error::Error for UnsupportedLocale {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StreamMode {
    Index,
    Separate,
    Skip,
}

/// v31 `Tokenizer` as an iterator of [`Token`]s.
///
/// v31's `tokenize(std::string&)` re-init is not ported: for the default locale its only caller
/// uses a fresh tokenizer (index.cpp:1226), which is `Tokenizer::new(..)?.next()`. Its `init()`
/// does not reset the read position (tokenizer.cpp:38-67), so reuse only works on the ICU path.
pub struct Tokenizer<'a> {
    text: &'a str,
    i: usize,
    normalize: bool,
    no_op: bool,
    token_counter: usize,
    index_symbols: [bool; 256],
    separator_symbols: [bool; 256],
    out: String,
    /// The text of the token `advance` found last (`text`).
    last: String,
    stemmer: Option<&'a dyn Stemmer>,
    phrase_search_op_prior: bool,
    is_placeholder: bool,
    placeholder_op_prior: bool,
    /// The tokens of an ICU locale, made up front.
    icu_tokens: Option<std::vec::IntoIter<Token>>,
    possessive: Possessive,
    /// The word of the token `advance` found last when it is a possessive (`Possessive`), empty otherwise.
    possessive_word: String,
}

/// Not in v31: an English possessive (`Deloitte’s`, `Deloitte's`) is also indexed as its word (`deloitte`), as
/// Elasticsearch's `english_possessive` filter reads it, at the same position as v31's token (`deloittes`, the
/// apostrophe dropped and the `s` kept). `Deloitte` then finds it as written, unstemmed (case-sensitive and Boolean
/// searches), and every word v31 matched still matches (`McDonalds` finds `McDonald's`). The apostrophes are the
/// filter's: `'`, `’` and `＇`.
///
/// Fed every character of a word in order, with the word's length before and after it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Possessive {
    after_apostrophe: bool,
    cut: Option<usize>,
}

impl Possessive {
    pub fn is_apostrophe(ch: char) -> bool {
        matches!(ch, '\'' | '\u{2019}' | '\u{FF07}')
    }

    pub fn read(&mut self, ch: char, before: usize, after: usize) {
        if after > before {
            self.cut = (self.after_apostrophe && matches!(ch, 's' | 'S')).then_some(before);
            self.after_apostrophe = false;
        } else {
            // A dropped apostrophe after some of the word; other dropped characters leave a cut in place (`’s.`).
            self.after_apostrophe = before > 0 && Self::is_apostrophe(ch);
        }
    }

    /// Ends the word: its length without the `'s` when it ends with one.
    pub fn finish(&mut self) -> Option<usize> {
        self.after_apostrophe = false;
        self.cut.take()
    }
}

impl<'a> Tokenizer<'a> {
    pub fn new(text: &'a str, options: TokenizerOptions<'a>) -> Result<Self, UnsupportedLocale> {
        // ICU locales (tokenizer.cpp:45-89, :110-238); `ja` also goes through kakasi (`crate::kakasi`).
        let icu = if uses_default_path(options.locale) {
            None
        } else {
            Some(crate::icu::icu().ok_or_else(|| UnsupportedLocale(options.locale.to_owned()))?)
        };
        let mut index_symbols = [false; 256];
        for &c in options.symbols_to_index {
            index_symbols[usize::from(c)] = true;
        }
        let mut separator_symbols = [false; 256];
        for &c in options.separators {
            separator_symbols[usize::from(c)] = true;
        }
        Ok(Self {
            text,
            i: 0,
            normalize: options.normalize,
            no_op: options.no_op,
            token_counter: 0,
            index_symbols,
            separator_symbols,
            out: String::new(),
            stemmer: options.stemmer,
            phrase_search_op_prior: false,
            is_placeholder: options.is_placeholder,
            placeholder_op_prior: false,
            icu_tokens: None,
            last: String::new(),
            possessive: Possessive::default(),
            possessive_word: String::new(),
        })
        .map(|mut t| {
            if let Some(icu) = icu
                && !t.no_op
            {
                t.icu_tokens = Some(t.icu_tokenize(icu, options.locale, options.do_transliterate).into_iter());
            }
            t
        })
    }

    /// v31's ICU path (tokenizer.cpp:110-238): the text broken into words by the locale's rules, each word
    /// normalized as the locale wants, ASCII bytes outside the indexed symbols dropped.
    fn icu_tokenize(&self, icu: &crate::icu::Icu, locale: &str, do_transliterate: bool) -> Vec<Token> {
        let mut t16: Vec<u16> = self.text.encode_utf16().collect();
        if locale == "zh" {
            t16 = icu.transliterate("Traditional-Simplified", &t16);
        } else if locale == "ja" && self.normalize {
            // v31 (tokenizer.cpp:62): the text in hiragana, words spaced (the offsets are the converted text's).
            t16 = crate::kakasi::normalize(self.text).encode_utf16().collect();
        }
        if locale == "fa" {
            for c in &mut t16 {
                if *c == 0x200C {
                    *c = 0x20;
                }
            }
        }
        let cyrillic = is_cyrillic(locale);
        let breaks = icu.word_breaks(locale, &t16);
        let mut out = Vec::new();
        let mut counter = 0;
        let mut utf8_start = 0usize;
        for w in breaks.windows(2) {
            let seg = &t16[w[0]..w[1]];
            let original = String::from_utf16_lossy(seg);
            let mut offset_size = original.len();
            let word = if locale == "ko" {
                match icu.nfkd(seg) {
                    Some(d) => {
                        let s = String::from_utf16_lossy(&d);
                        offset_size = s.len();
                        s
                    }
                    None => String::new(),
                }
            } else if self.normalize && cyrillic {
                let mut raw: Vec<u16> = seg.to_vec();
                if let Some(stemmer) = self.stemmer {
                    raw = stemmer.stem(&String::from_utf16_lossy(&raw)).encode_utf16().collect();
                }
                if do_transliterate {
                    crate::romanize::romanize(icu, locale, &raw).replace('"', "")
                } else {
                    String::from_utf16_lossy(&raw).replace('"', "")
                }
            } else if self.normalize && locale == "th" {
                match icu.nfkc(seg) {
                    Some(d) => String::from_utf16_lossy(
                        &d.into_iter().filter(|c| !(0x2000..=0x206F).contains(c)).collect::<Vec<u16>>(),
                    ),
                    None => String::new(),
                }
            } else if self.normalize && locale == "ja" {
                crate::kakasi::normalize(&original)
            } else if self.normalize && is_accent_folded(locale) {
                // Deviation (v31 issue #3037): diacritics go, as the default locale's transliteration takes them
                // (`dipticos` and `dip` find `Dípticos`); v31 kept them, so only a typo-tolerant whole word matched.
                String::from_utf16_lossy(&icu.transliterate(ACCENT_FOLD, &icu.fold_case(seg)))
            } else {
                String::from_utf16_lossy(&icu.fold_case(seg))
            };
            let skipped =
                (locale == "zh" && (word == "，" || word == "─" || word == "。")) || (locale == "ko" && word == "·");
            let token = if skipped {
                None
            } else {
                let kept: Vec<u8> = word
                    .bytes()
                    .filter(|b| !b.is_ascii() || self.stream_mode(*b) == StreamMode::Index)
                    .map(|b| b.to_ascii_lowercase())
                    .collect();
                (!kept.is_empty()).then(|| String::from_utf8_lossy(&kept).into_owned())
            };
            let start = utf8_start;
            let end = (utf8_start + offset_size).saturating_sub(1);
            utf8_start = end + 1;
            if let Some(mut token) = token {
                if let Some(stemmer) = self.stemmer
                    && !cyrillic
                {
                    token = stemmer.stem(&token);
                }
                out.push(Token { text: token, index: counter, start, end });
                counter += 1;
            }
        }
        out
    }

    /// Gives the next token the index of the one just returned (tokenizer.cpp:395).
    pub fn decr_token_counter(&mut self) {
        self.token_counter = self.token_counter.saturating_sub(1);
    }

    /// True for ASCII bytes that are not kept in tokens (tokenizer.cpp:401).
    pub fn should_skip_char(&self, c: u8) -> bool {
        c.is_ascii() && self.stream_mode(c) != StreamMode::Index
    }

    // include/tokenizer.h:56-60. Only called for ASCII bytes, where C-locale isalnum is ASCII.
    fn stream_mode(&self, c: u8) -> StreamMode {
        if c.is_ascii_alphanumeric() || self.index_symbols[usize::from(c)] {
            StreamMode::Index
        } else if c == b' ' || c == b'\n' || self.separator_symbols[usize::from(c)] {
            StreamMode::Separate
        } else {
            StreamMode::Skip
        }
    }

    /// Makes the token gathered in `out` the last one (`text`), stemmed when there is a stemmer, and empties `out`
    /// (both buffers keep their capacity: no allocation per token without a stemmer).
    fn finish_token(&mut self) {
        let cut = self.possessive.finish();
        self.possessive_word.clear();
        match self.stemmer {
            Some(stemmer) if !self.phrase_search_op_prior => {
                self.last = stemmer.stem(&self.out);
                if let Some(n) = cut {
                    let word = stemmer.stem(&self.out[..n]);
                    if word != self.last {
                        self.possessive_word = word;
                    }
                }
            }
            _ => {
                if let Some(n) = cut {
                    self.possessive_word.push_str(&self.out[..n]);
                }
                std::mem::swap(&mut self.last, &mut self.out);
            }
        }
        self.out.clear();
    }

    /// The text of the token `advance` found last.
    pub fn text(&self) -> &str {
        &self.last
    }

    /// The word of the token `advance` found last when that token is a possessive (`Possessive`): indexed at the
    /// token's position too.
    pub fn possessive_word(&self) -> Option<&str> {
        (!self.possessive_word.is_empty()).then_some(self.possessive_word.as_str())
    }

    fn next_index(&mut self) -> usize {
        self.token_counter += 1;
        self.token_counter - 1
    }
}

/// Where a token is (`Tokenizer::advance`; its text is `Tokenizer::text`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenAt {
    pub index: usize,
    pub start: usize,
    pub end: usize,
}

impl Tokenizer<'_> {
    /// The next token, as `next` gives it, its text left in the tokenizer (`text`) until the next call: no copy of
    /// it is made (a highlight walks each hit's text a token at a time, and a `String` per token was most of it).
    pub fn advance(&mut self) -> Option<TokenAt> {
        self.possessive_word.clear();
        if let Some(it) = self.icu_tokens.as_mut() {
            let t = it.next()?;
            self.last = t.text;
            return Some(TokenAt { index: t.index, start: t.start, end: t.end });
        }
        let text = self.text;
        let bytes = text.as_bytes();

        if self.no_op {
            // tokenizer.cpp:98-108. v31 leaves token_index untouched; callers start it at 0.
            if self.i == bytes.len() {
                return None;
            }
            self.i = bytes.len();
            self.last.clear();
            self.last.push_str(text);
            return Some(TokenAt { index: self.token_counter, start: 0, end: bytes.len() - 1 });
        }

        // `out` is empty on entry, so `start` is always set before a token is returned.
        let mut start = 0;
        while self.i < bytes.len() {
            let c = bytes[self.i];
            if c.is_ascii() {
                match self.stream_mode(c) {
                    StreamMode::Skip => {
                        self.possessive.read(char::from(c), self.out.len(), self.out.len());
                        self.i += 1;
                        continue;
                    }
                    StreamMode::Separate => {
                        if self.out.is_empty() {
                            self.i += 1;
                            continue;
                        }
                        // Returned even when the stemmer yields "" (tokenizer.cpp:249-266).
                        self.finish_token();
                        let index = self.next_index();
                        let end = self.i - 1;
                        self.i += 1;
                        return Some(TokenAt { index, start, end });
                    }
                    StreamMode::Index => {
                        if self.out.is_empty() {
                            start = self.i;
                        }
                        // Every path below adds this one character.
                        self.possessive.read(char::from(c), self.out.len(), self.out.len() + 1);
                        // tokenizer.cpp:272-296. A `"` only reaches here when it is in
                        // symbols_to_index; it stays in the token.
                        if c == b'"' {
                            self.phrase_search_op_prior = !self.phrase_search_op_prior;
                        } else if self.is_placeholder && !self.placeholder_op_prior && c == b'{' {
                            self.placeholder_op_prior = true;
                            self.out.push('{');
                            self.i += 1;
                            continue;
                        } else if self.is_placeholder && self.placeholder_op_prior {
                            self.out.push(char::from(c));
                            if c == b'}' {
                                self.placeholder_op_prior = false;
                            }
                            self.i += 1;
                            continue;
                        }
                        let c = if self.normalize { c.to_ascii_lowercase() } else { c };
                        self.out.push(char::from(c));
                        self.i += 1;
                        continue;
                    }
                }
            }

            // tokenizer.cpp:300-350. v31 groups a lead byte with its continuation bytes: one char.
            if self.out.is_empty() {
                start = self.i;
            }
            let ch = text[self.i..].chars().next().expect("index is on a char boundary");
            self.i += ch.len_utf8();
            let before = self.out.len();
            if !self.normalize || !transliterate(ch, &mut self.out) {
                self.out.push(ch);
            }
            self.possessive.read(ch, before, self.out.len());
        }

        // tokenizer.cpp:353-367
        self.finish_token();
        if self.last.is_empty() {
            return None;
        }
        let index = self.next_index();
        Some(TokenAt { index, start, end: self.i.wrapping_sub(1) })
    }
}

impl Iterator for Tokenizer<'_> {
    type Item = Token;

    /// The next token with its text copied out (`advance` without the copy).
    fn next(&mut self) -> Option<Token> {
        let at = self.advance()?;
        Some(Token { text: self.last.clone(), index: at.index, start: at.start, end: at.end })
    }
}

impl FusedIterator for Tokenizer<'_> {}

/// All tokens of `text`, as v31 `Tokenizer::tokenize(std::vector<std::string>&)` (tokenizer.cpp:370).
pub fn tokenize(text: &str, options: TokenizerOptions<'_>) -> Result<Vec<String>, UnsupportedLocale> {
    Ok(Tokenizer::new(text, options)?.map(|t| t.text).collect())
}

// tokenizer.cpp:69 and :110: these locales skip ICU.
pub fn uses_default_path(locale: &str) -> bool {
    matches!(locale, "" | "en" | "de_en")
}

/// tokenizer.cpp:390
/// The ICU transliteration that takes diacritics off (`í` → `i`, `ç` → `c`, `ñ` → `n`).
const ACCENT_FOLD: &str = "NFD; [:Nonspacing Mark:] Remove; NFC";

/// Locales whose words are indexed and searched without diacritics: Romance languages, where a query typed
/// without accents is the usual form (`dipticos` for `Dípticos`). Not those where an accented letter is a letter
/// of its own (de, sv, fi, tr, pl, …).
pub fn is_accent_folded(locale: &str) -> bool {
    matches!(locale, "es" | "pt" | "fr" | "it" | "ca")
}

pub fn is_cyrillic(locale: &str) -> bool {
    matches!(locale, "el" | "bg" | "ru" | "sr" | "uk" | "be")
}

/// tokenizer.cpp:418
pub fn has_word_tokenizer(locale: &str) -> bool {
    matches!(locale, "th" | "ja") || is_cyrillic(locale)
}

/// Trims spaces and lowercases ASCII, for analytics queries (tokenizer.cpp:405).
///
/// v31 checks the byte of the untrimmed text at the same index (:410), so after leading spaces a
/// letter is only lowercased when the byte it shifted over is ASCII: `" éA"` stays `"éA"`.
pub fn normalize_ascii_no_spaces(text: &str) -> String {
    let original = text.as_bytes();
    let mut bytes = text.trim_matches(' ').as_bytes().to_vec();
    for (i, b) in bytes.iter_mut().enumerate() {
        if original[i].is_ascii() {
            b.make_ascii_lowercase();
        }
    }
    String::from_utf8(bytes).expect("ASCII lowercasing keeps UTF-8 valid")
}
