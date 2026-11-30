//! The `/keys` endpoints (src/core_api.cpp:2356-2555): the response body, or the error v31 answers.
//!
//! v31 runs `POST`, `PATCH` and `DELETE` through its write path, which turns any exception in the handler
//! into 400 `Bad request.` (src/batched_indexer.cpp:321): a non-numeric id, a non-boolean `autodelete`, a
//! `PATCH` body that is a non-empty array or a scalar, and a `value_prefix` that is not valid UTF-8 (when
//! the key's first 4 bytes split a character, `dump()` throws). A `GET` that throws gets no answer at all
//! in v31 (the thread pool swallows the exception); here it gets the same 400.

use crate::key::{ApiKey, FAR_FUTURE_TIMESTAMP, parse_json};
use crate::manager::AuthManager;
use serde_json::{Map, Value, json};
use ts_schema::{ApiError, ApiResult};

fn bad_request() -> ApiError {
    ApiError::bad_request("Bad request.")
}

fn bad_json() -> ApiError {
    ApiError::bad_request("Bad JSON.")
}

/// The id path parameter as v31 reads it: `(uint32_t) std::stoul(id)`. Leading C spaces and a sign are
/// accepted, trailing garbage is ignored, a negative number wraps, and the result is truncated to 32 bits;
/// no digits or more than 64 bits is an exception.
pub fn parse_key_id(id: &str) -> ApiResult<u32> {
    let b = id.as_bytes();
    let b = &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())];
    let mut i = b.iter().take_while(|c| matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')).count();
    let negative = match b.get(i) {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return Err(bad_request());
    }
    let mut n: u64 = 0;
    for &c in &b[i..i + digits] {
        n = n.checked_mul(10).and_then(|n| n.checked_add(u64::from(c - b'0'))).ok_or_else(bad_request)?;
    }
    Ok(if negative { n.wrapping_neg() } else { n } as u32)
}

fn listing(key: &ApiKey) -> ApiResult<Value> {
    key.to_listing_json().ok_or_else(bad_request)
}

/// `GET /keys`: `{"keys": [...]}`, each with `value_prefix` instead of `value`.
pub fn get_keys(am: &AuthManager) -> ApiResult<Value> {
    let keys = am.list_keys()?.iter().map(listing).collect::<ApiResult<Vec<_>>>()?;
    Ok(json!({ "keys": keys }))
}

/// `GET /keys/:id`.
pub fn get_key(am: &AuthManager, id: &str) -> ApiResult<Value> {
    listing(&am.get_key(parse_key_id(id)?)?)
}

/// `POST /keys` (answered with 201): the new key with its full value. `generated_value` is used when the
/// body has no `value`; v31 makes it before the request is replicated (`StringUtils::randstring(32)`,
/// src/http_server.cpp:622), see [`generate_key_value`].
pub fn post_create_key(am: &AuthManager, body: &[u8], generated_value: &str) -> ApiResult<Value> {
    let req = parse_json(body).map_err(|_| bad_json())?;
    ApiKey::validate(&req)?;
    // Validation passed, so this is an object with the mandatory fields of the right types.
    let o = req.as_object().expect("validated key is an object");
    let key = key_from_validated(o, o.get("value").and_then(Value::as_str).unwrap_or(generated_value))?;
    Ok(am.create_key(key)?.to_json())
}

/// `DELETE /keys/:id`: `{"id": id}`.
pub fn del_key(am: &AuthManager, id: &str) -> ApiResult<Value> {
    let removed = am.remove_key(parse_key_id(id)?)?;
    Ok(json!({ "id": removed.id }))
}

/// `PATCH /keys/:id`: the request's fields over the stored key, validated as a whole; `"joins": null` drops
/// the join policy, and `value` and `id` cannot change (a string `value` is accepted and ignored).
pub fn patch_key(am: &AuthManager, id: &str, body: &[u8]) -> ApiResult<Value> {
    let key_id = parse_key_id(id)?;
    let mut req = parse_json(body).map_err(|_| bad_json())?;
    let existing = am.get_key(key_id)?;

    let remove_joins = req.get("joins").is_some_and(Value::is_null);
    if remove_joins && let Some(o) = req.as_object_mut() {
        o.remove("joins");
    }
    let Value::Object(mut merged) = existing.to_json() else { unreachable!() };
    if remove_joins {
        merged.remove("joins");
    }
    match req {
        Value::Object(o) => merged.extend(o),
        // Iterating `null` or `[]` visits nothing; anything else throws on `it.key()`.
        Value::Null => {}
        Value::Array(a) if a.is_empty() => {}
        _ => return Err(bad_request()),
    }
    let merged = Value::Object(merged);
    ApiKey::validate(&merged)?;
    let mut key = key_from_validated(merged.as_object().expect("object"), &existing.value)?;
    key.id = existing.id;
    listing(&am.update_key(key_id, key)?)
}

/// The key a validated body describes, with v31's defaults for `expires_at` and `autodelete`. `autodelete`
/// is not validated, so a non-boolean one throws in `get<bool>()`.
fn key_from_validated(o: &Map<String, Value>, value: &str) -> ApiResult<ApiKey> {
    let strings = |k: &str| -> Vec<String> {
        o[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
    };
    let autodelete = match o.get("autodelete") {
        None => false,
        Some(v) => v.as_bool().ok_or_else(bad_request)?,
    };
    Ok(ApiKey {
        id: 0,
        value: value.to_string(),
        description: o["description"].as_str().unwrap_or_default().to_string(),
        actions: strings("actions"),
        collections: strings("collections"),
        expires_at: o.get("expires_at").and_then(Value::as_u64).unwrap_or(FAR_FUTURE_TIMESTAMP),
        autodelete,
        joins: o.get("joins").cloned().unwrap_or(Value::Null),
    })
}

/// `StringUtils::randstring(32)`: 32 characters from `[0-9a-zA-Z]`, uniformly.
pub fn generate_key_value() -> String {
    const CHARS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut out = String::with_capacity(crate::key::GENERATED_KEY_LEN);
    let mut buf = [0u8; 64];
    while out.len() < crate::key::GENERATED_KEY_LEN {
        getrandom::fill(&mut buf).expect("OS random source");
        // 248 = 4 * 62: rejecting the rest keeps every character equally likely.
        for &b in buf.iter().filter(|&&b| b < 248) {
            if out.len() == crate::key::GENERATED_KEY_LEN {
                break;
            }
            out.push(CHARS[usize::from(b % 62)] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_ids_like_stoul() {
        let ok = |s: &str| parse_key_id(s).unwrap();
        assert_eq!(ok("0"), 0);
        assert_eq!(ok("12"), 12);
        assert_eq!(ok("1abc"), 1);
        assert_eq!(ok(" \t1"), 1);
        assert_eq!(ok("+3"), 3);
        assert_eq!(ok("-1"), u32::MAX);
        assert_eq!(ok("-0"), 0);
        assert_eq!(ok("4294967297"), 1);
        assert_eq!(ok("18446744073709551615"), u32::MAX);
        assert_eq!(ok("0x10"), 0);
        assert_eq!(ok("7\0junk"), 7);
        for bad in ["", "abc", " ", "-", "+-1", "18446744073709551616", "99999999999999999999", "\x005"] {
            assert_eq!(parse_key_id(bad), Err(bad_request()), "{bad:?}");
        }
    }

    #[test]
    fn generated_values() {
        let a = generate_key_value();
        assert_eq!(a.len(), 32);
        assert!(a.bytes().all(|c| c.is_ascii_alphanumeric()));
        assert_ne!(a, generate_key_value());
    }
}
