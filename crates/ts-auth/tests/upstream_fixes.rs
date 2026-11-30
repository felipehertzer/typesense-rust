//! Bugs that typesense pull requests fix after v31 (or still open), fixed here too.

mod common;

use common::{FUTURE_TS, TempStore, key};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use ts_auth::AuthRequest;

/// typesense#3128: `POST …/documents?action=upsert` takes a key of `documents:upsert` (and still `documents:create`
/// or `*`); without `action=upsert` it stays a create, and other routes are not opened by it.
#[test]
fn a_single_document_upsert_takes_an_upsert_key() {
    let s = TempStore::new();
    let am = s.auth("bootstrap-key");
    for p in ["upsert", "create", "*", "import"] {
        am.create_key(key(&format!("key-{p}"), "document key", &[&format!("documents:{p}")], &["books"], FUTURE_TS))
            .expect("key");
    }
    am.create_key(key("expired-key", "expired", &["documents:upsert"], &["books"], 1)).expect("key");
    let presets: HashMap<String, Value> = HashMap::new();
    let documents = ["collections", ":collection", "documents"];
    let import = ["collections", ":collection", "documents", "import"];
    let auth = |k: &str, route: &[&str], action: Option<&str>, collection: &str| -> bool {
        let mut params: BTreeMap<String, String> = [("collection".to_string(), collection.to_string())].into();
        if let Some(a) = action {
            params.insert("action".into(), a.into());
        }
        am.handle_authentication(
            &AuthRequest { method: "POST", route, params: &params, body: b"{}", api_key: k },
            &presets,
        )
        .authenticated
    };
    assert!(auth("key-upsert", &documents, Some("upsert"), "books"));
    assert!(auth("key-create", &documents, Some("upsert"), "books"));
    assert!(auth("key-*", &documents, Some("upsert"), "books"));
    assert!(!auth("key-import", &documents, Some("upsert"), "books"));
    assert!(!auth("key-upsert", &documents, None, "books"));
    assert!(!auth("key-upsert", &documents, Some("create"), "books"));
    assert!(!auth("key-upsert", &documents, Some("upsert"), "other"));
    assert!(!auth("expired-key", &documents, Some("upsert"), "books"));
    assert!(!auth("key-upsert", &import, Some("upsert"), "books"));
}
