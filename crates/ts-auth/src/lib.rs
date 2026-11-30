//! API keys and request authorization, a port of v31's `AuthManager` (src/auth_manager.cpp,
//! include/auth_manager.h), the `/keys` handlers (src/core_api.cpp:2356-2555), `handle_authentication`
//! (src/core_api.cpp:93) and the route actions (`route_path::_get_action`, src/http_data.cpp:3).
//!
//! Storage, as v31 (a v31 data dir loads as is):
//! - `$KN`: next key id, 4-byte big-endian, bumped with the `UInt64AddOperator` merge;
//! - `$KP_<id>`: the key's JSON (`ApiKey::to_json`, nlohmann's sorted compact dump), value in clear.
//!
//! Scoped search keys are `base64(base64(HMAC-SHA256(parent value, params)) + parent prefix + params)`;
//! authorization returns their params, which `ts_query::params::apply_embedded_params` merges into the
//! search parameters.

pub mod acl;
pub mod handlers;
mod key;
mod manager;
mod request;
mod route;
mod scoped;

pub use key::{ApiKey, FAR_FUTURE_TIMESTAMP, GENERATED_KEY_LEN, HMAC_BASE64_LEN, PREFIX_LEN};
pub use manager::{API_KEY_NEXT_ID_KEY, API_KEYS_PREFIX, AuthManager, CollectionKey, Presets, api_key_store_key};
pub use request::{AuthOutcome, AuthRequest, collections_for_auth};
pub use route::route_action;
pub use scoped::{base64_decode, base64_encode, generate_scoped_search_key, hmac_sha256_base64};

/// The header (and query parameter, and multi-search field) carrying the key.
pub const AUTH_HEADER: &str = "x-typesense-api-key";
/// Embedded parameters with the collection a search was authorized for and the parent key's join policy.
pub use ts_query::params::{AUTH_JOIN_POLICY_PARAM, AUTH_RESOLVED_COLLECTION_PARAM};
pub const DOCUMENTS_SEARCH_ACTION: &str = "documents:search";
pub const DOCUMENTS_GET_ACTION: &str = "documents:get";
pub const DOCUMENTS_EXPORT_ACTION: &str = "documents:export";

/// v31 `StringUtils::hash_sha256`: the SHA-256 of `s`, lowercase hex.
pub fn hash_sha256(s: &str) -> String {
    use sha2::Digest;
    ts_json::encode::hex(&sha2::Sha256::digest(s.as_bytes()))
}
