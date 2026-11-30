//! `std::string` operations on bytes with C++'s `size_t` semantics: `npos` is `usize::MAX` and index arithmetic
//! wraps, so the ports below can follow v31's `find`/`substr` expressions literally, including their overflow.

pub(crate) const NPOS: usize = usize::MAX;

/// `s[i]`, `'\0'` at or past the end (`operator[]` at `size()`).
pub(crate) fn at(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

/// `s.find(c, from)`.
pub(crate) fn find(s: &[u8], c: u8, from: usize) -> usize {
    s.get(from..).and_then(|t| t.iter().position(|&b| b == c)).map_or(NPOS, |p| p + from)
}

/// `s.find(pat, from)` for a non-empty `pat`.
pub(crate) fn find_str(s: &[u8], pat: &[u8], from: usize) -> usize {
    s.get(from..).and_then(|t| t.windows(pat.len()).position(|w| w == pat)).map_or(NPOS, |p| p + from)
}

/// `s.rfind(c, pos)`: the last `c` at or before `pos`.
pub(crate) fn rfind(s: &[u8], c: u8, pos: usize) -> usize {
    let end = pos.saturating_add(1).min(s.len());
    s[..end].iter().rposition(|&b| b == c).unwrap_or(NPOS)
}

/// `s.substr(pos, len)`. C++ throws `out_of_range` for `pos > size()`; no caller here reaches that with input
/// v31 accepts, and an empty string is returned instead of aborting the request.
pub(crate) fn substr(s: &[u8], pos: usize, len: usize) -> &[u8] {
    if pos > s.len() {
        return &[];
    }
    &s[pos..pos + len.min(s.len() - pos)]
}

/// `StringUtils::trim`: spaces only.
pub(crate) fn trim(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&c| c != b' ').unwrap_or(s.len());
    let end = s.iter().rposition(|&c| c != b' ').map_or(start, |p| p + 1);
    &s[start..end]
}

/// Bytes back to a `String`. Cuts happen at ASCII delimiters, so input stays valid UTF-8 except where v31 itself
/// cuts a multi-byte character (a length computed as `size - k`); those bytes are replaced.
pub(crate) fn string(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}
