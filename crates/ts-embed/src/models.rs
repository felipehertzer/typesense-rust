//! Model files on disk, as v31 `EmbedderManager` keeps them (src/embedder_manager.cpp): public models
//! (`ts/<name>`) in `<models>/ts_<name>/`, downloaded from models.typesense.org; the user's own models in
//! `<models>/<name>/`.
//!
//! Deviation: v31 asks the model repository for a public model's `config.json` on every start and every
//! collection create, and downloads again when the repository changed the model, which would leave the
//! stored document vectors made by the old model. Here a public model whose files are present and match
//! the checksums of its saved `config.json` is used as is; the repository is only asked when files are
//! missing or broken.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// v31 `EmbedderManager::MODELS_REPO_URL`.
pub const MODELS_REPO_URL: &str = "https://models.typesense.org/public/";

use crate::EmbedError;

fn err(code: u16, message: impl Into<String>) -> EmbedError {
    EmbedError::new(code, message)
}

/// v31 `get_namespace`: the part before the first `/`, if any.
pub fn namespace(model_name: &str) -> Option<&str> {
    model_name.find('/').map(|i| &model_name[..i])
}

/// v31 `get_model_name_without_namespace`.
pub fn name_without_namespace(model_name: &str) -> &str {
    model_name.find('/').map_or(model_name, |i| &model_name[i + 1..])
}

/// v31 `is_remote_model`: embedded by a remote service, not here.
pub fn is_remote(model_name: &str) -> bool {
    matches!(namespace(model_name), Some("openai" | "google" | "gcp" | "azure"))
}

/// A public model, served by models.typesense.org.
pub fn is_public(model_name: &str) -> bool {
    namespace(model_name) == Some("ts")
}

/// v31 `get_model_subdir`.
pub fn model_dir(models_dir: &Path, model_name: &str) -> PathBuf {
    let name = name_without_namespace(model_name);
    models_dir.join(if is_public(model_name) { format!("ts_{name}") } else { name.to_string() })
}

/// The directory to load `model_name` from: a public model is downloaded when its files are missing or
/// fail their checksums; a user model's files are checked as v31 `validate_and_init_local_model` does.
pub fn prepare(models_dir: &Path, model_name: &str) -> Result<PathBuf, EmbedError> {
    let dir = model_dir(models_dir, model_name);
    if is_public(model_name) {
        prepare_public(&dir, name_without_namespace(model_name))?;
        return Ok(dir);
    }
    if !dir.join("model.onnx").exists() {
        return Err(err(400, "Model file not found"));
    }
    let Ok(bytes) = std::fs::read(dir.join("config.json")) else {
        return Err(err(400, "Config file not found"));
    };
    let config: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| err(400, "Invalid config file"))?;
    let (Some(model_type), Some(vocab)) =
        (config.get("model_type").and_then(|v| v.as_str()), config.get("vocab_file_name").and_then(|v| v.as_str()))
    else {
        return Err(err(400, "Invalid config file"));
    };
    if !dir.join(vocab).exists() {
        return Err(err(400, "Vocab file not found"));
    }
    if !matches!(model_type, "bert" | "xlm_roberta" | "distilbert" | "clip" | "siglip") {
        return Err(err(400, "Invalid model type"));
    }
    Ok(dir)
}

/// The files a public model's `config.json` lists, with their checksums.
fn public_files(config: &serde_json::Value) -> Vec<(String, String)> {
    let s = |k: &str| config.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut files = vec![("model.onnx".to_string(), s("model_md5"))];
    if !s("data_md5").is_empty() {
        files.push(("model.onnx_data".to_string(), s("data_md5")));
    }
    let vocab = config.get("vocab_file_name").and_then(|v| v.as_str()).unwrap_or("vocab.txt");
    if !s("vocab_md5").is_empty() {
        files.push((vocab.to_string(), s("vocab_md5")));
    }
    if !s("tokenizer_md5").is_empty() {
        files.push((s("tokenizer_file_name"), s("tokenizer_md5")));
    }
    if !s("image_processor_md5").is_empty() {
        files.push((s("image_processor_file_name"), s("image_processor_md5")));
    }
    files
}

pub fn md5_matches(path: &Path, md5: &str) -> bool {
    use md5::Digest;
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let mut h = md5::Md5::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => h.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    ts_json::encode::hex(&h.finalize()) == md5
}

fn all_present(dir: &Path, config: &serde_json::Value) -> bool {
    public_files(config).iter().all(|(file, md5)| md5_matches(&dir.join(file), md5))
}

/// v31 `init_public_model`: `config.json` from the repository (the saved one when it cannot be reached),
/// then every file whose checksum does not match. One model is prepared at a time in a process (two
/// collections or managers asking for the same model download it once); other processes are kept apart
/// by `download`'s own temporary files.
fn prepare_public(dir: &Path, name: &str) -> Result<(), EmbedError> {
    static PREPARING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one_at_a_time = PREPARING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let saved: Option<serde_json::Value> =
        std::fs::read(dir.join("config.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    if let Some(config) = &saved
        && all_present(dir, config)
    {
        return Ok(());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let url = format!("{MODELS_REPO_URL}{name}/config.json");
    let fetched = agent.get(&url).config().timeout_global(Some(Duration::from_secs(30))).build().call();
    let config = match fetched {
        Ok(mut r) if r.status().as_u16() == 200 => {
            let body =
                r.body_mut().read_to_vec().map_err(|e| err(500, format!("Could not read the model config: {e}")))?;
            serde_json::from_slice(&body).map_err(|e| err(500, format!("Invalid model config: {e}")))?
        }
        other => match saved {
            Some(c) => c,
            None => {
                let status = other.map_or(0, |r| r.status().as_u16());
                return Err(if status >= 500 {
                    err(status, format!("Model repository is down. Status code: {status}"))
                } else {
                    err(404, "Model not found")
                });
            }
        },
    };
    std::fs::create_dir_all(dir).map_err(|e| err(500, format!("Could not create the model directory: {e}")))?;
    std::fs::write(dir.join("config.json"), serde_json::to_vec(&config).unwrap_or_default())
        .map_err(|e| err(500, format!("Could not save the model config: {e}")))?;
    for (file, md5) in public_files(&config) {
        let path = dir.join(&file);
        if md5_matches(&path, &md5) {
            continue;
        }
        let what = match file.as_str() {
            "model.onnx" => "model file".to_string(),
            "model.onnx_data" => "model data file".to_string(),
            f if config.get("vocab_file_name").and_then(|v| v.as_str()).unwrap_or("vocab.txt") == f => {
                "vocab file".to_string()
            }
            f if config.get("image_processor_file_name").and_then(|v| v.as_str()) == Some(f) => {
                "image processor file".to_string()
            }
            _ => "tokenizer file".to_string(),
        };
        download(&agent, &format!("{MODELS_REPO_URL}{name}/{file}"), &path, &md5)
            .map_err(|_| err(400, format!("Failed to download {what}")))?;
    }
    Ok(())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().http_status_as_error(false).build().into()
}

/// A JSON document from `url` (an error unless it answers 200 with JSON).
pub fn fetch_json(url: &str) -> anyhow::Result<serde_json::Value> {
    let mut r = agent().get(url).config().timeout_global(Some(Duration::from_secs(30))).build().call()?;
    if r.status().as_u16() != 200 {
        anyhow::bail!("status {}", r.status());
    }
    Ok(serde_json::from_slice(&r.body_mut().read_to_vec()?)?)
}

/// `download` with a fresh agent.
pub fn download_file(url: &str, path: &Path, md5: &str) -> anyhow::Result<()> {
    download(&agent(), url, path, md5)
}

/// Streams `url` into `path` through a temporary file of this download alone, which replaces `path` only
/// once its checksum matches: `path` is never a partial or mixed file, whoever else downloads it.
fn download(agent: &ureq::Agent, url: &str, path: &Path, md5: &str) -> anyhow::Result<()> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut r = agent.get(url).call()?;
    if r.status().as_u16() != 200 {
        anyhow::bail!("status {}", r.status());
    }
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("download.{}.{n}", std::process::id()));
    let written = (|| -> anyhow::Result<()> {
        let mut out = std::fs::File::create(&tmp)?;
        std::io::copy(&mut r.body_mut().as_reader(), &mut out)?;
        out.flush()?;
        if !md5_matches(&tmp, md5) {
            anyhow::bail!("checksum mismatch");
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_dirs_like_v31() {
        let m = Path::new("/m");
        assert_eq!(model_dir(m, "ts/all-MiniLM-L12-v2"), Path::new("/m/ts_all-MiniLM-L12-v2"));
        assert_eq!(model_dir(m, "my-model"), Path::new("/m/my-model"));
        assert!(is_remote("openai/text-embedding-3-small") && !is_remote("ts/e5-small"));
        assert_eq!(namespace("e5"), None);
    }

    #[test]
    fn user_model_checks() {
        let d = std::env::temp_dir().join(format!("ts-embed-models-{}", std::process::id()));
        let m = d.join("mine");
        std::fs::create_dir_all(&m).expect("dir");
        assert_eq!(prepare(&d, "mine").unwrap_err().message, "Model file not found");
        std::fs::write(m.join("model.onnx"), b"x").expect("write");
        assert_eq!(prepare(&d, "mine").unwrap_err().message, "Config file not found");
        std::fs::write(m.join("config.json"), br#"{"model_type":"gpt"}"#).expect("write");
        assert_eq!(prepare(&d, "mine").unwrap_err().message, "Invalid config file");
        std::fs::write(m.join("config.json"), br#"{"model_type":"gpt","vocab_file_name":"v.txt"}"#).expect("write");
        assert_eq!(prepare(&d, "mine").unwrap_err().message, "Vocab file not found");
        std::fs::write(m.join("v.txt"), b"[UNK]").expect("write");
        assert_eq!(prepare(&d, "mine").unwrap_err().message, "Invalid model type");
        std::fs::remove_dir_all(&d).expect("cleanup");
    }
}
