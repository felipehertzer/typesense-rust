//! v31 `PersonalizationModel` (src/personalization_model.cpp): the `ts/tyrec-1` recommendation model, three
//! ONNX graphs in one model directory (`per_<id>` under the models directory):
//! - `user_model.onnx` and `item_model.onnx` embed a document from its features (`"<mapping>: <value>"`
//!   strings), each feature tokenized with the BERT vocabulary (`vocab.txt`): inputs `input_ids` and
//!   `attention_mask` shaped `[batch, features, tokens]`, output `[batch, dim]`;
//! - `recommendation_model.onnx` turns a user's last events (the user embeddings of the documents) into the
//!   vector a recommendation searches with: inputs `user_embeddings` `[batch, events, dim]` and `user_mask`
//!   `[batch, events]`, output `[batch, dim]`.

use crate::tokenizer::BertTokenizer;
use crate::{cpu_session, onnx_env};
use anyhow::{Context, Result, anyhow};
use ort::session::Session;
use ort::value::Tensor;
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

pub const RECOMMENDATION_MODEL: &str = "recommendation_model.onnx";
pub const USER_MODEL: &str = "user_model.onnx";
pub const ITEM_MODEL: &str = "item_model.onnx";
pub const VOCAB: &str = "vocab.txt";
pub const PROMPTS: &str = "prompts.json";
pub const METADATA: &str = "metadata.json";

/// v31 `PersonalizationModel::valid_model_names`.
pub const VALID_MODEL_NAMES: [(&str, &str); 2] = [("recommendation", "tyrec-1"), ("search", "tyrec-2")];

/// How many documents go through the user or item model at once (v31: 8).
pub const BATCH: usize = 8;

/// The tokens of one document's features, each padded to the longest (v31 `encode_features`).
struct Encoded {
    features: usize,
    tokens: usize,
    input_ids: Vec<i64>,
    attention_mask: Vec<i64>,
}

pub struct PersonalizationModel {
    _env: ort::environment::Environment,
    recommendation: Mutex<Session>,
    user: Mutex<Session>,
    item: Mutex<Session>,
    tokenizer: BertTokenizer,
    num_dim: usize,
    /// `prompts.json`'s `q` and `d` (v31 reads them; no model call uses them yet).
    pub query_prompt: String,
    pub item_prompt: String,
}

/// An ONNX Runtime failure, as v31 reports it: `{"message": "ONNX runtime error", "error": …}`.
pub fn onnx_error(e: impl std::fmt::Display) -> Value {
    serde_json::json!({"message": "ONNX runtime error", "error": e.to_string()})
}

/// v31 `PersonalizationModel::validate_model`: the model's `id`, `name` (`ts/<model>`) and `type`, and the
/// model allowed for the type.
pub fn validate_model(model: &Value) -> std::result::Result<(), String> {
    if !model.get("id").is_some_and(Value::is_string) {
        return Err("Missing or invalid 'id' field.".into());
    }
    let Some(name) = model.get("name").and_then(Value::as_str) else {
        return Err("Missing or invalid 'name' field.".into());
    };
    let Some((namespace, model_name)) = name.split_once('/').filter(|(_, rest)| !rest.contains('/')) else {
        return Err("Model name must contain exactly one '/' character.".into());
    };
    if namespace != "ts" {
        return Err("Model namespace must be 'ts'.".into());
    }
    if model_name.is_empty() {
        return Err("Model name part cannot be empty.".into());
    }
    let Some(type_) = model.get("type").and_then(Value::as_str) else {
        return Err("Missing or invalid 'type' field. Must be either 'recommendation' or 'search'.".into());
    };
    if type_ != "recommendation" && type_ != "search" {
        return Err("Invalid type. Must be either 'recommendation' or 'search'.".into());
    }
    if !VALID_MODEL_NAMES.iter().any(|(t, n)| *t == type_ && *n == model_name) {
        return Err("Invalid model name for type. Use 'tyrec-1' for recommendation and 'tyrec-2' for search.".into());
    }
    Ok(())
}

/// The shape of a session's first input or output.
fn shape(s: &Session, input: bool) -> Option<Vec<i64>> {
    let dtype = if input { s.inputs().first()?.dtype().clone() } else { s.outputs().first()?.dtype().clone() };
    dtype.tensor_shape().map(|sh| sh.iter().copied().collect())
}

impl PersonalizationModel {
    /// v31 `PersonalizationModel(model_id)`: the three sessions, the vocabulary and the prompts of `dir`.
    pub fn load(dir: &Path) -> Result<Self> {
        let prompts: Value =
            std::fs::read(dir.join(PROMPTS)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        let prompt = |k: &str| prompts.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let vocab = std::fs::read_to_string(dir.join(VOCAB)).context(VOCAB)?;
        let tokenizer = BertTokenizer::from_vocab(&vocab)?;
        let env = onnx_env()?;
        let recommendation = cpu_session(&env, &dir.join(RECOMMENDATION_MODEL)).context(RECOMMENDATION_MODEL)?;
        let user = cpu_session(&env, &dir.join(USER_MODEL)).context(USER_MODEL)?;
        let item = cpu_session(&env, &dir.join(ITEM_MODEL)).context(ITEM_MODEL)?;
        // v31: the last dimension of the recommendation model's output.
        let num_dim = shape(&recommendation, false)
            .and_then(|s| s.last().copied())
            .filter(|d| *d > 0)
            .ok_or_else(|| anyhow!("model has no embedding output"))? as usize;
        Ok(Self {
            _env: env,
            recommendation: Mutex::new(recommendation),
            user: Mutex::new(user),
            item: Mutex::new(item),
            tokenizer,
            num_dim,
            query_prompt: prompt("q"),
            item_prompt: prompt("d"),
        })
    }

    pub fn num_dim(&self) -> usize {
        self.num_dim
    }

    /// v31 `validate_model_io`: 3-D inputs and 2-D outputs.
    ///
    /// Deviation: the item model's input is checked (v31 checks the user model's twice).
    pub fn validate_io(&self) -> std::result::Result<(), String> {
        let lock = |m: &Mutex<Session>| {
            m.lock().map_err(|_| "model lock poisoned".to_string()).map(|s| (shape(&s, true), shape(&s, false)))
        };
        let (rec_in, rec_out) = lock(&self.recommendation)?;
        let (user_in, user_out) = lock(&self.user)?;
        let (item_in, item_out) = lock(&self.item)?;
        let dims = |s: &Option<Vec<i64>>| s.as_ref().map_or(0, Vec::len);
        if dims(&rec_in) != 3 {
            return Err(
                "Invalid input tensor shape. Expected 3D tensor with batch size, sequence, and embedding dims".into()
            );
        }
        if dims(&rec_out) != 2 {
            return Err("Invalid output tensor shape. Expected 2D tensor with batch size, and embedding dims".into());
        }
        if dims(&user_in) != 3 {
            return Err(
                "Invalid user input tensor shape. Expected 3D tensor with batch size, sentence, and embedding dims"
                    .into(),
            );
        }
        if dims(&user_out) != 2 {
            return Err(
                "Invalid user output tensor shape. Expected 2D tensor with batch size, and embedding dims".into()
            );
        }
        if dims(&item_in) != 3 {
            return Err(
                "Invalid item input tensor shape. Expected 3D tensor with batch size, sequence, and embedding dims"
                    .into(),
            );
        }
        if dims(&item_out) != 2 {
            return Err(
                "Invalid item output tensor shape. Expected 2D tensor with batch size, and embedding dims".into()
            );
        }
        Ok(())
    }

    /// The rows of a `[batch, dim]` output.
    fn rows(
        &self,
        session: &Mutex<Session>,
        inputs: Vec<(String, ort::value::DynValue)>,
        batch: usize,
    ) -> std::result::Result<Vec<Vec<f32>>, String> {
        let mut s = session.lock().map_err(|_| "model lock poisoned".to_string())?;
        let out_name = s.outputs().first().map(|o| o.name().to_string()).ok_or("model has no output")?;
        let outputs = s.run(inputs).map_err(|e| e.to_string())?;
        let (shape, data) = outputs[out_name.as_str()].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
        let dim = self.num_dim;
        if shape.first().copied() != Some(batch as i64) || data.len() < batch * dim {
            return Err(format!("unexpected output shape {:?}", shape.iter().collect::<Vec<_>>()));
        }
        Ok((0..batch).map(|i| data[i * dim..(i + 1) * dim].to_vec()).collect())
    }

    /// v31 `embed_recommendations`: one user's event embeddings (all of one length) and mask.
    pub fn embed_recommendations(&self, events: &[Vec<f32>], mask: &[i64]) -> std::result::Result<Vec<f32>, String> {
        let mut r = self.batch_embed_recommendations(&[events.to_vec()], &[mask.to_vec()])?;
        r.pop().ok_or_else(|| "model returned no embedding".to_string())
    }

    /// v31 `batch_embed_recommendations`: every user with the same number of events of the same length.
    pub fn batch_embed_recommendations(
        &self,
        users: &[Vec<Vec<f32>>],
        masks: &[Vec<i64>],
    ) -> std::result::Result<Vec<Vec<f32>>, String> {
        let (Some(first), true) = (users.first(), users.len() == masks.len()) else { return Err("no input".into()) };
        let (events, dim) = (first.len(), first.first().map_or(0, Vec::len));
        if events == 0 || dim == 0 {
            return Err("no input".into());
        }
        if users.iter().any(|u| u.len() != events || u.iter().any(|v| v.len() != dim))
            || masks.iter().any(|m| m.len() != events)
        {
            return Err("inputs of different shapes".into());
        }
        let flat: Vec<f32> = users.iter().flatten().flatten().copied().collect();
        let mask: Vec<i64> = masks.iter().flatten().copied().collect();
        let n = users.len();
        let inputs = vec![
            (
                "user_embeddings".to_string(),
                Tensor::from_array(([n, events, dim], flat)).map_err(|e| e.to_string())?.into_dyn(),
            ),
            ("user_mask".to_string(), Tensor::from_array(([n, events], mask)).map_err(|e| e.to_string())?.into_dyn()),
        ];
        self.rows(&self.recommendation, inputs, n)
    }

    /// v31 `encode_features`: each feature tokenized, then padded with 0 to the longest.
    fn encode(&self, features: &[String]) -> Encoded {
        let enc: Vec<_> = features.iter().map(|f| self.tokenizer.encode(f)).collect();
        let tokens = enc.iter().map(|e| e.input_ids.len()).max().unwrap_or(0);
        let mut input_ids = Vec::with_capacity(enc.len() * tokens);
        let mut attention_mask = Vec::with_capacity(enc.len() * tokens);
        for e in &enc {
            input_ids.extend(e.input_ids.iter().copied().chain(std::iter::repeat(0)).take(tokens));
            attention_mask.extend(e.attention_mask.iter().copied().chain(std::iter::repeat(0)).take(tokens));
        }
        Encoded { features: enc.len(), tokens, input_ids, attention_mask }
    }

    /// The user or item model over documents' features, one result per document, in order.
    ///
    /// Deviation: v31 pads a batch of 8 documents to its longest feature (`encode_batch`) and assumes every
    /// document has as many features as the first (with fewer or more, the tensor does not match its shape).
    /// Here a batch only holds documents of the same feature count and token count, so nothing is padded
    /// beyond the document's own features and every vector equals the document's single `embed_user` /
    /// `embed_item`, whatever was imported with it.
    fn batch_embed(
        &self,
        session: &Mutex<Session>,
        docs: &[Vec<String>],
    ) -> Vec<std::result::Result<Vec<f32>, String>> {
        let encoded: Vec<Encoded> = docs.iter().map(|d| self.encode(d)).collect();
        let mut order: Vec<usize> = (0..docs.len()).collect();
        order.sort_by_key(|&i| (encoded[i].features, encoded[i].tokens, i));
        let mut out: Vec<Option<std::result::Result<Vec<f32>, String>>> = vec![None; docs.len()];
        let key = |i: usize| (encoded[i].features, encoded[i].tokens);
        for group in order.chunk_by(|&a, &b| key(a) == key(b)) {
            for chunk in group.chunks(BATCH) {
                let (features, tokens) = key(chunk[0]);
                if features == 0 || tokens == 0 {
                    chunk.iter().for_each(|&i| out[i] = Some(Err("no features to embed".into())));
                    continue;
                }
                let ids: Vec<i64> = chunk.iter().flat_map(|&i| encoded[i].input_ids.iter().copied()).collect();
                let mask: Vec<i64> = chunk.iter().flat_map(|&i| encoded[i].attention_mask.iter().copied()).collect();
                let n = chunk.len();
                let run = || -> std::result::Result<Vec<Vec<f32>>, String> {
                    let inputs = vec![
                        (
                            "input_ids".to_string(),
                            Tensor::from_array(([n, features, tokens], ids)).map_err(|e| e.to_string())?.into_dyn(),
                        ),
                        (
                            "attention_mask".to_string(),
                            Tensor::from_array(([n, features, tokens], mask)).map_err(|e| e.to_string())?.into_dyn(),
                        ),
                    ];
                    self.rows(session, inputs, n)
                };
                match run() {
                    Ok(vs) => chunk.iter().zip(vs).for_each(|(&i, v)| out[i] = Some(Ok(v))),
                    Err(e) => chunk.iter().for_each(|&i| out[i] = Some(Err(e.clone()))),
                }
            }
        }
        out.into_iter().map(|r| r.unwrap_or_else(|| Err("model returned no embedding".into()))).collect()
    }

    /// v31 `embed_user`.
    pub fn embed_user(&self, features: &[String]) -> std::result::Result<Vec<f32>, String> {
        self.batch_embed(&self.user, &[features.to_vec()])
            .pop()
            .unwrap_or_else(|| Err("model returned no embedding".into()))
    }

    /// v31 `embed_item`.
    pub fn embed_item(&self, features: &[String]) -> std::result::Result<Vec<f32>, String> {
        self.batch_embed(&self.item, &[features.to_vec()])
            .pop()
            .unwrap_or_else(|| Err("model returned no embedding".into()))
    }

    /// v31 `batch_embed_users`.
    pub fn batch_embed_users(&self, docs: &[Vec<String>]) -> Vec<std::result::Result<Vec<f32>, String>> {
        self.batch_embed(&self.user, docs)
    }

    /// v31 `batch_embed_items`.
    pub fn batch_embed_items(&self, docs: &[Vec<String>]) -> Vec<std::result::Result<Vec<f32>, String>> {
        self.batch_embed(&self.item, docs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_like_v31() {
        let ok = json!({"id": "m", "name": "ts/tyrec-1", "type": "recommendation"});
        assert_eq!(validate_model(&ok), Ok(()));
        let err = |v: Value| validate_model(&v).unwrap_err();
        assert_eq!(err(json!({"name": "ts/tyrec-1"})), "Missing or invalid 'id' field.");
        assert_eq!(err(json!({"id": "m"})), "Missing or invalid 'name' field.");
        assert_eq!(err(json!({"id": "m", "name": "tyrec-1"})), "Model name must contain exactly one '/' character.");
        assert_eq!(err(json!({"id": "m", "name": "ts/a/b"})), "Model name must contain exactly one '/' character.");
        assert_eq!(err(json!({"id": "m", "name": "x/tyrec-1"})), "Model namespace must be 'ts'.");
        assert_eq!(err(json!({"id": "m", "name": "ts/"})), "Model name part cannot be empty.");
        assert_eq!(
            err(json!({"id": "m", "name": "ts/tyrec-1"})),
            "Missing or invalid 'type' field. Must be either 'recommendation' or 'search'."
        );
        assert_eq!(
            err(json!({"id": "m", "name": "ts/tyrec-1", "type": "x"})),
            "Invalid type. Must be either 'recommendation' or 'search'."
        );
        assert_eq!(
            err(json!({"id": "m", "name": "ts/tyrec-2", "type": "recommendation"})),
            "Invalid model name for type. Use 'tyrec-1' for recommendation and 'tyrec-2' for search."
        );
    }
}
