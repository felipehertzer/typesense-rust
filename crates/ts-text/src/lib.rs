//! Text tokenization, ported from Typesense v31 `src/tokenizer.cpp` and `include/tokenizer.h`.
//!
//! The default locale (`""`, `"en"`, `"de_en"`) produces the same tokens, token indexes and byte offsets as
//! v31; `data/v31_tokens.txt` holds the real v31 output it is tested against (see `gen/gen.sh`). The other
//! locales go through ICU as v31 sends them (`icu`), except `ja` (v31's kakasi).

pub mod icu;
pub mod kakasi;
mod romanize;
mod tokenizer;
mod translit;
#[rustfmt::skip]
mod translit_table;

#[cfg(test)]
mod tests;

pub use tokenizer::{
    Possessive, Stemmer, Token, TokenAt, Tokenizer, TokenizerOptions, UnsupportedLocale, has_word_tokenizer,
    is_accent_folded, is_cyrillic, normalize_ascii_no_spaces, tokenize, uses_default_path,
};

/// What the default locale indexes for a non-ASCII character (`é` → `e`, `ß` → `ss`): its ASCII letters and digits,
/// lowercase; None when the character is kept as it is.
pub fn transliterated(ch: char) -> Option<String> {
    let mut s = String::new();
    translit::transliterate(ch, &mut s).then_some(s)
}
