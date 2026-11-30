//! Byte encodings the crates share: percent-encoding with the bytes each use keeps, and lowercase hex.

use std::fmt::Write;

/// `s` with every byte `keep` refuses written `%XX` (uppercase hex); with `plus`, a space as `+` (form encoding).
/// `keep` takes ASCII bytes only.
pub fn percent(s: &str, keep: impl Fn(u8) -> bool, plus: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if keep(b) {
            out.push(char::from(b));
        } else if plus && b == b' ' {
            out.push('+');
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// RFC 3986's unreserved bytes: letters, digits, `-`, `_`, `.` and `~`.
pub fn unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~')
}

/// `bytes` as lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodings() {
        assert_eq!(percent("a+b/c&d ~é", unreserved, false), "a%2Bb%2Fc%26d%20~%C3%A9");
        assert_eq!(percent("a b*", |b| b.is_ascii_alphanumeric() || b == b'*', true), "a+b*");
        assert_eq!(hex(&[0, 15, 255]), "000fff");
    }
}
