//! Personalization models (v31 `PersonalizationModelManager`, src/personalization_model_manager.cpp, and the
//! files of `PersonalizationModel`, src/personalization_model.cpp): each model is a JSON kept under
//! `$PER_<id>` and a directory `per_<id>` of the models directory holding the uploaded archive's files and a
//! `metadata.json`.
//!
//! A restart loads the models from their directories, as the rc25 binary does (the v31 checkout's `init` calls
//! `add_model` without the archive, whose extraction would fail).
//!
//! Deviations:
//! - a model whose files fail to load or validate leaves no directory behind (v31 leaves the extracted files);
//! - deleting a model whose directory is already gone removes the model (v31 answers 404 "Model directory not
//!   found" for ever);
//! - `GET /personalization/models` lists the models sorted by id (v31: hash order).

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use ts_embed::archive;
use ts_embed::personalization::{self as model, PersonalizationModel};
use ts_schema::{ApiError, ApiResult};
use ts_store::Store;

pub const PREFIX: &str = "$PER";

pub fn key(id: &str) -> String {
    format!("{PREFIX}_{id}")
}

#[derive(Default)]
struct Inner {
    models: BTreeMap<String, Value>,
    embedders: BTreeMap<String, Arc<PersonalizationModel>>,
}

pub struct PersonalizationModels {
    store: Option<Arc<Store>>,
    inner: RwLock<Inner>,
}

/// v31 `PersonalizationModel::get_model_subdir`: `<models dir>/per_<id>`, created when missing.
pub fn model_subdir(models_dir: &Path, id: &str) -> PathBuf {
    let dir = models_dir.join(format!("per_{id}"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn bad(m: impl Into<String>) -> ApiError {
    ApiError::bad_request(m)
}

/// The model's directory and the archive's files in it, with the metadata written (v31 `create_model`).
fn create_files(dir: &Path, model_json: &Value, data: &[u8]) -> ApiResult<()> {
    archive::extract(data, dir).map_err(|_| ApiError::new(500, "Failed to extract the archive."))?;
    for f in [model::RECOMMENDATION_MODEL, model::USER_MODEL, model::ITEM_MODEL] {
        if !dir.join(f).exists() {
            return Err(bad("Missing the required model files in archive"));
        }
    }
    if !dir.join(model::VOCAB).exists() {
        return Err(bad("Missing the required vocab.txt file in archive"));
    }
    if !dir.join(model::PROMPTS).exists() {
        return Err(bad("Missing the required prompts.json file in archive"));
    }
    write_metadata(dir, model_json)
}

fn write_metadata(dir: &Path, model_json: &Value) -> ApiResult<()> {
    let text = serde_json::to_string_pretty(model_json).unwrap_or_default();
    std::fs::write(dir.join(model::METADATA), text).map_err(|_| ApiError::new(500, "Failed to write metadata file"))
}

/// v31 `PersonalizationModel::create_model` (static): the archive extracted into the model's directory.
pub fn create_model(models_dir: &Path, id: &str, model_json: &Value, data: &[u8]) -> ApiResult<Value> {
    create_files(&model_subdir(models_dir, id), model_json, data)?;
    Ok(model_json.clone())
}

/// The model's sessions loaded and checked (v31 `PersonalizationModel(id)` + `validate_model_io`).
fn load_checked(dir: &Path) -> ApiResult<Arc<PersonalizationModel>> {
    let m = PersonalizationModel::load(dir)
        .map_err(|e| ApiError::new(500, format!("Error creating model embedder: {e:#}")))?;
    m.validate_io().map_err(bad)?;
    Ok(Arc::new(m))
}

/// v31 `PersonalizationModel::update_model` (static): with an archive, the directory's files replaced by
/// it and the model checked; the metadata rewritten.
pub fn update_model(
    models_dir: &Path,
    id: &str,
    model_json: &Value,
    data: &[u8],
) -> ApiResult<(Value, Option<Arc<PersonalizationModel>>)> {
    let dir = model_subdir(models_dir, id);
    let mut out = model_json.clone();
    let mut loaded = None;
    if !data.is_empty() {
        if !archive::verify(data) {
            return Err(bad("Invalid model archive format"));
        }
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if entry.file_name() != model::METADATA {
                let p = entry.path();
                let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            }
        }
        archive::extract(data, &dir).map_err(|_| ApiError::new(500, "Failed to extract the archive."))?;
        let m = PersonalizationModel::load(&dir)
            .ok()
            .filter(|m| m.validate_io().is_ok())
            .ok_or_else(|| bad("Model validation failed. There is a problem with ONNX model"))?;
        out["num_dim"] = json!(m.num_dim());
        loaded = Some(Arc::new(m));
    }
    write_metadata(&dir, &out)?;
    Ok((out, loaded))
}

/// v31 `PersonalizationModel::delete_model` (static): the model's directory removed.
pub fn delete_model(models_dir: &Path, id: &str) -> ApiResult<()> {
    let dir = models_dir.join(format!("per_{id}"));
    if !dir.exists() {
        return Ok(());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| ApiError::new(500, format!("Failed to delete model directory: {e}")))
}

impl PersonalizationModels {
    pub fn new(store: Option<Arc<Store>>) -> Self {
        Self { store, inner: RwLock::new(Inner::default()) }
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Inner> {
        self.inner.read().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Inner> {
        self.inner.write().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// v31 `PersonalizationModelManager::init`: every stored model, with its sessions loaded from its
    /// directory. A model whose files do not load is left out, as v31 leaves out one it cannot add.
    pub fn load(&self, models_dir: Option<&Path>) {
        let Some(store) = &self.store else { return };
        let mut inner = self.write();
        for kv in store.scan_prefix(format!("{PREFIX}_")) {
            let Ok((_, v)) = kv else { continue };
            let Ok(model_json) = serde_json::from_slice::<Value>(&v) else {
                eprintln!("Error parsing personalization model JSON");
                continue;
            };
            let Some(id) = model_json.get("id").and_then(Value::as_str).map(str::to_string) else { continue };
            let Some(dir) = models_dir.map(|d| d.join(format!("per_{id}"))) else { continue };
            match load_checked(&dir) {
                Ok(m) => {
                    inner.embedders.insert(id.clone(), m);
                    inner.models.insert(id, model_json);
                }
                Err(e) => eprintln!("Error while loading personalization model: {id}, error: {}", e.message),
            }
        }
    }

    /// v31 `get_model`.
    pub fn get_model(&self, id: &str) -> ApiResult<Value> {
        self.read().models.get(id).cloned().ok_or_else(|| ApiError::not_found("Model not found"))
    }

    /// v31 `get_all_models`.
    pub fn get_all_models(&self) -> Value {
        Value::Array(self.read().models.values().cloned().collect())
    }

    /// v31 `get_model_embedder`.
    pub fn embedder(&self, id: &str) -> Option<Arc<PersonalizationModel>> {
        let inner = self.read();
        inner.models.get(id)?;
        inner.embedders.get(id).cloned()
    }

    /// v31 `add_model`: the id (a new UUID when empty), the model checked, the archive extracted, the sessions
    /// loaded (`num_dim` from them), then the model kept (and stored with `write_to_disk`).
    pub fn add_model(
        &self,
        models_dir: Option<&Path>,
        model_json: &mut Value,
        id: &str,
        write_to_disk: bool,
        data: &[u8],
    ) -> ApiResult<Value> {
        let mut inner = self.write();
        if inner.models.contains_key(id) {
            return Err(ApiError::new(409, "Model id already exists"));
        }
        // rc25 (not in the v31 checkout): the id names the model's directory (`per_<id>`), so it cannot hold a `/`.
        if id.contains('/') {
            return Err(bad("Parameter `id` must not contain a `/`."));
        }
        let models_dir = models_dir.ok_or_else(|| ApiError::new(500, "No models directory."))?;
        let id = if id.is_empty() { crate::conversation::uuid4() } else { id.to_string() };
        if !model_json.is_object() {
            *model_json = Value::Object(Map::new());
        }
        model_json["id"] = json!(id);
        model::validate_model(model_json).map_err(bad)?;
        let dir = model_subdir(models_dir, &id);
        model_json["model_path"] = json!(dir.to_string_lossy());
        let loaded = create_files(&dir, model_json, data).and_then(|()| load_checked(&dir));
        let m = match loaded {
            Ok(m) => m,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(e);
            }
        };
        model_json["num_dim"] = json!(m.num_dim());
        if write_to_disk && let Some(store) = &self.store {
            let text = serde_json::to_string(model_json).unwrap_or_default();
            if store.insert(key(&id), text.as_bytes()).is_err() {
                return Err(ApiError::new(500, "Error while inserting model into the store"));
            }
        }
        inner.embedders.insert(id.clone(), m);
        inner.models.insert(id, model_json.clone());
        Ok(model_json.clone())
    }

    /// v31 `update_model`: the given keys over the model, checked; with an archive, the files replaced and the
    /// sessions reloaded.
    pub fn update_model(&self, models_dir: Option<&Path>, id: &str, patch: &Value, data: &[u8]) -> ApiResult<Value> {
        let mut inner = self.write();
        let mut copy = inner.models.get(id).cloned().ok_or_else(|| ApiError::not_found("Model not found"))?;
        for (k, v) in patch.as_object().into_iter().flatten() {
            copy[k] = v.clone();
        }
        model::validate_model(&copy).map_err(bad)?;
        let models_dir = models_dir.ok_or_else(|| ApiError::new(500, "No models directory."))?;
        let (copy, loaded) = update_model(models_dir, id, &copy, data)?;
        if let Some(m) = loaded {
            inner.embedders.insert(id.to_string(), m);
        }
        if let Some(store) = &self.store {
            let text = serde_json::to_string(&copy).unwrap_or_default();
            if store.insert(key(id), text.as_bytes()).is_err() {
                return Err(ApiError::new(500, "Error while inserting model into the store"));
            }
        }
        inner.models.insert(id.to_string(), copy.clone());
        Ok(copy)
    }

    /// v31 `delete_model`.
    pub fn delete_model(&self, models_dir: Option<&Path>, id: &str) -> ApiResult<Value> {
        let mut inner = self.write();
        let model_json = inner.models.get(id).cloned().ok_or_else(|| ApiError::not_found("Model not found"))?;
        inner.embedders.remove(id);
        if let Some(d) = models_dir {
            delete_model(d, id)?;
        }
        if let Some(store) = &self.store
            && store.remove(key(id)).is_err()
        {
            return Err(ApiError::new(500, "Error while deleting model from the store"));
        }
        inner.models.remove(id);
        Ok(model_json)
    }

    /// v31 `validate_personalization_model`: a field's `model_config`; the model's dimensions.
    pub fn validate_config(&self, config: &Value) -> ApiResult<usize> {
        if config.get("personalization_type").and_then(Value::as_str) != Some("recommendation") {
            return Err(bad("Invalid personalization model type"));
        }
        if config.get("model_name").and_then(Value::as_str) != Some("ts/tyrec-1") {
            return Err(bad("Invalid model name"));
        }
        let Some(id) = config.get("personalization_model_id").and_then(Value::as_str) else {
            return Err(bad("personalization_model_id must be a string"));
        };
        let Some(kind) = config.get("personalization_embedding_type").and_then(Value::as_str) else {
            return Err(bad("personalization_embedding_type must be a string"));
        };
        if kind != "user" && kind != "item" {
            return Err(bad("Invalid personalization_embedding_type"));
        }
        let m = self.get_model(id).map_err(|_| bad("Invalid model id"))?;
        Ok(m.get("num_dim").and_then(Value::as_u64).unwrap_or(0) as usize)
    }

    /// v31 `dispose`.
    pub fn dispose(&self) {
        let mut inner = self.write();
        inner.models.clear();
        inner.embedders.clear();
    }
}

/// The features a personalization field embeds (v31 `batch_embed_fields`, index.cpp:8431): for each
/// `embed.from` field present in the document, `"<mapping>: <value>"` (a string array's strings joined with
/// `", "`).
pub fn features(field: &ts_schema::Field, fields: &[ts_schema::Field], doc: &Map<String, Value>) -> Vec<String> {
    let from = field.embed["from"].as_array().cloned().unwrap_or_default();
    let mapping = field.embed["mapping"].as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    for (i, name) in from.iter().filter_map(Value::as_str).enumerate() {
        let Some(v) = doc.get(name) else { continue };
        let Some(f) = fields.iter().find(|f| f.name == name) else { continue };
        let map = mapping.get(i).and_then(Value::as_str).unwrap_or("");
        match (f.type_.as_str(), v) {
            (ts_schema::types::STRING, Value::String(s)) => out.push(format!("{map}: {s}")),
            (ts_schema::types::STRING_ARRAY, Value::Array(a)) => {
                let joined: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
                out.push(format!("{map}: {}", joined.join(", ")));
            }
            _ => {}
        }
    }
    out
}

/// Whether the search asks for a recommendation (v31 collection.cpp:2798: any personalization parameter).
pub fn requested(a: &ts_query::params::SearchArgs) -> bool {
    !a.personalization_user_id.is_empty()
        || !a.personalization_model_id.is_empty()
        || !a.personalization_type.is_empty()
        || !a.personalization_user_field.is_empty()
        || !a.personalization_item_field.is_empty()
        || a.personalization_n_events > 0
}

/// v31 `Collection::parse_and_validate_personalization_query` (collection.cpp:9454): the user's last events
/// through the recommendation model give the vector the search runs with on the item field, and the
/// documents of those events are filtered out (`id:!=[…]`, ANDed to `filter_by`). Returns the vector and
/// the filter.
///
/// Deviation: an event document whose user vector has not the model's dimensions is "Document referenced in
/// event does not contain a valid vector field." (v31 hands the model a tensor that does not match its shape).
pub fn recommendation_query(
    coll: &crate::collection::Collection,
    state: &crate::collection::SchemaState,
    a: &ts_query::params::SearchArgs,
    peers: &dyn crate::references::Peers,
) -> ApiResult<(Vec<f32>, String)> {
    if !(a.raw_query == "*" || a.raw_query.is_empty()) {
        return Err(bad("Personalization is not allowed when query is used. It should be only `*` or empty."));
    }
    if a.personalization_model_id.is_empty() {
        return Err(bad("Personalization model ID is required when recommendation is done."));
    }
    if a.personalization_type.is_empty() {
        return Err(bad("Personalization type is required when recommendation is done."));
    }
    if a.personalization_user_field.is_empty() {
        return Err(bad("Personalization user field is required when recommendation is done."));
    }
    if a.personalization_item_field.is_empty() {
        return Err(bad("Personalization item field is required when recommendation is done."));
    }
    if a.personalization_n_events == 0 {
        return Err(bad("Personalization n_events must be greater than 0 when recommendation is done."));
    }
    if a.personalization_type != "recommendation" {
        return Err(bad("Personalization type must be only `recommendation`."));
    }
    if a.personalization_event_name.is_empty() {
        return Err(bad("Personalization event name is required when recommendation is done."));
    }
    let model_json = peers.personalization_model(&a.personalization_model_id).map_err(|e| bad(e.message))?;
    let events = peers
        .user_events(&a.personalization_user_id, &a.personalization_event_name, a.personalization_n_events)
        .map_err(|e| bad(e.message))?;
    let events = events.get("events").and_then(Value::as_array).cloned().unwrap_or_default();
    if events.is_empty() {
        return Err(bad("No events found for the user."));
    }
    let mut doc_ids = Vec::with_capacity(events.len());
    for e in &events {
        if e.get("doc_ids").is_some() {
            return Err(bad("Try using an event only with doc_id instead of doc_ids"));
        }
        doc_ids.push(match e.get("doc_id") {
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        });
    }
    let num_dim = model_json.get("num_dim").and_then(Value::as_u64).unwrap_or(0) as usize;
    let invalid = || bad("Document referenced in event does not contain a valid vector field.");
    let mut user_embeddings: Vec<Vec<f32>> = Vec::new();
    for id in &doc_ids {
        let Ok(Some(seq_id)) = coll.doc_id_to_seq_id(id) else { continue };
        let doc =
            coll.search_document(state, seq_id).ok_or_else(|| bad("Document id referenced in event is not found."))?;
        let arr = doc.get(&a.personalization_user_field).and_then(Value::as_array).ok_or_else(invalid)?;
        let v: Vec<f32> =
            arr.iter().map(|x| x.as_f64().map(|f| f as f32).ok_or_else(invalid)).collect::<ApiResult<_>>()?;
        if v.len() != num_dim {
            return Err(invalid());
        }
        user_embeddings.push(v);
    }
    let mut mask = vec![1i64; user_embeddings.len()];
    while user_embeddings.len() < a.personalization_n_events {
        user_embeddings.push(vec![0.0; num_dim]);
        mask.push(0);
    }
    let model = peers
        .personalization_embedder(&a.personalization_model_id)
        .ok_or_else(|| bad("Not able to load personalization model."))?;
    let values =
        model.embed_recommendations(&user_embeddings, &mask).map_err(|e| bad(model::onnx_error(e).to_string()))?;
    let excluded = format!("id:!=[{}]", doc_ids.join(","));
    let filter = if a.filter_query.is_empty() { excluded } else { format!("{} && {excluded}", a.filter_query) };
    Ok((values, filter))
}
