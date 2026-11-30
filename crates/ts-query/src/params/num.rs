//! `strtoul`/`strtoll` (glibc, LP64, base 10) and the `std::stoul`/`std::stoll` wrappers v31 calls
//! after its `is_uint32_t`/`is_int64_t` checks. `filter`'s helpers clamp instead of wrapping and do not report
//! the cases where the `std::sto*` call throws, which matter here.

use crate::filter::cstr::{c_str, space_and_sign};

/// Base-10 `strto*` scan: (negative, magnitude saturated past `u64::MAX`, end index); `None` when no digit.
fn scan(b: &[u8]) -> Option<(bool, u128, usize)> {
    let (neg, mut i) = space_and_sign(b);
    let start = i;
    let mut mag: u128 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        mag = (mag * 10 + u128::from(b[i] - b'0')).min(u128::from(u64::MAX) + 1);
        i += 1;
    }
    (i > start).then_some((neg, mag, i))
}

/// C `strtoul`: (value, end, ERANGE). A leading `-` negates in unsigned arithmetic, so `-1` is `ULONG_MAX` and
/// `-18446744069414584321` is `4294967295`; a magnitude past `ULONG_MAX` gives `ULONG_MAX` with ERANGE. No digits:
/// `(0, 0, false)`, the end pointer staying at the start.
pub(crate) fn strtoul(b: &[u8]) -> (u64, usize, bool) {
    match scan(b) {
        None => (0, 0, false),
        Some((_, mag, end)) if mag > u128::from(u64::MAX) => (u64::MAX, end, true),
        Some((neg, mag, end)) => {
            let v = mag as u64;
            (if neg { v.wrapping_neg() } else { v }, end, false)
        }
    }
}

/// `StringUtils::is_uint32_t` (include/string_utils.h:203): `strtoul` reads up to the NUL and the value fits u32.
/// Leading whitespace and a sign are accepted, as `strtoul` does.
pub(crate) fn is_uint32_t(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let cs = c_str(s.as_bytes());
    let (v, end, _) = strtoul(cs);
    end == cs.len() && u32::try_from(v).is_ok()
}

/// `std::stoul`: `None` where it throws (no digits: `invalid_argument`; ERANGE: `out_of_range`).
pub(crate) fn stoul(s: &str) -> Option<u64> {
    let cs = c_str(s.as_bytes());
    match strtoul(cs) {
        (_, 0, _) | (_, _, true) => None,
        (v, _, false) => Some(v),
    }
}

/// `std::stoll`: `None` where it throws (no digits, or outside the i64 range).
pub(crate) fn stoll(s: &str) -> Option<i64> {
    let (neg, mag, _) = scan(c_str(s.as_bytes()))?;
    let v = if neg { -(mag as i128) } else { mag as i128 };
    i64::try_from(v).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uint32_follows_strtoul() {
        for ok in ["0", "4294967295", "+5", "-0", " 7", "\t7", "-18446744069414584321", "5\0junk", "\0"] {
            assert!(is_uint32_t(ok), "{ok:?}");
        }
        for bad in ["", "-1", "4294967296", "5 ", "1.0", "0x10", "abc", " ", "-", "99999999999999999999999"] {
            assert!(!is_uint32_t(bad), "{bad:?}");
        }
        assert_eq!(stoul("-18446744069414584321"), Some(4294967295));
        assert_eq!(stoul("\0"), None, "is_uint32_t passes, stoul throws");
        assert_eq!(stoul("12abc"), Some(12));
        assert_eq!(stoul("-1"), Some(u64::MAX));
        assert_eq!(stoul("18446744073709551616"), None);
    }

    #[test]
    fn signed_wrappers_throw_where_cpp_does() {
        assert_eq!(stoll("9223372036854775807"), Some(i64::MAX));
        assert_eq!(stoll("-9223372036854775808"), Some(i64::MIN));
        assert_eq!(stoll("9223372036854775808"), None);
        assert_eq!(stoll(""), None);
    }
}
