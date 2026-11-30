//! What happens to the params map before `init`: scoped-key params, presets (`CollectionManager::do_search`,
//! src/collection_manager.cpp:3277) and, for `POST /multi_search`, merging each search object into the URL params
//! (`multi_search_validate_and_add_params`, src/core_api_utils.cpp:120) with the `limit_multi_searches` check
//! (`post_multi_search`, src/core_api.cpp:988-1027).
//!
//! The order in `do_search` is: [`apply_embedded_params`], [`apply_preset`],
//! [`enforce_scoped_filter_for_curated_hits`], then the stopword set (404 "Could not find the stopword set named
//! `x`.") and collection (404 "Collection not found") lookups, then `init`.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use ts_schema::{ApiError, ApiResult};

use super::num::{is_uint32_t, stoul};
use crate::filter::tokenize::tokenize_filter_query;

/// `AuthManager::AUTH_RESOLVED_COLLECTION_PARAM` (include/auth_manager.h:149).
pub const AUTH_RESOLVED_COLLECTION_PARAM: &str = "__typesense_authorized_collection";
/// `AuthManager::AUTH_JOIN_POLICY_PARAM` (include/auth_manager.h:150).
pub const AUTH_JOIN_POLICY_PARAM: &str = "__typesense_join_policy";
pub const LIMIT_MULTI_SEARCHES: &str = "limit_multi_searches";
/// src/core_api.cpp:1010.
pub const DEFAULT_LIMIT_MULTI_SEARCHES: usize = 50;

pub type Params = BTreeMap<String, String>;

/// How v31 turns a JSON value from a request body, preset or scoped key into a param string
/// (`AuthManager::add_item_to_params`, src/auth_manager.cpp:538):
/// - strings as they are, booleans as `true`/`false`;
/// - integers in decimal; one above `i64::MAX` is read as `int64_t` and wraps negative;
/// - other numbers are narrowed to `float` and printed with `std::to_string` (`%f`): `0.5` → `"0.500000"`,
///   `1e2` → `"100.000000"`, `1e-7` → `"0.000000"`, beyond the float range `"inf"`;
/// - `null`, arrays and objects are refused.
pub fn param_value_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(i.to_string())
            } else if let Some(u) = n.as_u64() {
                Some((u as i64).to_string())
            } else {
                n.as_f64().map(|f| format!("{:.6}", f64::from(f as f32)))
            }
        }
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// `AuthManager::add_item_to_params`: a missing key is added; an existing `filter_by` becomes
/// `(existing) && (new)` (either side dropped when empty) provided the existing one tokenizes and ends its own
/// parenthesis, so an open backtick cannot swallow what is appended; any other existing key is replaced only with
/// `overwrite`. False when the value cannot be a param or the existing filter fails that check.
pub fn add_item_to_params(params: &mut Params, key: &str, value: &Value, overwrite: bool) -> bool {
    let Some(value) = param_value_string(value) else {
        return false;
    };
    match params.get_mut(key) {
        None => {
            params.insert(key.to_string(), value);
        }
        Some(existing) if key == "filter_by" => {
            let terminated = tokenize_filter_query(&format!("({existing})"))
                .is_ok_and(|tokens| tokens.last().is_some_and(|t| t == ")"));
            if !terminated {
                return false;
            }
            match (existing.is_empty(), value.is_empty()) {
                (false, false) => *existing = format!("({existing}) && ({value})"),
                (true, false) => *existing = format!("({value})"),
                (false, true) => *existing = format!("({existing})"),
                (true, true) => {}
            }
        }
        Some(existing) if overwrite => *existing = value,
        Some(_) => {}
    }
    true
}

/// `nlohmann::json` objects are `std::map`s: v31 walks keys in byte order, which decides which bad key is
/// reported first.
fn sorted(obj: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut items: Vec<_> = obj.iter().collect();
    items.sort_by(|a, b| a.0.cmp(b.0));
    items
}

/// `apply_embedded_params` (src/collection_manager.cpp:2229): a scoped API key's params override the request's,
/// except `filter_by`, which is ANDed after it. The collection the key was resolved for is pinned.
pub fn apply_embedded_params(embedded: &Map<String, Value>, params: &mut Params) -> ApiResult<()> {
    for (key, value) in sorted(embedded) {
        if key == "expires_at" || key == AUTH_RESOLVED_COLLECTION_PARAM || key == AUTH_JOIN_POLICY_PARAM {
            continue;
        }
        if !add_item_to_params(params, key, value, true) {
            return Err(ApiError::bad_request("Error applying search parameters inside Scoped Search API key"));
        }
    }
    if let Some(Value::String(collection)) = embedded.get(AUTH_RESOLVED_COLLECTION_PARAM) {
        params.insert("collection".to_string(), collection.clone());
    }
    Ok(())
}

/// `apply_preset` (src/collection_manager.cpp:3226). `lookup` is `CollectionManager::get_preset`; an unknown
/// preset, or a multi-search one (with `searches`), is ignored. Preset values fill only missing params, except
/// `filter_by`, which is ANDed after the request's.
pub fn apply_preset(params: &mut Params, lookup: impl FnOnce(&str) -> Option<Value>) -> ApiResult<()> {
    apply_preset_into(params, lookup, None)
}

/// `apply_preset` with v31's `applied_params` (collection_manager.cpp:3226): the preset's parameters that took
/// effect (those the request did not set, and `filter_by`, which is ANDed), for the join-policy check.
pub fn apply_preset_into(
    params: &mut Params,
    lookup: impl FnOnce(&str) -> Option<Value>,
    mut applied: Option<&mut Params>,
) -> ApiResult<()> {
    let Some(preset) = params.get("preset").and_then(|name| lookup(name)) else {
        return Ok(());
    };
    if preset.get("searches").is_some() {
        return Ok(());
    }
    let Value::Object(preset) = &preset else {
        return Err(ApiError::bad_request("Search preset is not an object."));
    };
    for (key, value) in sorted(preset) {
        let took = !params.contains_key(key.as_str()) || key == "filter_by";
        if !add_item_to_params(params, key, value, false) {
            return Err(ApiError::bad_request("One or more search parameters are malformed."));
        }
        if took
            && let Some(a) = applied.as_deref_mut()
            && !add_item_to_params(a, key, value, false)
        {
            return Err(ApiError::bad_request("One or more search parameters are malformed."));
        }
    }
    Ok(())
}

/// `enforce_scoped_filter_for_curated_hits` (src/collection_manager.cpp:3218): a scoped key's filter also
/// filters curated hits.
pub fn enforce_scoped_filter_for_curated_hits(embedded: &Map<String, Value>, params: &mut Params) {
    if embedded.contains_key("filter_by") {
        params.insert("filter_curated_hits".to_string(), "true".to_string());
    }
}

/// `CollectionManager::remove_internal_fields` (src/collection_manager.cpp:4562): drops `_`-prefixed params.
/// v31 declares it but nothing calls it, so `_original_nl_query` from a client reaches `init`.
pub fn remove_internal_fields(params: &mut Params) {
    params.retain(|k, _| !k.starts_with('_'));
}

/// `remove_global_params` (src/collection_manager.cpp:3442): the pagination params a union search takes once,
/// removed from each member search.
pub fn remove_global_params(params: &mut Params) {
    for key in ["page", "per_page", "offset", "limit", "limit_hits"] {
        params.remove(key);
    }
}

/// The checks `post_multi_search` makes on the parsed body before any search (src/core_api.cpp:988-1027):
/// `searches` must be an array, no longer than `limit_multi_searches` (default 50; a scoped key's integer wins
/// over the URL's). Returns the searches.
///
/// v31 reads the URL value with `std::stoi` after `is_uint32_t`, which throws above `i32::MAX` and the request
/// never gets an answer; here such a value is used as the limit.
pub fn check_multi_search_request<'a>(
    url_params: &Params,
    first_embedded: &Map<String, Value>,
    req_json: &'a Value,
) -> ApiResult<&'a Vec<Value>> {
    let Some(Value::Array(searches)) = req_json.get("searches") else {
        return Err(ApiError::bad_request("Missing `searches` array."));
    };
    let mut limit = DEFAULT_LIMIT_MULTI_SEARCHES;
    if let Some(v) = url_params.get(LIMIT_MULTI_SEARCHES).filter(|v| is_uint32_t(v)) {
        limit = stoul(v).map_or(DEFAULT_LIMIT_MULTI_SEARCHES, |v| v as usize);
    }
    if let Some(Value::Number(n)) = first_embedded.get(LIMIT_MULTI_SEARCHES) {
        // `get<size_t>()` on an integer: a negative one wraps.
        if let Some(i) = n.as_i64() {
            limit = i as usize;
        } else if let Some(u) = n.as_u64() {
            limit = u as usize;
        }
    }
    if searches.len() > limit {
        return Err(ApiError::bad_request(format!(
            "Number of multi searches exceeds `{LIMIT_MULTI_SEARCHES}` parameter."
        )));
    }
    Ok(searches)
}

/// `multi_search_validate_and_add_params` (src/core_api_utils.cpp:120): the params one search of a multi_search
/// runs with. Starts from the URL params; a body value fills a missing key, the URL wins otherwise, except
/// `collection` (the body's wins) and `filter_by` (`(url) && (body)`). `cache_ttl` in the body is ignored;
/// `conversation*` keys are refused in the body and removed from the result. `is_conversation` is the URL's
/// `conversation == "true"`. Errors fail the whole request with 400.
pub fn merge_multi_search_params(url_params: &Params, search: &Value, is_conversation: bool) -> ApiResult<Params> {
    let Value::Object(search) = search else {
        return Err(ApiError::bad_request("The value of `searches` must be an array of objects."));
    };
    let mut params = url_params.clone();
    for (key, value) in sorted(search) {
        match key.as_str() {
            "cache_ttl" => continue,
            "q" if is_conversation => {
                return Err(ApiError::bad_request(
                    "`q` parameter cannot be used in POST body if `conversation` is enabled. Please set `q` as a \
                     query parameter in the request, instead of inside the POST body",
                ));
            }
            "conversation_model_id" if is_conversation => {
                return Err(ApiError::bad_request(
                    "`conversation_model_id` cannot be used in POST body. Please set `conversation_model_id` as a \
                     query parameter in the request, instead of inside the POST body",
                ));
            }
            "conversation_id" if is_conversation => {
                return Err(ApiError::bad_request(
                    "`conversation_id` cannot be used in POST body. Please set `conversation_id` as a query \
                     parameter in the request, instead of inside the POST body",
                ));
            }
            "conversation" => {
                return Err(ApiError::bad_request(
                    "`conversation` cannot be used in POST body. Please set `conversation` as a query parameter in \
                     the request, instead of inside the POST body",
                ));
            }
            _ => {}
        }
        if !add_item_to_params(&mut params, key, value, key == "collection") {
            return Err(ApiError::bad_request("One or more search parameters are malformed."));
        }
    }
    for key in ["conversation", "conversation_id", "conversation_model_id"] {
        params.remove(key);
    }
    Ok(params)
}
