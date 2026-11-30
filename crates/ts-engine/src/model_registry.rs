//! The models of a model manager, in memory and in the store: v31's `ConversationModelManager` and
//! `NaturalLanguageSearchModelManager` keep the same map and make the same store writes (`add_model`,
//! `delete_model`, `update_model`), here once. Each manager validates a model its own way before these writes.

use serde_json::Value;
use std::sync::{Arc, RwLock};
use ts_schema::{ApiError, ApiResult};
use ts_store::Store;

use crate::cxx_unordered::CxxUnorderedMap;

pub struct ModelRegistry {
    models: RwLock<CxxUnorderedMap<Value>>,
    store: RwLock<Option<Arc<Store>>>,
    /// The store keys' prefix (`<prefix>_<id>`).
    prefix: &'static str,
}

impl ModelRegistry {
    pub fn new(prefix: &'static str) -> Self {
        ModelRegistry { models: RwLock::new(CxxUnorderedMap::new()), store: RwLock::new(None), prefix }
    }

    fn key(&self, id: &str) -> String {
        format!("{}_{id}", self.prefix)
    }

    fn store(&self) -> Option<Arc<Store>> {
        self.store.read().expect("model store").clone()
    }

    /// Keeps the models in `store` from now on; the models stored there (their JSON), for `init` to add.
    pub fn open(&self, store: Arc<Store>) -> Vec<Vec<u8>> {
        let stored =
            store.scan_prefix(format!("{}_", self.prefix)).filter_map(Result::ok).map(|(_, v)| v.to_vec()).collect();
        *self.store.write().expect("model store") = Some(store);
        stored
    }

    /// v31 `get_model`: 404 "Model not found".
    pub fn get(&self, id: &str) -> ApiResult<Value> {
        self.models.read().expect("models").get(id).cloned().ok_or_else(|| ApiError::new(404, "Model not found"))
    }

    pub fn contains(&self, id: &str) -> bool {
        self.models.read().expect("models").contains_key(id)
    }

    /// `insert_model_for_testing`: in memory only, unchecked.
    pub fn insert(&self, id: &str, model: Value) {
        self.models.write().expect("models").insert(id.to_string(), model);
    }

    /// v31 `get_all_models`: in the models map's (libstdc++) order.
    pub fn all(&self) -> Value {
        Value::Array(self.models.read().expect("models").iter().map(|(_, m)| m.clone()).collect())
    }

    pub fn clear(&self) {
        self.models.write().expect("models").clear();
    }

    /// The write of v31 `add_model`, after its checks: 409 when `id` was taken meanwhile; `model` stored under it
    /// when `write_to_disk`.
    pub fn add(&self, id: String, model: &Value, write_to_disk: bool) -> ApiResult<()> {
        let mut models = self.models.write().expect("models");
        if models.contains_key(id.as_str()) {
            return Err(ApiError::new(409, "Model already exists"));
        }
        models.insert(id.clone(), model.clone());
        if write_to_disk && let Some(store) = self.store() {
            store
                .insert(self.key(&id), ts_json::to_string_pretty(model, 0))
                .map_err(|_| ApiError::new(500, "Error while inserting model into the store"))?;
        }
        Ok(())
    }

    /// v31 `delete_model`: the model removed (404 when unknown), from the store too.
    pub fn delete(&self, id: &str) -> ApiResult<Value> {
        let mut models = self.models.write().expect("models");
        let Some(model) = models.get(id).cloned() else { return Err(ApiError::new(404, "Model not found")) };
        if let Some(store) = self.store() {
            store.remove(self.key(id)).map_err(|_| ApiError::new(500, "Error while deleting model from the store"))?;
        }
        models.remove(id);
        Ok(model)
    }

    /// The write of v31 `update_model`, after its checks: `merged` replaces model `id` (404 when gone), in the store
    /// too; a new `id` in it moves the model (409 when taken).
    pub fn update(&self, id: &str, merged: Value) -> ApiResult<Value> {
        let new_id = merged.get("id").and_then(Value::as_str).unwrap_or(id).to_string();
        let store = self.store();
        let mut models = self.models.write().expect("models");
        if !models.contains_key(id) {
            return Err(ApiError::new(404, "Model not found"));
        }
        if new_id != id {
            if models.contains_key(new_id.as_str()) {
                return Err(ApiError::new(409, "Model id already exists"));
            }
            if let Some(store) = &store {
                store
                    .remove(self.key(id))
                    .map_err(|_| ApiError::new(500, "Error while removing old model from the store"))?;
            }
            let old = models.remove(id);
            if let Some(store) = &store
                && store.insert(self.key(&new_id), ts_json::to_string_pretty(&merged, 0)).is_err()
            {
                if let Some(old) = old {
                    models.insert(id.to_string(), old);
                }
                return Err(ApiError::new(500, "Error while inserting model into the store"));
            }
            models.insert(new_id, merged.clone());
        } else {
            if let Some(store) = &store {
                store
                    .insert(self.key(id), ts_json::to_string_pretty(&merged, 0))
                    .map_err(|_| ApiError::new(500, "Error while inserting model into the store"))?;
            }
            models.insert(id.to_string(), merged.clone());
        }
        Ok(merged)
    }
}

/// `model` with the properties of `patch` set over its own (v31 `update_model`).
pub fn patched(mut model: Value, patch: &Value) -> Value {
    if let (Value::Object(m), Value::Object(p)) = (&mut model, patch) {
        for (k, v) in p {
            m.insert(k.clone(), v.clone());
        }
    }
    model
}
