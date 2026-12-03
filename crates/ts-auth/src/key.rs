//! One API key: v31 `api_key_t` (include/auth_manager.h:16), its stored JSON and its validation
//! (`api_key_t::validate`, src/auth_manager.cpp:460).

use serde_json::{Map, Value};
use ts_schema::{ApiError, ApiResult};

/// Bytes of the key value shown as `value_prefix`, and the parent prefix inside a scoped key.
pub const PREFIX_LEN: usize = 4;
/// `expires_at` of a key created without one: year 4020.
pub const FAR_FUTURE_TIMESTAMP: u64 = 64723363199;
/// Length of a generated key value.
pub const GENERATED_KEY_LEN: usize = 32;
/// Length of the base64 HMAC-SHA256 digest at the start of a decoded scoped key.
pub const HMAC_BASE64_LEN: usize = 44;

/// A stored API key.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiKey {
    pub id: u32,
    pub value: String,
    pub description: String,
    pub actions: Vec<String>,
    pub collections: Vec<String>,
    pub expires_at: u64,
    pub autodelete: bool,
    /// `null` leaves joins unrestricted; an object (even `{}`) is an explicit join policy.
    pub joins: Value,
}

impl ApiKey {
    pub fn new(
        value: impl Into<String>,
        description: impl Into<String>,
        actions: Vec<String>,
        collections: Vec<String>,
        expires_at: u64,
    ) -> Self {
        Self {
            id: 0,
            value: value.into(),
            description: description.into(),
            actions,
            collections,
            expires_at,
            autodelete: false,
            joins: Value::Null,
        }
    }

    /// `api_key_t::to_json`: what is stored under `$KP_<id>` and answered on create; `joins` only when set.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), self.id.into());
        m.insert("value".into(), self.value.clone().into());
        m.insert("description".into(), self.description.clone().into());
        m.insert("actions".into(), self.actions.clone().into());
        m.insert("collections".into(), self.collections.clone().into());
        m.insert("expires_at".into(), self.expires_at.into());
        m.insert("autodelete".into(), self.autodelete.into());
        if !self.joins.is_null() {
            m.insert("joins".into(), self.joins.clone());
        }
        Value::Object(m)
    }

    /// The listing form (`get_keys`, `get_key`, `patch_key` in src/core_api.cpp): `value` replaced by
    /// `value_prefix`, its first [`PREFIX_LEN`] bytes. `None` when those bytes split a UTF-8 character:
    /// v31's `dump()` then throws on the invalid UTF-8 (see `handlers`).
    pub fn to_listing_json(&self) -> Option<Value> {
        let prefix = self.value.as_bytes().get(..PREFIX_LEN).unwrap_or(self.value.as_bytes());
        let prefix = std::str::from_utf8(prefix).ok()?;
        let Value::Object(mut m) = self.to_json() else { unreachable!() };
        m.remove("value");
        m.insert("value_prefix".into(), prefix.into());
        Some(Value::Object(m))
    }

    /// `api_key_t::load`: a key from its stored JSON. v31 throws (and does not answer) on a stored key of
    /// the wrong shape; that is reported here with the message of an unparsable one.
    pub fn load(json: &[u8]) -> ApiResult<ApiKey> {
        let bad = || ApiError::new(500, "Error while parsing JSON string.");
        let obj: Value = parse_json(json).map_err(|_| bad())?;
        let str_list = |v: Option<&Value>| -> Option<Vec<String>> {
            v?.as_array()?.iter().map(|s| s.as_str().map(str::to_string)).collect()
        };
        let o = obj.as_object().ok_or_else(bad)?;
        Ok(ApiKey {
            id: o.get("id").and_then(json_to_u32).ok_or_else(bad)?,
            value: o.get("value").and_then(Value::as_str).ok_or_else(bad)?.to_string(),
            description: o.get("description").and_then(Value::as_str).ok_or_else(bad)?.to_string(),
            actions: str_list(o.get("actions")).ok_or_else(bad)?,
            collections: str_list(o.get("collections")).ok_or_else(bad)?,
            expires_at: match o.get("expires_at") {
                Some(v) => json_to_u64(v).ok_or_else(bad)?,
                None => FAR_FUTURE_TIMESTAMP,
            },
            autodelete: match o.get("autodelete") {
                Some(v) => v.as_bool().ok_or_else(bad)?,
                None => false,
            },
            joins: o.get("joins").cloned().unwrap_or(Value::Null),
        })
    }

    /// `api_key_t::validate`: checks a create body, or a patch merged onto the stored key.
    pub fn validate(key_obj: &Value) -> ApiResult<()> {
        let bad = |m: &str| Err(ApiError::bad_request(m));
        let get = |k: &str| key_obj.as_object().and_then(|o| o.get(k));
        for key in ["description", "actions", "collections"] {
            if get(key).is_none() {
                return bad(&format!("Could not find a `{key}` key."));
            }
        }
        if get("value").is_some_and(|v| !v.is_string()) {
            return bad("Key value must be a string.");
        }
        if get("description").is_some_and(|v| !v.is_string()) {
            return bad("Key description must be a string.");
        }
        const ACTIONS: &str = "Wrong format for `actions`. It should be an array of string.";
        const COLLECTIONS: &str = "Wrong format for `collections`. It should be an array of string.";
        let non_empty_array = |v: Option<&Value>| v.and_then(Value::as_array).is_some_and(|a| !a.is_empty());
        if !non_empty_array(get("actions")) {
            return bad(ACTIONS);
        }
        if !non_empty_array(get("collections")) {
            return bad(COLLECTIONS);
        }
        let all_strings =
            |v: Option<&Value>| v.and_then(Value::as_array).is_some_and(|a| a.iter().all(Value::is_string));
        if !all_strings(get("actions")) {
            return bad(ACTIONS);
        }
        if !all_strings(get("collections")) {
            return bad(COLLECTIONS);
        }
        if let Some(v) = get("expires_at")
            && !is_non_negative_int64(v)
        {
            return bad("Wrong format for `expires_at`. It should be an unsigned integer.");
        }
        if let Some(joins) = get("joins") {
            let Some(joins) = joins.as_object() else {
                return bad("Wrong format for `joins`. It should be an object.");
            };
            // nlohmann objects iterate in key order, which decides the first error reported.
            for (coll, policy) in sorted(joins) {
                let Some(policy) = policy.as_object().filter(|_| !coll.is_empty()) else {
                    return bad("Each `joins` entry must have a non-empty collection name and an object value.");
                };
                for (prop, fields) in sorted(policy) {
                    if prop != "allowed_fields" && prop != "denied_fields" {
                        return bad(&format!("Unknown `joins` property `{prop}`."));
                    }
                    if !fields.as_array().is_some_and(|a| a.iter().all(Value::is_string)) {
                        return bad(&format!("`joins.{coll}.{prop}` must be an array of strings."));
                    }
                }
            }
        }
        Ok(())
    }
}

/// An object's entries in nlohmann's (`std::map`) order.
fn sorted(m: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut v: Vec<_> = m.iter().collect();
    v.sort_unstable_by(|a, b| a.0.cmp(b.0));
    v
}

/// nlohmann `is_number_integer() && get<int64_t>() >= 0`: an unsigned above `i64::MAX` reads as negative.
pub(crate) fn is_non_negative_int64(v: &Value) -> bool {
    v.as_i64().is_some_and(|n| n >= 0)
}

fn json_to_u64(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_i64().map(|n| n as u64))
}

fn json_to_u32(v: &Value) -> Option<u32> {
    json_to_u64(v).map(|n| n as u32)
}

/// `nlohmann::json::parse`.
/// Whether a presented key (or a scoped key's signature) equals the expected one, compared in a time that does not
/// depend on where they differ: a caller timing the answers learns nothing about the key byte by byte. v31 compares
/// with `==`, which stops at the first different byte.
pub(crate) fn keys_match(presented: &[u8], expected: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    presented.len() == expected.len() && bool::from(presented.ct_eq(expected))
}

pub(crate) fn parse_json(bytes: &[u8]) -> Result<Value, String> {
    ts_json::nl::parse(bytes)
}

#[cfg(test)]
mod tests {
    use super::keys_match;

    #[test]
    fn keys_match_only_the_same_bytes() {
        assert!(keys_match(b"abcd1234", b"abcd1234"));
        assert!(!keys_match(b"abcd1234", b"abcd1235"), "the last byte differs");
        assert!(!keys_match(b"xbcd1234", b"abcd1234"), "the first byte differs");
        assert!(!keys_match(b"abcd123", b"abcd1234"), "a prefix is not the key");
        assert!(!keys_match(b"", b"abcd1234"));
        assert!(keys_match(b"", b""), "callers refuse an empty key before comparing");
    }
}
