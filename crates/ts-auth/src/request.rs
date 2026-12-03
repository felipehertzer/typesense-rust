//! Authorizing one HTTP request: v31 `handle_authentication` and `get_collections_for_auth`
//! (src/core_api.cpp:93, :184) with `CollectionManager::auth_key_matches` (src/collection_manager.cpp:855).

use crate::key::keys_match;
use crate::key::{PREFIX_LEN, parse_json};
use crate::manager::{AuthManager, CollectionKey, Presets};
use crate::route::route_action;
use crate::{AUTH_HEADER, AUTH_RESOLVED_COLLECTION_PARAM};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// What the HTTP layer knows when it authorizes a request.
pub struct AuthRequest<'a> {
    /// The matched route's method and path template, e.g. `GET` and `["collections", ":collection"]`.
    pub method: &'a str,
    pub route: &'a [&'a str],
    /// Query parameters plus path parameters (`collection`, `id`, ...).
    pub params: &'a BTreeMap<String, String>,
    pub body: &'a [u8],
    /// The `x-typesense-api-key` header, else the query parameter of that name, else empty.
    pub api_key: &'a str,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AuthOutcome {
    /// False: v31 answers 401 `{"message": "Forbidden - a valid `x-typesense-api-key` header must be sent."}`.
    pub authenticated: bool,
    /// One per search (one for a non-multi-search request), carrying the authorized collection
    /// (`__typesense_authorized_collection`) and a scoped key's parameters; see `apply_embedded_params`.
    pub embedded_params: Vec<Map<String, Value>>,
    /// The key prefixes for the access log, comma-separated.
    pub api_key_prefix: String,
}

impl AuthManager {
    /// `handle_authentication`: `GET /health` needs no key; `GET /health_with_rusage` takes the bootstrap or
    /// the rusage key; every other route needs a key that allows its action on each collection it touches.
    pub fn handle_authentication(&self, req: &AuthRequest, presets: &dyn Presets) -> AuthOutcome {
        let mut out = AuthOutcome::default();
        if req.method == "GET" && req.route == ["health"] {
            out.authenticated = true;
            return out;
        }
        if req.method == "GET" && req.route == ["health_with_rusage"] {
            out.authenticated = !req.api_key.is_empty()
                && (keys_match(req.api_key.as_bytes(), self.bootstrap_auth_key().as_bytes())
                    || keys_match(req.api_key.as_bytes(), self.health_rusage_api_key().as_bytes()));
            if out.authenticated {
                let b = req.api_key.as_bytes();
                out.api_key_prefix = String::from_utf8_lossy(b.get(..PREFIX_LEN).unwrap_or(b)).into_owned();
            }
            return out;
        }

        let collections = collections_for_auth(req, presets);

        let mut prefixes: Vec<String> = Vec::new();
        for c in &collections {
            let p = self.api_key_prefix(&c.api_key);
            if !p.is_empty() && !prefixes.contains(&p) {
                prefixes.push(p);
            }
        }
        let req_prefix = self.api_key_prefix(req.api_key);
        if prefixes.is_empty() && !req_prefix.is_empty() {
            prefixes.push(req_prefix);
        }
        out.api_key_prefix = prefixes.join(",");

        let action = route_action(req.method, req.route);
        // A single document upserted (`POST …/documents?action=upsert`) is a `documents:upsert` as much as a
        // `documents:create` (v31 asked for the latter only, so an upsert-only key got 401: typesense#3128).
        let single_upsert = req.method == "POST"
            && req.route == ["collections", ":collection", "documents"]
            && req.params.get("action").is_some_and(|a| a == "upsert");
        let embedded = if keys_match(req.api_key.as_bytes(), self.bootstrap_auth_key().as_bytes()) {
            Some(vec![Map::new(); collections.len()])
        } else {
            single_upsert
                .then(|| self.authenticate("documents:upsert", &collections, presets))
                .flatten()
                .or_else(|| self.authenticate(&action, &collections, presets))
        };
        let Some(mut embedded) = embedded else {
            out.embedded_params = vec![Map::new(); collections.len()];
            return out;
        };
        // The collection auth resolved stays the search target, whatever the request merges later.
        for (params, c) in embedded.iter_mut().zip(&collections) {
            params.entry(AUTH_RESOLVED_COLLECTION_PARAM).or_insert_with(|| c.collection.clone().into());
        }
        out.authenticated = true;
        out.embedded_params = embedded;
        out
    }
}

/// `get_collections_for_auth`: the `(collection, key)` pairs a request needs. A multi search has one per
/// search (the search's `collection`, else the top-level `collection` parameter, else its preset's; the
/// search's own `x-typesense-api-key`, else the request's), and reads its searches from the `preset`
/// parameter's preset instead of the body when one is given. Collection creation names its collection in
/// the body. A request with none gets `("", key)`.
pub fn collections_for_auth(req: &AuthRequest, presets: &dyn Presets) -> Vec<CollectionKey> {
    let mut collections = Vec::new();
    if req.method == "POST" && req.route == ["multi_search"] {
        let req_obj = match req.params.get("preset") {
            Some(name) => presets.preset(name).cloned(),
            None => parse_json(req.body).ok(),
        };
        let searches = req_obj.as_ref().and_then(|o| o.get("searches")).and_then(Value::as_array);
        for el in searches.into_iter().flatten() {
            let Some(el) = el.as_object() else {
                collections.push(CollectionKey::new("", req.api_key));
                continue;
            };
            let coll_name = if let Some(Value::String(c)) = el.get("collection") {
                c.clone()
            } else if let Some(c) = req.params.get("collection") {
                c.clone()
            } else {
                el.get("preset")
                    .and_then(Value::as_str)
                    .and_then(|name| presets.preset(name))
                    .and_then(|p| p.get("collection"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string()
            };
            let access_key = el.get(AUTH_HEADER).and_then(Value::as_str).unwrap_or(req.api_key);
            collections.push(CollectionKey::new(coll_name, access_key));
        }
    } else if req.method == "POST" && req.route == ["collections"] {
        if let Ok(obj) = parse_json(req.body)
            && let Some(Value::String(name)) = obj.get("name")
        {
            collections.push(CollectionKey::new(name.clone(), req.api_key));
        }
    } else if let Some(c) = req.params.get("collection") {
        collections.push(CollectionKey::new(c.clone(), req.api_key));
    }
    if collections.is_empty() {
        collections.push(CollectionKey::new("", req.api_key));
    }
    collections
}
