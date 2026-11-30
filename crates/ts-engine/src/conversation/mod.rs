//! v31 conversations (RAG): `ConversationModelManager` (the models, stored as `$CVMP_<id>`), `ConversationManager`
//! (each conversation's messages as documents of the model's history collection, expired after the model's
//! `ttl`) and the model calls (`model.rs`).
//!
//! Deviations from v31:
//! - a conversation is looked up with `conversation_id:=` and the id in backticks; v31 puts the id into the
//!   filter as it came (`conversation_id:<id>`), so a crafted id (`x || model_id:m`) reads other conversations;
//! - a model's validation call runs without holding the models lock.

pub mod model;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use ts_schema::{ApiError, ApiResult};

use crate::IndexOperation;
use crate::collection::{Collection, ImportOptions};
use crate::manager::CollectionManager;
use crate::model_registry::{ModelRegistry, patched};
pub use model::{ConversationModel, Provider, StreamState};

/// `MODEL_KEY_PREFIX`.
pub const MODEL_KEY_PREFIX: &str = "$CVMP";
/// The default `ttl`: a day.
pub const DEFAULT_TTL: u64 = 86_400;

fn bad(m: impl Into<String>) -> ApiError {
    ApiError::new(400, m)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// `sole::uuid4().str()`.
pub fn uuid4() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("OS random source");
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = ts_json::encode::hex(&b);
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// The filter of one conversation's messages: the id as one exact value.
fn conversation_filter(id: &str) -> Option<String> {
    (!id.contains('`')).then(|| format!("conversation_id:=`{id}`"))
}

/// v31 `ConversationManager::truncate_conversation`: messages dropped from the front until `dump(0)` fits.
pub fn truncate_conversation(conversation: Value, limit: usize) -> ApiResult<Value> {
    let Value::Array(mut items) = conversation else { return Err(bad("Conversation history is not an array")) };
    if limit == 0 {
        return Err(bad("Limit must be positive integer"));
    }
    while model::dump0(&Value::Array(items.clone())).len() > limit && !items.is_empty() {
        items.remove(0);
    }
    Ok(Value::Array(items))
}

/// v31 `get_last_n_messages`.
pub fn get_last_n_messages(conversation: &Value, n: usize) -> ApiResult<Value> {
    let Some(items) = conversation.as_array() else { return Err(bad("Conversation history is not an array")) };
    if items.len() < n {
        return Err(bad(format!("Conversation history is less than {n}")));
    }
    Ok(Value::Array(items[items.len() - n..].to_vec()))
}

/// v31 `validate_conversation_store_schema`.
pub fn validate_conversation_store_schema(c: &Collection) -> ApiResult<()> {
    let state = c.state();
    let field = |n: &str| state.search_field(n).cloned();
    for n in ["conversation_id", "role", "message", "timestamp"] {
        if field(n).is_none() {
            return Err(bad(format!("Schema is missing `{n}` field")));
        }
    }
    for n in ["conversation_id", "role", "message"] {
        if field(n).is_some_and(|f| f.type_ != "string") {
            return Err(bad(format!("`{n}` field must be a string")));
        }
    }
    let ts = field("timestamp").expect("checked");
    if ts.type_ != "int32" {
        return Err(bad("`timestamp` field must be an integer"));
    }
    if !ts.sort {
        return Err(bad("`timestamp` field must be a sort field"));
    }
    match field("model_id") {
        None => Err(bad("Schema is missing `model_id` field")),
        Some(f) if f.type_ != "string" => Err(bad("`model_id` field must be a string")),
        _ => Ok(()),
    }
}

/// The conversation models and the conversations (one per collection manager).
pub struct Conversations {
    models: ModelRegistry,
    /// v31 `conversations_mutex`.
    lock: Mutex<()>,
    ttl_offset: AtomicU64,
    quit: AtomicBool,
    wake: (Mutex<()>, Condvar),
}

impl Default for Conversations {
    fn default() -> Self {
        Conversations {
            models: ModelRegistry::new(MODEL_KEY_PREFIX),
            lock: Mutex::new(()),
            ttl_offset: AtomicU64::new(0),
            quit: AtomicBool::new(false),
            wake: (Mutex::new(()), Condvar::new()),
        }
    }
}

impl Conversations {
    pub fn new() -> Self {
        Self::default()
    }

    /// v31 `get_model`.
    pub fn get_model(&self, id: &str) -> ApiResult<Value> {
        self.models.get(id)
    }

    /// `insert_model_for_testing`.
    pub fn insert_model(&self, id: &str, model: Value) {
        self.models.insert(id, model);
    }

    /// v31 `get_all_models`: in the models map's (libstdc++) order.
    pub fn get_all_models(&self) -> Value {
        self.models.all()
    }

    /// v31 `ConversationModel::validate_model`: the shared checks, the history collection's schema, then the
    /// provider's own (with a call to the model).
    pub fn validate_model(&self, mgr: &CollectionManager, cfg: &Value) -> ApiResult<()> {
        if cfg.get("model_name").and_then(Value::as_str).is_none() {
            return Err(bad("Property `model_name` is not provided or not a string."));
        }
        if cfg.get("system_prompt").is_some_and(|p| !p.is_string()) {
            return Err(bad("Property `system_prompt` is not a string."));
        }
        let Some(history) = cfg.get("history_collection").and_then(Value::as_str) else {
            return Err(bad("Property `history_collection` is missing or is not a string."));
        };
        if cfg.get("max_bytes").and_then(Value::as_u64).is_none_or(|n| n == 0) {
            return Err(bad("Property `max_bytes` is not provided or not a positive integer."));
        }
        if cfg.get("input_guardrail_prompt").is_some_and(|p| !p.is_string()) {
            return Err(bad("Property `input_guardrail_prompt` is not a string."));
        }
        match mgr.get(history) {
            None => return Err(bad("Collection not found")),
            Some(c) => validate_conversation_store_schema(&c).map_err(|e| bad(e.message))?,
        }
        if cfg.get("ttl").is_some_and(|t| t.as_u64().is_none()) {
            return Err(bad("Property `ttl` is not a positive integer."));
        }
        let proxy = mgr.proxy();
        ConversationModel { proxy: &proxy }.validate_provider(cfg)
    }

    /// v31 `add_model`: 409 when the id is taken; the id set (a UUID when empty) and `ttl` defaulted; validated;
    /// stored when asked.
    pub fn add_model(
        &self,
        mgr: &CollectionManager,
        model: &mut Value,
        id: &str,
        write_to_disk: bool,
    ) -> ApiResult<()> {
        if self.models.contains(id) {
            return Err(ApiError::new(409, "Model already exists"));
        }
        let id = if id.is_empty() { uuid4() } else { id.to_string() };
        if let Value::Object(o) = model {
            o.insert("id".into(), json!(id));
            o.entry("ttl").or_insert(json!(DEFAULT_TTL));
        }
        self.validate_model(mgr, model)?;
        self.models.add(id, model, write_to_disk)
    }

    /// v31 `delete_model`.
    pub fn delete_model(&self, id: &str) -> ApiResult<Value> {
        self.models.delete(id)
    }

    /// v31 `update_model`: the given properties over the stored ones, validated again; a new `id` moves it.
    pub fn update_model(&self, mgr: &CollectionManager, id: &str, patch: &Value) -> ApiResult<Value> {
        let merged = patched(self.get_model(id)?, patch);
        self.validate_model(mgr, &merged)?;
        self.models.update(id, merged)
    }

    /// v31 `migrate_model`: `cf/` names become `cloudflare/@cf/`, a missing `history_collection` gets the
    /// default one (made when missing), a missing `ttl` the default.
    pub fn migrate_model(mgr: &CollectionManager, model: &mut Value) -> bool {
        let id = model.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        let mut changed = false;
        if let Some(name) = model.get("model_name").and_then(Value::as_str).map(str::to_string)
            && name.split_once('/').is_some_and(|(ns, _)| ns == "cf")
        {
            let bare = name.split_once('/').map_or("", |(_, b)| b);
            model["model_name"] = json!(format!("cloudflare/@cf/{bare}"));
            changed = true;
        }
        if model.get("history_collection").is_none() {
            let name = format!("ts_conversation_history_{id}");
            if mgr.get(&name).is_none() {
                let schema = json!({"name": name, "fields": [
                    {"name": "conversation_id", "type": "string"},
                    {"name": "role", "type": "string", "index": false},
                    {"name": "message", "type": "string", "index": false},
                    {"name": "timestamp", "type": "int32", "sort": true},
                    {"name": "model_id", "type": "string"}]});
                if let Err(e) = mgr.create(schema) {
                    eprintln!("Error while creating default history collection for model {id}: {}", e.message);
                    return false;
                }
            }
            model["history_collection"] = json!(name);
            changed = true;
        }
        if model.get("ttl").is_none() {
            model["ttl"] = json!(DEFAULT_TTL);
            changed = true;
        }
        changed
    }

    /// v31 `ConversationModelManager::init` (after the collections load): the stored models, migrated, each
    /// validated (with its call) as v31 does; one that fails is skipped with a log line.
    pub fn init(&self, mgr: &CollectionManager) -> usize {
        let stored = self.models.open(mgr.store().clone());
        if !stored.is_empty() {
            eprintln!("Found {} conversation model(s).", stored.len());
        }
        let mut loaded = 0;
        for v in stored {
            let Ok(mut m) = serde_json::from_slice::<Value>(&v) else { continue };
            let id = m.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
            let migrated = Self::migrate_model(mgr, &mut m);
            match self.add_model(mgr, &mut m, &id, migrated) {
                Ok(()) => loaded += 1,
                Err(e) => eprintln!("Error while loading conversation model: {id}, error: {}", e.message),
            }
        }
        loaded
    }

    /// v31 `get_history_collection`.
    pub fn history_collection(mgr: &CollectionManager, model: &Value) -> ApiResult<Arc<Collection>> {
        let Some(name) = model.get("history_collection") else {
            return Err(bad("Model is missing `history_collection` field"));
        };
        mgr.get(name.as_str().unwrap_or_default())
            .ok_or_else(|| ApiError::new(404, "Model's history_collection is not found."))
    }

    /// The messages of a conversation in the history collection, `timestamp` ascending (v31 searches 250 at a
    /// time).
    fn search_messages(
        mgr: &CollectionManager,
        c: &Arc<Collection>,
        id: &str,
        page: u64,
        sorted: bool,
    ) -> ApiResult<Value> {
        let Some(filter) = conversation_filter(id) else {
            return Ok(json!({"found": 0, "hits": [], "page": page}));
        };
        let mut params = BTreeMap::from([
            ("collection".to_string(), c.name()),
            ("q".to_string(), "*".to_string()),
            ("filter_by".to_string(), filter),
            ("per_page".to_string(), "250".to_string()),
            ("page".to_string(), page.to_string()),
        ]);
        if sorted {
            params.insert("sort_by".into(), "timestamp:asc".into());
        }
        crate::search::do_search_args(c, &params, mgr)
            .map(|(v, _)| v)
            .map_err(|e| bad(format!("Error while searching conversation store: {}", e.message)))
    }

    /// v31 `check_conversation_exists`.
    pub fn check_conversation_exists(mgr: &CollectionManager, c: &Arc<Collection>, id: &str) -> ApiResult<()> {
        let res = Self::search_messages(mgr, c, id, 1, false)?;
        if res.get("found").and_then(Value::as_u64).unwrap_or(0) == 0 {
            return Err(ApiError::new(404, "Conversation not found"));
        }
        Ok(())
    }

    /// v31 `get_conversation`: the messages as `{role: message}`, each question/answer pair put back in order (they
    /// share a second and v31 swaps every two), the last one's `timestamp` as `last_updated`.
    pub fn get_conversation(&self, mgr: &CollectionManager, id: &str, model: &Value) -> ApiResult<Value> {
        if model.get("history_collection").is_none() {
            return Err(bad("Model does not contain history_collection"));
        }
        let c = Self::history_collection(mgr, model)?;
        let mut res = Self::search_messages(mgr, &c, id, 1, true)?;
        let mut total = res.get("found").and_then(Value::as_u64).unwrap_or(0);
        if total == 0 {
            return Err(ApiError::new(404, "Conversation not found"));
        }
        let message_of = |hit: &Value| {
            let doc = &hit["document"];
            json!({ doc["role"].as_str().unwrap_or_default(): doc["message"].clone() })
        };
        let hits = res["hits"].as_array().cloned().unwrap_or_default();
        let mut conversation: Vec<Value> = hits.iter().map(message_of).collect();
        let mut i = 0;
        while i + 1 < conversation.len() {
            conversation.swap(i, i + 1);
            i += 2;
        }
        let mut last_updated = hits.last().map_or_else(|| json!(0), |h| h["document"]["timestamp"].clone());
        if total > 250 {
            let mut page = res["page"].as_u64().unwrap_or(1);
            while total > 0 {
                page += 1;
                res = Self::search_messages(mgr, &c, id, page, true)?;
                let hits = res["hits"].as_array().cloned().unwrap_or_default();
                if hits.is_empty() {
                    break;
                }
                conversation.extend(hits.iter().map(message_of));
                last_updated = hits.last().map_or_else(|| json!(0), |h| h["document"]["timestamp"].clone());
                total = total.saturating_sub(hits.len() as u64);
            }
        }
        Ok(json!({"conversation": conversation, "id": id, "last_updated": last_updated}))
    }

    /// v31 `add_conversation`: the messages (`{role: message}` each) emplaced into the history collection under
    /// the conversation's id (a new UUID when empty; an id given must exist when `check_if_exists`).
    pub fn add_conversation(
        &self,
        mgr: &CollectionManager,
        conversation: &Value,
        model: &Value,
        id: &str,
        check_if_exists: bool,
    ) -> ApiResult<String> {
        let _g = self.lock.lock().expect("conversations lock");
        let Some(messages) = conversation.as_array() else { return Err(bad("Conversation is not an array")) };
        if model.get("history_collection").is_none() {
            return Err(bad("Model does not contain history_collection"));
        }
        let c = Self::history_collection(mgr, model)?;
        if !id.is_empty() && check_if_exists {
            Self::check_conversation_exists(mgr, &c, id)?;
        }
        let conversation_id = if id.is_empty() { uuid4() } else { id.to_string() };
        let mut lines = Vec::with_capacity(messages.len());
        for m in messages {
            let Some(o) = m.as_object() else { return Err(bad("Message is not an object")) };
            let Some((role, text)) = o.iter().min_by(|a, b| a.0.cmp(b.0)) else { return Err(bad("Message is empty")) };
            if !text.is_string() {
                return Err(bad("Role and message must be strings"));
            }
            let doc = json!({"conversation_id": conversation_id, "message": text, "model_id": model.get("id").cloned().unwrap_or(Value::Null),
                             "role": role, "timestamp": now_secs()});
            lines.push(ts_json::to_string(&doc));
        }
        // In a cluster the history goes through the leader (v31 posts it to the leader's import).
        if let Some(w) = mgr.internal_writes() {
            let path =
                format!("/collections/{}/documents/import?action=emplace", crate::manager::url_encode(&c.name()));
            let (status, res) = w.send("POST", &path, lines.join("\n").as_bytes());
            if status != 200 {
                eprintln!("Error while creating conversation: {res}");
                eprintln!("Status: {status}");
                return Err(bad("Error while creating conversation"));
            }
            return Ok(conversation_id);
        }
        let opts = ImportOptions::new(IndexOperation::parse("emplace"));
        if !lines.is_empty() {
            c.add_many(&mut lines, "", &opts, mgr);
        }
        Ok(conversation_id)
    }

    /// v31 `get_full_conversation`: the conversation so far (none when `id` is empty) with this question and
    /// answer added, `last_updated` now.
    pub fn get_full_conversation(
        &self,
        mgr: &CollectionManager,
        question: &str,
        answer: &str,
        model: &Value,
        id: &str,
    ) -> ApiResult<Value> {
        let q = model::format_message(model, question, false)?;
        let a = model::format_message(model, answer, true)?;
        let mut full = if id.is_empty() {
            json!({"conversation": [q, a]})
        } else {
            let mut f = self.get_conversation(mgr, id, model)?;
            if let Some(arr) = f["conversation"].as_array_mut() {
                arr.push(q);
                arr.push(a);
            }
            if let Value::Object(o) = &mut f {
                o.remove("id");
            }
            f
        };
        full["last_updated"] = json!(now_secs());
        Ok(full)
    }

    /// v31 `delete_conversation`.
    pub fn delete_conversation(&self, mgr: &CollectionManager, id: &str, model_id: &str) -> ApiResult<Value> {
        let _g = self.lock.lock().expect("conversations lock");
        let model = self.get_model(model_id)?;
        let c = Self::history_collection(mgr, &model)?;
        Self::check_conversation_exists(mgr, &c, id)?;
        let filter = conversation_filter(id).unwrap_or_default();
        if let Some(w) = mgr.internal_writes() {
            let path = format!(
                "/collections/{}/documents?filter_by={}",
                crate::manager::url_encode(&c.name()),
                crate::manager::url_encode(&filter)
            );
            let (status, res) = w.send("DELETE", &path, b"");
            if status != 200 {
                eprintln!("Error while deleting conversation: {res}");
                eprintln!("Status: {status}");
                return Err(bad("Error while deleting conversation"));
            }
            return Ok(json!({"id": id}));
        }
        let ids = c.filter_ids(&filter, mgr, true)?;
        c.remove_ids(&ids, mgr)?;
        Ok(json!({"id": id}))
    }

    /// v31 `clear_expired_conversations`: per model, the messages older than its `ttl` deleted.
    pub fn clear_expired_conversations(&self, mgr: &CollectionManager) {
        let _g = self.lock.lock().expect("conversations lock");
        // In a cluster only the leader deletes them, through the log.
        let writes = mgr.internal_writes();
        if writes.as_ref().is_some_and(|w| !w.is_leader()) {
            return;
        }
        let models = self.get_all_models();
        for m in models.as_array().into_iter().flatten() {
            let Some(history) = m.get("history_collection").and_then(Value::as_str) else { continue };
            let ttl = m.get("ttl").and_then(Value::as_u64).unwrap_or(DEFAULT_TTL) as i64;
            let cutoff = now_secs() - ttl + self.ttl_offset.load(Ordering::Relaxed) as i64;
            let model_id = m.get("id").and_then(Value::as_str).unwrap_or_default();
            let filter = format!("timestamp:<{cutoff}&&model_id:=`{}`", model_id.replace('`', ""));
            if let Some(w) = &writes {
                let path = format!(
                    "/collections/{}/documents?filter_by={}",
                    crate::manager::url_encode(history),
                    crate::manager::url_encode(&filter)
                );
                let (status, res) = w.send("DELETE", &path, b"");
                if status != 200 {
                    eprintln!("Error while deleting expired conversations: {res}");
                    eprintln!("Status: {status}");
                }
                continue;
            }
            let Some(c) = mgr.get(history) else {
                eprintln!("Error while deleting expired conversations: Collection not found");
                continue;
            };
            match c.filter_ids(&filter, mgr, true) {
                Ok(ids) => {
                    if let Err(e) = c.remove_ids(&ids, mgr) {
                        eprintln!("Error while deleting expired conversations: {}", e.message);
                    }
                }
                Err(e) => eprintln!("Error while deleting expired conversations: {}", e.message),
            }
        }
    }

    /// `_set_ttl_offset` (tests).
    pub fn set_ttl_offset(&self, offset: u64) {
        self.ttl_offset.store(offset, Ordering::Relaxed);
    }

    /// v31 `ConversationManager::run`: expired conversations cleared every minute until `stop`.
    pub fn run(&self, mgr: &CollectionManager) {
        while !self.quit.load(Ordering::Relaxed) {
            let g = self.wake.0.lock().expect("conversation wake");
            let _ = self.wake.1.wait_timeout(g, Duration::from_secs(60)).expect("conversation wake");
            if self.quit.load(Ordering::Relaxed) {
                return;
            }
            self.clear_expired_conversations(mgr);
        }
    }

    pub fn stop(&self) {
        self.quit.store(true, Ordering::Relaxed);
        self.wake.1.notify_all();
    }
}

/// v31 `Collection::preprocess_result_docs_for_conversation`: the hits' documents without their `float[]` fields.
pub fn result_docs_for_conversation(c: &Collection, hits: &Value) -> Vec<Value> {
    let Some(hits) = hits.as_array() else { return Vec::new() };
    let vector_fields: Vec<String> =
        c.state().search_fields.iter().filter(|f| f.type_ == "float[]").map(|f| f.name.clone()).collect();
    hits.iter()
        .filter_map(|h| h.get("document").filter(|_| h.is_object()).cloned())
        .map(|mut d| {
            if let Value::Object(o) = &mut d {
                for f in &vector_fields {
                    o.remove(f);
                }
            }
            d
        })
        .collect()
}

/// v31 `preprocess_union_hits_for_conversation`: a hit without a `collection` as it is; the others grouped by
/// collection (libstdc++ hash order) and each group's vector fields removed.
pub fn union_docs_for_conversation(mgr: &crate::CollectionManager, hits: &Value) -> Vec<Value> {
    let Some(hits) = hits.as_array() else { return Vec::new() };
    let mut out = Vec::new();
    let mut by_collection: crate::cxx_unordered::CxxUnorderedMap<Vec<Value>> =
        crate::cxx_unordered::CxxUnorderedMap::new();
    for h in hits {
        let Some(doc) = h.get("document").filter(|_| h.is_object()) else { continue };
        match h.get("collection").and_then(Value::as_str) {
            None => out.push(doc.clone()),
            Some(c) => {
                if let Some(v) = by_collection.get_mut(c) {
                    v.push(h.clone());
                } else {
                    by_collection.insert(c.to_string(), vec![h.clone()]);
                }
            }
        }
    }
    for (name, group) in by_collection.iter() {
        if let Some(c) = mgr.get(name) {
            out.extend(result_docs_for_conversation(&c, &Value::Array(group.clone())));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncation_and_last_messages() {
        let conv = json!([{"user": "aaaa"}, {"assistant": "bbbb"}, {"user": "cc"}]);
        // `dump(0)` of all three is 65 bytes, of the last two 45.
        let t = truncate_conversation(conv.clone(), 50).expect("truncated");
        assert_eq!(t, json!([{"assistant": "bbbb"}, {"user": "cc"}]));
        assert_eq!(truncate_conversation(conv.clone(), 0).expect_err("zero").message, "Limit must be positive integer");
        assert_eq!(get_last_n_messages(&conv, 2).expect("two"), json!([{"assistant": "bbbb"}, {"user": "cc"}]));
        assert_eq!(get_last_n_messages(&conv, 4).expect_err("four").message, "Conversation history is less than 4");
    }

    #[test]
    fn crafted_ids_stay_one_value() {
        assert_eq!(conversation_filter("x || model_id:0").as_deref(), Some("conversation_id:=`x || model_id:0`"));
        assert_eq!(conversation_filter("a`b"), None);
    }
}
