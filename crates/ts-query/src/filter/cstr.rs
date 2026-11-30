//! v31's string and number helpers with their exact C/C++ semantics (include/string_utils.h,
//! src/string_utils.cpp): space-only trim, `split`, `split_to_values`, and the `strtol`/`strtof` based checks.

use std::fmt::Write as _;

/// `s[i]` as C++ `std::string::operator[]`: `'\0'` at (and, defensively, past) the end.
pub(crate) fn at(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

/// C++ `while (++i < s.size() && s[i] == ' ');` starting from `i`; returns where it stopped.
pub(crate) fn skip_spaces_after(s: &[u8], mut i: usize) -> usize {
    loop {
        i += 1;
        if !(i < s.len() && s[i] == b' ') {
            return i;
        }
    }
}

pub(crate) fn find_byte(s: &[u8], c: u8, from: usize) -> Option<usize> {
    s.get(from..)?.iter().position(|&b| b == c).map(|p| p + from)
}

/// `StringUtils::trim`: strips ' ' only, not tabs or newlines (include/string_utils.h:110).
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(' ')
}

pub(crate) fn trim_bytes(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&c| c != b' ').unwrap_or(s.len());
    let end = s.iter().rposition(|&c| c != b' ').map_or(start, |p| p + 1);
    &s[start..end]
}

/// `StringUtils::split(s, out, delim)` with its defaults: pieces trimmed of spaces, empty pieces dropped.
pub(crate) fn split(s: &str, delim: &str) -> Vec<String> {
    s.split(delim).map(trim).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

fn bytes_to_string(b: Vec<u8>) -> String {
    // Only ASCII bytes are ever removed from valid UTF-8, so this never needs the lossy path.
    String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// `StringUtils::split_to_values` (src/string_utils.cpp:151): comma-separated values where backticks quote. A
/// backtick after `\` is kept (with the backslash); a backtick right after an opening one keeps the quote open;
/// values are trimmed of spaces but empty ones are kept.
pub fn split_to_values(s: &str) -> Vec<String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut inside_tick = false;
    let mut buffer: Vec<u8> = Vec::new();
    for i in 0..b.len() {
        let c = b[i];
        let escaped_tick = i != 0 && c == b'`' && b[i - 1] == b'\\';
        match c {
            b'`' => {
                if escaped_tick {
                    buffer.push(c);
                } else {
                    // Closes only around a non-empty value; otherwise (re)opens.
                    inside_tick = !inside_tick || buffer.is_empty();
                }
            }
            b',' if !inside_tick => {
                out.push(trim(&bytes_to_string(std::mem::take(&mut buffer))).to_string());
            }
            _ => buffer.push(c),
        }
    }
    if !buffer.is_empty() {
        out.push(trim(&bytes_to_string(buffer)).to_string());
    }
    out
}

/// C `isspace` in the C locale.
fn is_c_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// What `c_str()` sees: the bytes before the first NUL (a `%00` in a URL value gets this far).
pub(crate) fn c_str(b: &[u8]) -> &[u8] {
    b.iter().position(|&c| c == 0).map_or(b, |p| &b[..p])
}

/// Where the digits of a C `strto*` number start: past the leading C spaces and an optional `+`/`-` (whether it was
/// `-`).
pub(crate) fn space_and_sign(b: &[u8]) -> (bool, usize) {
    let mut i = 0;
    while i < b.len() && is_c_space(b[i]) {
        i += 1;
    }
    let neg = i < b.len() && b[i] == b'-';
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    (neg, i)
}

/// C `strtol`/`strtoll` in base 10 on LP64: the value clamped to the i64 range (as on ERANGE) and the index where
/// parsing stopped; 0 when no digits were read (C then points the end pointer at the start).
fn strtoll(b: &[u8]) -> (i64, usize) {
    let (neg, mut i) = space_and_sign(b);
    let digits_start = i;
    let mut v: i128 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        v = (v * 10 + i128::from(b[i] - b'0')).min(i128::from(u64::MAX));
        i += 1;
    }
    if i == digits_start {
        return (0, 0);
    }
    let v = if neg { -v } else { v };
    (v.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64, i)
}

/// `StringUtils::is_integer` (include/string_utils.h:168): starts with a digit or sign and `strtol` reads to the end.
/// Overflowing values still count.
pub(crate) fn is_integer(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() || !(b[0].is_ascii_digit() || b[0] == b'-' || b[0] == b'+') {
        return false;
    }
    let cs = c_str(b);
    strtoll(cs).1 == cs.len()
}

/// `StringUtils::is_int32_t` (include/string_utils.h:213); leading whitespace is allowed, as in `strtol`.
pub(crate) fn is_int32_t(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let cs = c_str(s.as_bytes());
    let (v, end) = strtoll(cs);
    end == cs.len() && i32::try_from(v).is_ok()
}

/// `StringUtils::is_int64_t` (include/string_utils.h:193). `strtoll` clamps on overflow and the range check cannot
/// fail, so `99999999999999999999` passes.
pub(crate) fn is_int64_t(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let cs = c_str(s.as_bytes());
    strtoll(cs).1 == cs.len()
}

/// `StringUtils::is_float` (include/string_utils.h:157): `std::stof` converts without ERANGE and reads every byte.
pub(crate) fn is_float(s: &str) -> bool {
    matches!(strtof(s), Some((_, n)) if n == s.len())
}

/// `std::stof`: the value of a string `is_float` accepted.
pub(crate) fn stof(s: &str) -> f32 {
    strtof(s).map_or(0.0, |(v, _)| v)
}

fn starts_with_ci(b: &[u8], word: &[u8]) -> bool {
    b.len() >= word.len() && b[..word.len()].eq_ignore_ascii_case(word)
}

/// glibc `strtof` in the C locale: the value and the bytes consumed, or `None` when nothing converts
/// (`std::stof` throws `invalid_argument`) or the result is out of range (ERANGE; `std::stof` throws
/// `out_of_range`). Underflow counts as ERANGE when a non-zero input ends up zero or subnormal.
pub(crate) fn strtof(s: &str) -> Option<(f32, usize)> {
    let b = c_str(s.as_bytes());
    let (neg, i) = space_and_sign(b);
    let rest = &b[i..];
    let sign = if neg { -1.0f32 } else { 1.0 };
    if starts_with_ci(rest, b"inf") {
        let n = if starts_with_ci(rest, b"infinity") { 8 } else { 3 };
        return Some((sign * f32::INFINITY, i + n));
    }
    if starts_with_ci(rest, b"nan") {
        let mut n = 3;
        if rest.get(3) == Some(&b'(') {
            let mut j = 4;
            while j < rest.len() && (rest[j].is_ascii_alphanumeric() || rest[j] == b'_') {
                j += 1;
            }
            if rest.get(j) == Some(&b')') {
                n = j + 1;
            }
        }
        return Some((f32::NAN, i + n));
    }
    if rest.len() > 2
        && rest[0] == b'0'
        && (rest[1] | 0x20) == b'x'
        && let Some((v, nonzero, n)) = hex_float(&rest[2..])
    {
        return range_checked(sign * v, nonzero).map(|v| (v, i + 2 + n));
    }

    let mut j = 0;
    let mut text = String::from(if neg { "-" } else { "" });
    let mut nonzero = false;
    let int_start = j;
    while j < rest.len() && rest[j].is_ascii_digit() {
        j += 1;
    }
    let int_digits = &rest[int_start..j];
    let mut frac_digits: &[u8] = &[];
    if j < rest.len() && rest[j] == b'.' {
        let fs = j + 1;
        let mut k = fs;
        while k < rest.len() && rest[k].is_ascii_digit() {
            k += 1;
        }
        if !int_digits.is_empty() || k > fs {
            frac_digits = &rest[fs..k];
            j = k;
        }
    }
    if int_digits.is_empty() && frac_digits.is_empty() {
        return None;
    }
    for d in int_digits.iter().chain(frac_digits) {
        nonzero |= *d != b'0';
    }
    text.push_str(if int_digits.is_empty() { "0" } else { std::str::from_utf8(int_digits).ok()? });
    text.push('.');
    text.push_str(if frac_digits.is_empty() { "0" } else { std::str::from_utf8(frac_digits).ok()? });
    if j < rest.len()
        && (rest[j] | 0x20) == b'e'
        && let Some((exp, end)) = exponent(rest, j + 1)
    {
        let _ = write!(text, "e{exp}");
        j = end;
    }
    let v: f32 = text.parse().ok()?;
    range_checked(v, nonzero).map(|v| (v, i + j))
}

/// The signed decimal exponent at `b[k..]` (after its `e` or `p`; capped at a million, past any float) and where it
/// ends; `None` without digits (`strtof` then stops before the letter).
fn exponent(b: &[u8], mut k: usize) -> Option<(i64, usize)> {
    let neg = k < b.len() && b[k] == b'-';
    if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
        k += 1;
    }
    let start = k;
    let mut e: i64 = 0;
    while k < b.len() && b[k].is_ascii_digit() {
        e = (e * 10 + i64::from(b[k] - b'0')).min(1_000_000);
        k += 1;
    }
    (k > start).then_some((if neg { -e } else { e }, k))
}

fn range_checked(v: f32, nonzero: bool) -> Option<f32> {
    if v.is_infinite() || (nonzero && (v == 0.0 || v.is_subnormal())) { None } else { Some(v) }
}

/// The part of a hex float after `0x`: value, whether any digit was non-zero, and bytes consumed.
fn hex_float(b: &[u8]) -> Option<(f32, bool, usize)> {
    let mut j = 0;
    let mut mant: u64 = 0;
    let mut exp: i64 = 0;
    let mut digits = 0;
    let mut nonzero = false;
    let mut add = |d: u8, frac: bool, mant: &mut u64, exp: &mut i64| {
        nonzero |= d != 0;
        if *mant < (1u64 << 56) {
            *mant = *mant * 16 + u64::from(d);
            if frac {
                *exp -= 4;
            }
        } else {
            if d != 0 {
                *mant |= 1; // sticky
            }
            if !frac {
                *exp += 4;
            }
        }
    };
    while j < b.len() && b[j].is_ascii_hexdigit() {
        add(hex_val(b[j]), false, &mut mant, &mut exp);
        j += 1;
        digits += 1;
    }
    if j < b.len() && b[j] == b'.' {
        let mut k = j + 1;
        let mut frac = 0;
        while k < b.len() && b[k].is_ascii_hexdigit() {
            add(hex_val(b[k]), true, &mut mant, &mut exp);
            k += 1;
            frac += 1;
        }
        if digits > 0 || frac > 0 {
            j = k;
            digits += frac;
        }
    }
    if digits == 0 {
        return None;
    }
    if j < b.len()
        && (b[j] | 0x20) == b'p'
        && let Some((e, end)) = exponent(b, j + 1)
    {
        exp += e;
        j = end;
    }
    let mut v = mant as f64;
    let mut e = exp.clamp(-2000, 2000) as i32;
    while e > 0 {
        let step = e.min(1000);
        v *= 2f64.powi(step);
        e -= step;
    }
    while e < 0 {
        let step = e.max(-1000);
        v *= 2f64.powi(step);
        e -= step;
    }
    Some((v as f32, nonzero, j))
}

fn hex_val(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        _ => (c | 0x20) - b'a' + 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_follow_strtof() {
        for ok in [
            "1",
            "-1.5",
            "1e5",
            "1.",
            ".5",
            "inf",
            "-Infinity",
            "NaN",
            "nan(abc)",
            "0x1p3",
            "0X.8",
            "3.4028235e38",
            "0e-999",
        ] {
            assert!(is_float(ok), "{ok}");
        }
        for bad in ["", ".", "e5", "1e", "1..5", "1e40", "-1e40", "1e-50", "1e-40", "0x", "5 ", "abc", "1,5", "nan("] {
            assert!(!is_float(bad), "{bad}");
        }
        assert!(is_float(" 5"), "strtof skips leading whitespace");
        assert_eq!(stof("0x1p3"), 8.0);
    }

    #[test]
    fn integers_follow_strtol() {
        assert!(is_integer("+5") && is_integer("-0") && is_integer("99999999999999999999999"));
        assert!(!is_integer("-") && !is_integer(" 5") && !is_integer("5 ") && !is_integer("1.0"));
        assert!(is_int32_t("2147483647") && !is_int32_t("2147483648") && is_int32_t("\t5"));
        assert!(is_int64_t("99999999999999999999") && is_int64_t("\t5") && !is_int64_t("") && !is_int64_t("5x"));
    }

    #[test]
    fn values_split_on_unquoted_commas() {
        assert_eq!(split_to_values("a, `b, c`, d"), ["a", "b, c", "d"]);
        assert_eq!(split_to_values("`a\\`b`"), ["a\\`b"]);
        assert_eq!(split_to_values(",a,,"), ["", "a", ""]);
        assert_eq!(split_to_values("a, "), ["a", ""]);
        assert!(split_to_values("``").is_empty());
        assert_eq!(split_to_values("`foo`, ``"), ["foo", ""]);
        assert_eq!(split_to_values("x`y`z"), ["xyz"]);
    }
}
