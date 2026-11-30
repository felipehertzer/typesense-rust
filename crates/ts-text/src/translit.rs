//! v31's `iconv("ASCII//TRANSLIT")` step for one non-ASCII character (src/tokenizer.cpp:320-350).
//!
//! v31 links GNU libiconv 1.17 statically (WORKSPACE:310-314; `Tokenizer::Tokenizer` calls
//! `libiconv_open`), so glibc's iconv and the process locale play no part. The table is generated
//! from the v31 binary itself by `gen/gen.sh`.

use crate::translit_table::TRANSLIT;

/// What v31 appends to the token for `ch` when normalizing.
///
/// `None` means libiconv failed with EILSEQ and v31 keeps the original character (:330-332).
/// Otherwise v31 keeps only the ASCII alphanumerics of what libiconv left in its 5-byte buffer,
/// lowercased (:334-349). That buffer can hold a partial write: U+33AF (㎯) fails with E2BIG after
/// writing "rad/s", and v31 appends "rads".
pub(crate) fn transliterate(ch: char, out: &mut String) -> bool {
    let Ok(pos) = TRANSLIT.binary_search_by_key(&u32::from(ch), |&(cp, _)| cp) else {
        return false;
    };
    for b in TRANSLIT[pos].1.bytes() {
        // libiconv never writes non-ASCII here (checked by gen/oracle.cpp).
        if b.is_ascii_alphanumeric() {
            out.push(char::from(b.to_ascii_lowercase()));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(ch: char) -> Option<String> {
        let mut s = String::new();
        transliterate(ch, &mut s).then_some(s)
    }

    #[test]
    fn table_is_sorted_and_non_ascii() {
        assert!(TRANSLIT.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(TRANSLIT.iter().all(|&(cp, s)| cp >= 0x80 && s.is_ascii() && s.len() <= 5));
    }

    #[test]
    fn libiconv_samples() {
        assert_eq!(piece('à').as_deref(), Some("a")); // "`a"
        assert_eq!(piece('ä').as_deref(), Some("a")); // "\"a"
        assert_eq!(piece('ß').as_deref(), Some("ss"));
        assert_eq!(piece('½').as_deref(), Some("12")); // " 1/2 "
        assert_eq!(piece('¥').as_deref(), Some("yen"));
        assert_eq!(piece('Ł').as_deref(), Some("l"));
        assert_eq!(piece('ø').as_deref(), Some("o"));
        assert_eq!(piece('’').as_deref(), Some("")); // "'"
        assert_eq!(piece('\u{a0}').as_deref(), Some("")); // " "
        assert_eq!(piece('㎯').as_deref(), Some("rads")); // E2BIG, partial "rad/s"
        assert_eq!(piece('你'), None);
        assert_eq!(piece('😀'), None);
        assert_eq!(piece('\u{301}'), None);
    }
}
