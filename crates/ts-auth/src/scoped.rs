//! Scoped search keys: `base64(base64(HMAC-SHA256(parent value, params)) + parent prefix + params)`, with
//! v31's own base64 (include/string_utils.h:240) and `StringUtils::hmac` (src/string_utils.cpp:56).

use crate::key::{HMAC_BASE64_LEN, PREFIX_LEN};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `StringUtils::base64_encode`: standard alphabet, `=` padded.
pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let (mut val, mut valb) = (0u32, -6i32);
    for &c in input {
        val = (val << 8) | u32::from(c);
        valb += 8;
        while valb >= 0 {
            out.push(ALPHABET[((val >> valb) & 0x3F) as usize] as char);
            valb -= 6;
        }
    }
    if valb > -6 {
        out.push(ALPHABET[(((val << 8) >> (valb + 8)) & 0x3F) as usize] as char);
    }
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

/// `StringUtils::base64_decode`: lenient. Decoding stops at the first byte outside the alphabet (`=`, a
/// space, anything), and leftover bits are dropped, so a truncated or unpadded key still decodes.
pub fn base64_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let (mut val, mut valb) = (0u32, -8i32);
    for &c in input {
        let Some(t) = ALPHABET.iter().position(|&a| a == c) else { break };
        val = (val << 6) | t as u32;
        valb += 6;
        if valb >= 0 {
            out.push(((val >> valb) & 0xFF) as u8);
            valb -= 8;
        }
    }
    out
}

/// `StringUtils::hmac`: base64 of the HMAC-SHA256 digest, 44 characters.
pub fn hmac_sha256_base64(key: &[u8], msg: &[u8]) -> String {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC takes keys of any length");
    mac.update(msg);
    base64_encode(&mac.finalize().into_bytes())
}

/// A scoped key's decoded parts: `<DIGEST><PARENT_KEY_PREFIX><PARAMS>` (src/auth_manager.cpp:384).
pub(crate) struct ScopedPayload {
    pub digest: Vec<u8>,
    pub prefix: Vec<u8>,
    pub params: Vec<u8>,
}

pub(crate) fn split_scoped_key(key: &str) -> Option<ScopedPayload> {
    let mut payload = base64_decode(key.as_bytes());
    if payload.len() < HMAC_BASE64_LEN + PREFIX_LEN {
        return None;
    }
    let params = payload.split_off(HMAC_BASE64_LEN + PREFIX_LEN);
    let prefix = payload.split_off(HMAC_BASE64_LEN);
    Some(ScopedPayload { digest: payload, prefix, params })
}

/// Builds a scoped search key the way the official clients do (`generateScopedSearchKey`): `params` is the
/// JSON text to embed, signed with the parent key's value.
pub fn generate_scoped_search_key(parent_value: &str, params: &str) -> String {
    let digest = hmac_sha256_base64(parent_value.as_bytes(), params.as_bytes());
    let prefix = parent_value.as_bytes().get(..PREFIX_LEN).unwrap_or(parent_value.as_bytes());
    let mut raw = digest.into_bytes();
    raw.extend_from_slice(prefix);
    raw.extend_from_slice(params.as_bytes());
    base64_encode(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip_and_leniency() {
        for s in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar", &[0xFF, 0x00, 0x80]] {
            assert_eq!(base64_decode(base64_encode(s).as_bytes()), s);
        }
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        // Stops at the first byte outside the alphabet.
        assert_eq!(base64_decode(b"Zm9v YmFy"), b"foo");
        assert_eq!(base64_decode(b"Zm8"), b"fo");
        assert_eq!(base64_decode(b"Z"), b"");
    }

    #[test]
    fn hmac_matches_rfc4231_case_2() {
        // HMAC-SHA256("Jefe", "what do ya want for nothing?") = 5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843
        let raw = base64_decode(hmac_sha256_base64(b"Jefe", b"what do ya want for nothing?").as_bytes());
        let hex = ts_json::encode::hex(&raw);
        assert_eq!(hex, "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        assert_eq!(hmac_sha256_base64(b"k", b"m").len(), HMAC_BASE64_LEN);
    }
}
