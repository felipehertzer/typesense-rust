//! The embedding models (v31 `EmbedderManager`, src/embedder_manager.cpp): local models loaded once from
//! `<data-dir>/models/` (public `ts/` models downloaded there when missing) and the remote ones
//! (`crate::remote_embed`), kept by their model key; and the text a document is embedded from (v31
//! `Index::batch_embed_fields`, src/index.cpp:8400).
//!
//! Deviation: a model whose last field is gone leaves memory whether local or remote (v31's
//! `delete_text_embedder(model_name)` never finds a remote model, kept under its key).

use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use ts_embed::{TextEmbedder, models};
use ts_schema::{ApiError, ApiResult, Field, types};

use crate::http_proxy::Proxy;
use crate::remote_embed::{self, EmbedFailure, Embedding, RemoteEmbedder, RemoteOpts};

#[derive(Default)]
pub struct Embedders {
    models_dir: RwLock<Option<PathBuf>>,
    loaded: Mutex<HashMap<String, Arc<TextEmbedder>>>,
    /// The remote models by model key (v31 `RemoteEmbedder::get_model_key`).
    remote: Mutex<HashMap<String, Arc<RemoteEmbedder>>>,
}

/// An embedding model of a field (v31 `TextEmbedder`, local or remote).
#[derive(Clone)]
pub enum Embedder {
    Local(Arc<TextEmbedder>),
    Remote(Arc<RemoteEmbedder>, Arc<Proxy>),
}

impl Embedder {
    pub fn is_remote(&self) -> bool {
        matches!(self, Embedder::Remote(..))
    }

    pub fn num_dim(&self) -> usize {
        match self {
            Embedder::Local(e) => e.num_dim(),
            Embedder::Remote(e, _) => e.num_dim(),
        }
    }

    /// v31 `TextEmbedder::embed_query`: a local model's failure is `{"error": "Could not embed the query: …"}`.
    pub fn embed_query(&self, text: &str, timeout_ms: u64, num_tries: u64) -> Embedding {
        match self {
            Embedder::Local(e) => e.embed_query(text).map_err(|err| EmbedFailure {
                status: 400,
                error: serde_json::json!({ "error": format!("Could not embed the query: {err:#}") }),
            }),
            Embedder::Remote(e, proxy) => e.embed_query(proxy, text, timeout_ms, num_tries),
        }
    }

    /// v31 `TextEmbedder::embed_documents`: a local model's failure is `{"error": <message>}`.
    pub fn embed_documents(&self, texts: &[String], opts: RemoteOpts) -> Vec<Embedding> {
        match self {
            Embedder::Local(e) => e
                .embed_documents(texts)
                .into_iter()
                .map(|r| {
                    r.map_err(|err| EmbedFailure {
                        status: err.code,
                        error: serde_json::json!({ "error": err.message }),
                    })
                })
                .collect(),
            Embedder::Remote(e, proxy) => e.embed_documents(proxy, texts, opts),
        }
    }
}

impl Embedder {
    /// v31 `EmbedderManager::get_image_embedder` + `CLIPImageEmbedder::embed_documents`: None when the model has
    /// no image embedder (a remote model, or a local one without `image_embedder` in its config).
    pub fn embed_images(&self, images: &[String]) -> Option<Vec<Embedding>> {
        let Embedder::Local(e) = self else { return None };
        let images_embedder = e.image_embedder()?;
        Some(
            images_embedder
                .embed_documents(images)
                .into_iter()
                .map(|r| {
                    r.map_err(|err| EmbedFailure {
                        status: err.code,
                        error: serde_json::json!({ "error": err.message }),
                    })
                })
                .collect(),
        )
    }
}

impl Embedders {
    pub fn new(models_dir: PathBuf) -> Self {
        let e = Self::default();
        e.set_model_dir(models_dir);
        e
    }

    /// v31 `EmbedderManager::set_model_dir`: where models are kept, created when missing. Models already
    /// loaded stay loaded.
    pub fn set_model_dir(&self, dir: PathBuf) {
        let _ = std::fs::create_dir_all(&dir);
        *self.models_dir.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(dir);
    }

    /// v31 `delete_text_embedder`: the model leaves memory (it loads again when a field needs it); every
    /// remote embedder of the model too.
    pub fn unload(&self, model_name: &str) {
        if let Ok(mut loaded) = self.loaded.lock() {
            loaded.remove(model_name);
        }
        if let Ok(mut remote) = self.remote.lock() {
            let prefix = format!("{model_name}:");
            remote.retain(|k, _| !k.starts_with(&prefix));
        }
    }

    /// The keys of the models in memory (v31 `_get_text_embedders`): local models by name, remote ones by key.
    pub fn loaded_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.loaded.lock().map_or_default(|l| l.keys().cloned().collect());
        v.extend(self.remote.lock().map_or_default(|r| r.keys().cloned().collect::<Vec<_>>()));
        v.sort();
        v
    }

    /// v31 `EmbedderManager::validate_and_init_model`: the model's number of dimensions (a remote model is
    /// called once to learn them; `num_dim` > 0 asks it for that many).
    pub fn init_model(&self, model_config: &Value, num_dim: usize, proxy: &Proxy) -> ApiResult<usize> {
        let name = model_config.get("model_name").and_then(Value::as_str).unwrap_or("");
        if !models::is_remote(name) {
            return Ok(self.get(name)?.num_dim());
        }
        let has_custom_dims = num_dim > 0;
        let dims = remote_embed::validate(proxy, model_config, num_dim, has_custom_dims)?;
        let key = remote_embed::model_key(model_config, dims);
        let mut remote = self.remote.lock().map_err(|_| ApiError::new(500, "Embedder registry lock poisoned."))?;
        if let std::collections::hash_map::Entry::Vacant(slot) = remote.entry(key) {
            slot.insert(Arc::new(RemoteEmbedder::new(model_config, dims, has_custom_dims)?));
        }
        Ok(dims)
    }

    /// v31 `init_remote_model_without_validation`: a remote model of a stored field, with its dimensions (sent
    /// to it when `custom_dims`).
    pub fn init_remote_without_validation(
        &self,
        model_config: &Value,
        num_dim: usize,
        custom_dims: bool,
    ) -> ApiResult<()> {
        let key = remote_embed::model_key(model_config, num_dim);
        let mut remote = self.remote.lock().map_err(|_| ApiError::new(500, "Embedder registry lock poisoned."))?;
        if let std::collections::hash_map::Entry::Vacant(slot) = remote.entry(key) {
            let e = RemoteEmbedder::new(model_config, num_dim, custom_dims)
                .map_err(|e| ApiError::new(400, format!("Error initializing remote model: {}", e.message)))?;
            slot.insert(Arc::new(e));
        }
        Ok(())
    }

    /// v31 `EmbedderManager::get_text_embedder(model_config, num_dims)`: a remote model by its key (404 "Text
    /// embedder was not found." when not initialized), a local one by name (loaded when needed).
    pub fn text_embedder(&self, model_config: &Value, num_dim: usize, proxy: &Arc<Proxy>) -> ApiResult<Embedder> {
        let name = model_config.get("model_name").and_then(Value::as_str).unwrap_or("");
        if !models::is_remote(name) {
            return self.get(name).map(Embedder::Local);
        }
        let key = remote_embed::model_key(model_config, num_dim);
        let remote = self.remote.lock().map_err(|_| ApiError::new(500, "Embedder registry lock poisoned."))?;
        remote
            .get(&key)
            .map(|e| Embedder::Remote(e.clone(), proxy.clone()))
            .ok_or_else(|| ApiError::new(404, "Text embedder was not found."))
    }

    /// v31 `update_remote_model_apikey`: the embedder keeps working with the new key, kept under its new key.
    pub fn update_remote_api_key(&self, model_config: &Value, api_key: &str, num_dim: usize) -> ApiResult<()> {
        let key = remote_embed::model_key(model_config, num_dim);
        let mut remote = self.remote.lock().map_err(|_| ApiError::new(500, "Embedder registry lock poisoned."))?;
        let Some(e) = remote.remove(&key) else {
            let name = model_config.get("model_name").and_then(Value::as_str).unwrap_or("");
            return Err(if self.loaded.lock().is_ok_and(|l| l.contains_key(name)) {
                ApiError::new(400, "Text embedder is not valid.")
            } else {
                ApiError::new(404, "Text embedder was not found.")
            });
        };
        e.update_api_key(model_config, api_key);
        let mut updated = model_config.clone();
        updated["api_key"] = serde_json::json!(api_key);
        remote.insert(remote_embed::model_key(&updated, num_dim), e);
        Ok(())
    }

    /// The models directory, once set.
    pub fn models_dir(&self) -> Option<PathBuf> {
        self.models_dir.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// The local embedder of `model_name`, loading it once (v31 `validate_and_init_local_model`).
    pub fn get(&self, model_name: &str) -> ApiResult<Arc<TextEmbedder>> {
        let mut loaded = self.loaded.lock().map_err(|_| ApiError::new(500, "Embedder registry lock poisoned."))?;
        if let Some(e) = loaded.get(model_name) {
            return Ok(e.clone());
        }
        let models_dir = self.models_dir.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let models_dir = models_dir.ok_or_else(|| ApiError::not_found("Model not found"))?;
        let dir = models::prepare(&models_dir, model_name).map_err(|e| ApiError::new(e.code, e.message))?;
        let e =
            Arc::new(TextEmbedder::load(&dir).map_err(|err| ApiError::bad_request(format!("Invalid model: {err:#}")))?);
        loaded.insert(model_name.to_string(), e.clone());
        Ok(e)
    }
}

/// v31 `EmbedderManager::get_indexing_prefix` / `get_query_prefix`: a public model's prefix comes from its
/// `config.json`, any other model's from the field's `model_config`; a space follows a non-empty prefix.
pub fn prefix(model_config: &Value, embedder: &Embedder, query: bool) -> String {
    let model_name = model_config.get("model_name").and_then(Value::as_str).unwrap_or("");
    let key = if query { "query_prefix" } else { "indexing_prefix" };
    let mut p = if let (true, Embedder::Local(embedder)) = (models::is_public(model_name), embedder) {
        if query { embedder.query_prefix.clone() } else { embedder.indexing_prefix.clone() }
    } else {
        model_config.get(key).and_then(Value::as_str).unwrap_or("").to_string()
    };
    if !p.is_empty() {
        p.push(' ');
    }
    p
}

/// v31 `batch_embed_fields`: the indexing prefix, then every `embed.from` value of `doc` followed by a
/// space (strings, and each string of a string array). None when the document has none of them.
pub fn embed_text(field: &Field, fields: &[Field], doc: &Map<String, Value>, prefix: &str) -> Option<String> {
    let mut text = prefix.to_string();
    for from in field.embed["from"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let Some(f) = fields.iter().find(|f| f.name == from) else { continue };
        match (f.type_.as_str(), doc.get(from)) {
            (types::STRING, Some(Value::String(s))) => {
                text.push_str(s);
                text.push(' ');
            }
            (types::STRING_ARRAY, Some(Value::Array(a))) => {
                for s in a.iter().filter_map(Value::as_str) {
                    text.push_str(s);
                    text.push(' ');
                }
            }
            _ => {}
        }
    }
    (text != prefix).then_some(text)
}

/// v31 `batch_embed_fields`: the `embed.from` image values of `doc` (base64 strings), in `from` order.
pub fn embed_images(field: &Field, fields: &[Field], doc: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    for from in field.embed["from"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let Some(f) = fields.iter().find(|f| f.name == from) else { continue };
        if let (types::IMAGE, Some(Value::String(s))) = (f.type_.as_str(), doc.get(from)) {
            out.push(s.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn text_from_the_from_fields_like_v31() {
        let mut emb = Field::new("emb", types::FLOAT_ARRAY, false);
        emb.embed = json!({"from": ["title", "tags", "n", "summary"], "model_config": {"model_name": "ts/m"}});
        let fields = vec![
            Field::new("title", types::STRING, false),
            Field::new("tags", types::STRING_ARRAY, false),
            Field::new("n", types::INT32, false),
            Field::new("summary", types::STRING, false),
            emb.clone(),
        ];
        let doc =
            json!({"title": "Rates cut", "tags": ["rba", 5, "economy"], "n": 3}).as_object().cloned().expect("object");
        assert_eq!(embed_text(&emb, &fields, &doc, "").as_deref(), Some("Rates cut rba economy "));
        assert_eq!(embed_text(&emb, &fields, &doc, "passage: ").as_deref(), Some("passage: Rates cut rba economy "));
        let none = json!({"n": 3, "summary": null}).as_object().cloned().expect("object");
        assert_eq!(embed_text(&emb, &fields, &none, "passage: "), None);
    }
}
