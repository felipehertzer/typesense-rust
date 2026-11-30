//! C library number parsing and printing that v31 leans on (`strtol`, `strtoll`, `strtof`, `atof`,
//! `std::ostream << float`), reproduced so coercion and messages match.

/// Length of the leading whitespace `isspace` skips in the C locale.
fn c_space_len(s: &str) -> usize {
    s.bytes().take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')).count()
}

/// `strtoll(s, &end, 10)`: (clamped value, bytes consumed). Consumed is 0 when no digits.
pub fn strtoll(s: &str) -> (i64, usize) {
    let b = s.as_bytes();
    let mut i = c_space_len(s);
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    let start = i;
    let mut acc: i128 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        if acc < (i64::MAX as i128) + 2 {
            acc = acc * 10 + i128::from(b[i] - b'0');
        }
        i += 1;
    }
    if i == start {
        return (0, 0);
    }
    let v = if neg { -acc } else { acc };
    (v.clamp(i64::MIN as i128, i64::MAX as i128) as i64, i)
}

/// v31 `StringUtils::is_int64_t`: the whole string is a base-10 integer (overflow clamps and still passes).
pub fn is_int64(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let (_, n) = strtoll(s);
    n == s.len()
}

/// v31 `StringUtils::is_int32_t` (`strtol` is 64-bit on Linux): whole string, value within int32.
pub fn is_int32(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let (v, n) = strtoll(s);
    n == s.len() && v >= i64::from(i32::MIN) && v <= i64::from(i32::MAX)
}

/// v31 `StringUtils::is_uint32_t` (`strtoul`): whole string; a leading `-` wraps, as `strtoul` does.
pub fn is_uint32(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let (v, n) = strtoll(s);
    if n != s.len() {
        return false;
    }
    let as_ul = v as u64;
    u32::try_from(as_ul).is_ok()
}

/// v31 `StringUtils::is_integer`: starts with a digit or a sign, and `strtol` reads the whole string.
pub fn is_integer(s: &str) -> bool {
    let Some(c) = s.bytes().next() else { return false };
    (c.is_ascii_digit() || c == b'-' || c == b'+') && strtoll(s).1 == s.len()
}

/// `atoll`: leading integer, 0 when none.
pub fn atoll(s: &str) -> i64 {
    strtoll(s).0
}

/// `strtod`-style prefix parse for decimal floats (with inf/nan): (value, bytes consumed).
pub fn strtod(s: &str) -> (f64, usize) {
    let b = s.as_bytes();
    let lead = c_space_len(s);
    let mut i = lead;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let rest = &s[i..];
    let lower: String = rest.chars().take(8).collect::<String>().to_ascii_lowercase();
    for word in ["infinity", "inf", "nan"] {
        if lower.starts_with(word) {
            let end = i + word.len();
            let v: f64 = s[lead..end].parse().unwrap_or(f64::NAN);
            return (v, end);
        }
    }
    let digits_start = i;
    let mut saw_digit = false;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        saw_digit = true;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            saw_digit = true;
        }
    }
    if !saw_digit {
        return (0.0, 0);
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
    }
    let _ = digits_start;
    (s[lead..i].parse().unwrap_or(0.0), i)
}

/// v31 `StringUtils::is_float`: `std::stof` consumes the whole string and the value fits a float.
pub fn is_float(s: &str) -> bool {
    let (v, n) = strtod(s);
    if n == 0 || n != s.len() {
        return false;
    }
    // stof throws out_of_range when strtof reports ERANGE (overflow, or underflow to below FLT_MIN).
    if v.is_finite() && v != 0.0 {
        let a = v.abs();
        if a > f64::from(f32::MAX) || a < f64::from(f32::MIN_POSITIVE) {
            return false;
        }
    }
    true
}

/// `std::atof`.
pub fn atof(s: &str) -> f64 {
    strtod(s).0
}

/// `std::stof` for a string that passed `is_float`.
pub fn stof(s: &str) -> f32 {
    strtod(s).0 as f32
}

/// `std::ostream << float` with default flags: printf `%g`, precision 6.
pub fn float_to_str(v: f32) -> String {
    fmt_g(f64::from(v), 6)
}

/// printf `%.{prec}g`.
pub fn fmt_g(v: f64, prec: usize) -> String {
    if v.is_nan() {
        return if v.is_sign_negative() { "-nan".into() } else { "nan".into() };
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf".into() } else { "inf".into() };
    }
    let p = prec.max(1);
    if v == 0.0 {
        return if v.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    // Exponent after rounding to p significant digits.
    let e_repr = format!("{:.*e}", p - 1, v);
    let (mant, exp) = e_repr.split_once('e').expect("e format");
    let x: i32 = exp.parse().expect("exponent");
    if x < -4 || x >= p as i32 {
        let mant = trim_fraction_zeros(mant);
        let sign = if x < 0 { '-' } else { '+' };
        format!("{mant}e{sign}{:02}", x.abs())
    } else {
        let decimals = (p as i32 - 1 - x).max(0) as usize;
        trim_fraction_zeros(&format!("{v:.decimals$}")).to_string()
    }
}

fn trim_fraction_zeros(s: &str) -> &str {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printf_g() {
        assert_eq!(float_to_str(1.5), "1.5");
        assert_eq!(float_to_str(0.1), "0.1");
        assert_eq!(float_to_str(1e7), "1e+07");
        assert_eq!(float_to_str(123456.0), "123456");
        assert_eq!(float_to_str(1234567.0), "1.23457e+06");
        assert_eq!(float_to_str(0.0001), "0.0001");
        assert_eq!(float_to_str(0.00001), "1e-05");
        assert_eq!(float_to_str(-2.0), "-2");
    }

    #[test]
    fn c_integer_checks() {
        assert!(is_int64("42"));
        assert!(is_int64(" -42"));
        assert!(!is_int64("42 "));
        assert!(!is_int64("4.2"));
        assert!(is_int64("99999999999999999999"));
        assert!(is_int32("2147483647"));
        assert!(!is_int32("2147483648"));
        assert!(is_uint32("40"));
        assert!(!is_uint32("0x10"));
        assert!(is_float("1.5"));
        assert!(is_float(" 2"));
        assert!(!is_float("1.5x"));
        assert!(!is_float("1e40"));
        assert!(is_float("inf"));
    }
}
