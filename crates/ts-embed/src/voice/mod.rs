//! v31 voice queries (`VQModel`, `VQModelManager`; src/aq_model.cpp, src/aq_model_manager.cpp): a collection's
//! `voice_query_model` transcribes a search's `voice_query` (a base64 WAV) into its query.

pub mod ggml;
pub mod wav;
pub mod whisper;

use crate::EmbedError;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// v31 `VQModel`: a model that turns audio into text.
pub trait VoiceModel: Send + Sync {
    /// The transcription of a base64 audio, or the error to answer.
    fn transcribe(&self, audio_base64: &str) -> Result<String, EmbedError>;
    fn model_name(&self) -> &str;
}

/// v31 `WhisperModel`.
pub struct WhisperModel {
    name: String,
    model: whisper::Whisper,
    /// v31 transcribes one audio at a time per model.
    lock: Mutex<()>,
}

impl VoiceModel for WhisperModel {
    fn transcribe(&self, audio_base64: &str) -> Result<String, EmbedError> {
        let raw = crate::clip::base64_decode(audio_base64);
        let pcm = wav::read_wav(&raw)
            .ok_or_else(|| EmbedError::new(400, "Invalid audio format. Please provide a 16-bit 16kHz wav file."))?;
        let _one = self.lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(self.model.transcribe(&pcm))
    }

    fn model_name(&self) -> &str {
        &self.name
    }
}

/// `<namespace>/<rest>` → namespace; "unknown" without a `/` (v31 `get_model_namespace`).
fn namespace(name: &str) -> &str {
    name.split_once('/').map_or("unknown", |(ns, _)| ns)
}

fn without_namespace(name: &str) -> &str {
    name.split_once('/').map_or(name, |(_, rest)| rest)
}

/// v31 `VQModelManager`: the voice models in memory by name, downloaded into `<models dir>/voice_query/`.
#[derive(Default)]
pub struct VoiceModels {
    loaded: Mutex<HashMap<String, Arc<dyn VoiceModel>>>,
    download: Mutex<()>,
}

impl VoiceModels {
    /// v31 `validate_and_init_model`: the model, loaded (downloaded first when missing) if it is not in memory.
    pub fn init(&self, models_dir: &Path, model_name: &str) -> Result<Arc<dyn VoiceModel>, EmbedError> {
        if let Some(m) = self.get(model_name) {
            return Ok(m);
        }
        if namespace(model_name) != "ts" {
            return Err(EmbedError::new(400, "Unknown model namespace"));
        }
        let rest = without_namespace(model_name);
        let path = self.download(models_dir, rest)?;
        if namespace(rest) != "whisper" {
            return Err(EmbedError::new(400, "Unknown model namespace"));
        }
        let model =
            whisper::Whisper::load(&path).ok_or_else(|| EmbedError::new(400, "Failed to load voice query model"))?;
        let m: Arc<dyn VoiceModel> =
            Arc::new(WhisperModel { name: model_name.to_string(), model, lock: Mutex::new(()) });
        let mut loaded = self.loaded.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(loaded.entry(model_name.to_string()).or_insert(m).clone())
    }

    /// A model in memory under `model_name` (v31's tests build a collection over a model of their own).
    pub fn register(&self, model_name: &str, model: Arc<dyn VoiceModel>) {
        self.loaded.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(model_name.to_string(), model);
    }

    /// v31 `get_model`.
    pub fn get(&self, model_name: &str) -> Option<Arc<dyn VoiceModel>> {
        self.loaded.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(model_name).cloned()
    }

    /// v31 `delete_model` (a model no collection uses any more).
    pub fn unload(&self, model_name: &str) {
        self.loaded.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(model_name);
    }

    /// v31 `download_model`: `models.json` from the repository, then `<name>.bin` unless the file on disk has its md5.
    fn download(&self, models_dir: &Path, name: &str) -> Result<PathBuf, EmbedError> {
        let home = models_dir.join("voice_query");
        let path = home.join(format!("{name}.bin"));
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let config = crate::models::fetch_json(&format!("{}voice_query/models.json", crate::models::MODELS_REPO_URL))
            .map_err(|_| EmbedError::new(400, "Failed to get model config file"))?;
        let Some(md5) = config.get(format!("{name}.bin")).and_then(|v| v.as_str()) else {
            return Err(EmbedError::new(400, "Voice query model not found"));
        };
        if crate::models::md5_matches(&path, md5) {
            return Ok(path);
        }
        let _one = self.download.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::models::download_file(&format!("{}voice_query/{name}.bin", crate::models::MODELS_REPO_URL), &path, md5)
            .map_err(|_| EmbedError::new(400, "Failed to download voice query model"))?;
        Ok(path)
    }
}
