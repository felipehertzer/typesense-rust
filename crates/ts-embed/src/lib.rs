//! Local text embeddings, as v31 `TextEmbedder` makes them (src/text_embedder.cpp): the model's ONNX
//! graph through ONNX Runtime (`ort`), mean pooling of the last hidden state over the attention mask, no
//! normalization (the vector search normalizes cosine fields).
//!
//! Models live in `<data-dir>/models/` as v31 keeps them (`models`), each directory with `model.onnx`,
//! `config.json` and the vocabulary. Only BERT models for now (`ts/all-MiniLM-L12-v2` and the like).

pub mod archive;
pub mod clip;
pub mod models;
pub mod personalization;
pub mod sentencepiece;
pub mod tokenizer;
pub mod voice;

use anyhow::{Context, Result, anyhow};
use ort::session::Session;
use ort::value::Tensor;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokenizer::{BertTokenizer, Encoded};

/// A failure with the status and message v31 answers (v31 `embedding_res_t` / `Option` errors).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedError {
    pub code: u16,
    pub message: String,
}

impl EmbedError {
    pub fn new(code: u16, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

/// The model's tokenizer (v31 `TextEmbeddingTokenizer`, by `model_type`).
enum Tokenizer {
    /// `bert` and `distilbert`.
    Bert(Box<BertTokenizer>),
    XlmRoberta(Box<sentencepiece::XlmRobertaTokenizer>),
    Clip(Box<clip::ClipTokenizer>),
}

impl Tokenizer {
    fn encode(&self, text: &str) -> Encoded {
        let (input_ids, attention_mask) = match self {
            Tokenizer::Bert(t) => return t.encode(text),
            Tokenizer::XlmRoberta(t) => t.encode(text),
            Tokenizer::Clip(t) => t.encode(text),
        };
        // A model that takes `token_type_ids` gets zeros (v31's "edge case" for XLM-RoBERTa).
        let token_type_ids = vec![0; input_ids.len()];
        Encoded { input_ids, token_type_ids, attention_mask }
    }
}

pub struct TextEmbedder {
    /// ONNX Runtime's process-wide environment, kept alive with the session.
    _env: ort::environment::Environment,
    session: Arc<Mutex<Session>>,
    /// The thread the session is made and run on.
    thread: Arc<ModelThread>,
    inputs: Arc<TextInputs>,
    tokenizer: Tokenizer,
    num_dim: usize,
    /// The model's image side (`image_embedder: true` in a public model's config).
    image: Option<clip::ImageEmbedder>,
    /// `indexing_prefix` / `query_prefix` of `config.json` (public models carry them there).
    pub indexing_prefix: String,
    pub query_prefix: String,
    /// The latest query embeddings: a multi_search often sends the same text in every search.
    queries: Mutex<QueryCache>,
}

/// v31 `--embedding-cache-num-entries` (default 100): query embeddings kept per model. It can change while
/// the server runs (`POST /config`).
static QUERY_CACHE_ENTRIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(100);

/// Sets how many query embeddings each model keeps (0 keeps none).
pub fn set_query_cache_entries(n: usize) {
    QUERY_CACHE_ENTRIES.store(n, std::sync::atomic::Ordering::Relaxed);
}

/// Query texts → embeddings, the least recently used dropped past the configured number. An embedding
/// depends on the text only, so a cached one is the one the model would give.
#[derive(Default)]
struct QueryCache {
    map: std::collections::HashMap<String, (u64, Vec<f32>)>,
    tick: u64,
}

impl QueryCache {
    fn cap() -> usize {
        QUERY_CACHE_ENTRIES.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn get(&mut self, text: &str) -> Option<Vec<f32>> {
        self.tick += 1;
        let tick = self.tick;
        self.map.get_mut(text).map(|e| {
            e.0 = tick;
            e.1.clone()
        })
    }

    fn put(&mut self, text: &str, v: &[f32]) {
        let cap = Self::cap();
        if cap == 0 {
            return;
        }
        // A loop, as the number may have been lowered meanwhile.
        while self.map.len() >= cap
            && let Some(oldest) = self.map.iter().min_by_key(|(_, e)| e.0).map(|(k, _)| k.clone())
        {
            self.map.remove(&oldest);
        }
        self.tick += 1;
        self.map.insert(text.to_string(), (self.tick, v.to_vec()));
    }
}

/// What a text run gives the model and takes from it.
struct TextInputs {
    output_name: String,
    has_attention_mask: bool,
    has_token_type_ids: bool,
    /// The model takes `pixel_values` (CLIP): a text runs with a placeholder image and its embedding is the model's
    /// own output, not pooled.
    is_image_model: bool,
}

/// A model's own thread: its session is made and run there, so the memory ONNX Runtime allocates and frees in a
/// run comes from one allocator arena and serves the next run. Run on the request threads, each thread's arena
/// kept its last runs' memory: an application's 4 importing test processes peaked at 383 MiB that way, 254 MiB with
/// every free given back at once.
pub(crate) struct ModelThread {
    jobs: std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>,
}

impl ModelThread {
    fn spawn() -> Result<Arc<Self>> {
        let (jobs, rx) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
        std::thread::Builder::new().name("onnx-model".into()).spawn(move || {
            for job in rx {
                // A panic fails its own call (its answer is never sent), not the model's later ones.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            }
        })?;
        Ok(Arc::new(Self { jobs }))
    }

    /// `f` run on the model's thread; the thread stops when the model is dropped.
    pub(crate) fn run<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> Result<T> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.jobs
            .send(Box::new(move || {
                let _ = tx.send(f());
            }))
            .map_err(|_| anyhow!("model thread stopped"))?;
        rx.recv().map_err(|_| anyhow!("model run panicked"))
    }
}

/// The process's ONNX Runtime environment. `ort` allows one per process, ever (a second `build` fails even
/// after the first is dropped), so every model's session shares this one.
pub(crate) fn onnx_env() -> Result<ort::environment::Environment> {
    static ENV: std::sync::OnceLock<ort::environment::Environment> = std::sync::OnceLock::new();
    static INIT: Mutex<()> = Mutex::new(());
    if let Some(env) = ENV.get() {
        return Ok(env.clone());
    }
    let _one = INIT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(env) = ENV.get() {
        return Ok(env.clone());
    }
    let env = ort::init().with_name("typesense-rust").build()?;
    let _ = ENV.set(env.clone());
    Ok(env)
}

/// A session of the model at `path` on ONNX Runtime's CPU provider, as v31 runs its models. Left to itself,
/// `ort` picks a device, and on macOS that is CoreML, which compiles a plan per input shape and keeps every
/// one (3.2 GB after one batch of 8 × 512 tokens) and was 5× slower here. Without the arena and memory
/// patterns a run's memory is given back when it ends instead of staying at the largest batch seen (~4%
/// slower).
pub(crate) fn cpu_session(env: &ort::environment::Environment, path: &Path) -> Result<Session> {
    let e = |e: ort::Error<ort::session::builder::SessionBuilder>| anyhow!("{e}");
    Ok(Session::builder(env)?
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
        .map_err(e)?
        .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()])
        .map_err(e)?
        .with_memory_pattern(false)
        .map_err(e)?
        .commit_from_file(path)?)
}

impl TextEmbedder {
    /// Loads `model.onnx` and the vocabulary named in `config.json` from `dir`.
    pub fn load(dir: &Path) -> Result<Self> {
        let config: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("config.json")).context("config.json")?)
                .context("config.json")?;
        let model_type = config.get("model_type").and_then(|v| v.as_str()).unwrap_or("bert");
        let vocab_file = config.get("vocab_file_name").and_then(|v| v.as_str()).unwrap_or("vocab.txt");
        let tokenizer = match model_type {
            "bert" | "distilbert" => {
                let vocab = std::fs::read_to_string(dir.join(vocab_file)).with_context(|| vocab_file.to_string())?;
                Tokenizer::Bert(Box::new(BertTokenizer::from_vocab(&vocab)?))
            }
            "xlm_roberta" => {
                let t = sentencepiece::XlmRobertaTokenizer::load(&dir.join(vocab_file))
                    .with_context(|| vocab_file.to_string())?;
                Tokenizer::XlmRoberta(Box::new(
                    t.with_max_len(max_seq_length(dir, &config).unwrap_or(sentencepiece::XLM_ROBERTA_MAX_LEN)),
                ))
            }
            "clip" => Tokenizer::Clip(Box::new(
                clip::ClipTokenizer::load(&dir.join(vocab_file)).with_context(|| vocab_file.to_string())?,
            )),
            other => return Err(anyhow!("model type `{other}` is not supported")),
        };
        let env = onnx_env()?;
        let thread = ModelThread::spawn()?;
        let (env2, path) = (env.clone(), dir.join("model.onnx"));
        let session = thread.run(move || cpu_session(&env2, &path))?.context("model.onnx")?;
        // v31 takes the first output shaped [-1, -1, dim] (or [-1, dim]).
        let mut output = None;
        for o in session.outputs() {
            if let Some(shape) = o.dtype().tensor_shape() {
                let dims: Vec<i64> = shape.iter().copied().collect();
                if dims.len() == 3 && dims[2] > 0 {
                    output = Some((o.name().to_string(), dims[2] as usize));
                    break;
                }
                if dims.len() == 2 && dims[1] > 0 {
                    output = Some((o.name().to_string(), dims[1] as usize));
                    break;
                }
            }
        }
        let (output_name, num_dim) = output.ok_or_else(|| anyhow!("model has no embedding output"))?;
        let inputs: Vec<String> = session.inputs().iter().map(|i| i.name().to_string()).collect();
        let text = |k: &str| config.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let is_image_model = inputs.iter().any(|n| n == "pixel_values");
        let session = Arc::new(Mutex::new(session));
        // v31 `validate_and_init_local_model`: a model that takes `pixel_values` (`is_image_embedding()`) gets an
        // image embedder, whatever its tokenizer (`clip`, or `distilbert` for the multilingual CLIP).
        let image = if is_image_model {
            let processor =
                config.get("image_processor_file_name").and_then(|v| v.as_str()).unwrap_or("clip_image_processor.onnx");
            Some(
                clip::ImageEmbedder::load(dir, processor, session.clone(), thread.clone(), &inputs)
                    .context("image processor")?,
            )
        } else {
            None
        };
        Ok(Self {
            indexing_prefix: text("indexing_prefix"),
            query_prefix: text("query_prefix"),
            _env: env,
            inputs: Arc::new(TextInputs {
                output_name,
                has_attention_mask: inputs.iter().any(|n| n == "attention_mask"),
                has_token_type_ids: !is_image_model && inputs.len() == 3,
                is_image_model,
            }),
            image,
            session,
            thread,
            tokenizer,
            num_dim,
            queries: Mutex::new(QueryCache::default()),
        })
    }

    pub fn num_dim(&self) -> usize {
        self.num_dim
    }

    /// The model's image embedder (v31 `get_image_embedder`), if it has one.
    pub fn image_embedder(&self) -> Option<&clip::ImageEmbedder> {
        self.image.as_ref()
    }

    pub fn encode(&self, text: &str) -> Encoded {
        self.tokenizer.encode(text)
    }

    /// v31 `TextEmbedder::embed_query`.
    pub fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        if let Some(v) = self.queries.lock().map_err(|_| anyhow!("query cache lock poisoned"))?.get(text) {
            return Ok(v);
        }
        let enc = self.tokenizer.encode(text);
        let v = self.run(vec![enc])?.pop().ok_or_else(|| anyhow!("model returned no embedding"))?;
        self.queries.lock().map_err(|_| anyhow!("query cache lock poisoned"))?.put(text, &v);
        Ok(v)
    }

    /// v31 `TextEmbedder::embed_documents` for a local model: one result per text, in order.
    ///
    /// Deviation: v31 pads batches of 8 texts to their longest (`batch_encode`), which moves a document's
    /// vector by up to ~7e-7 depending on the other documents in its import batch. Here a batch only holds
    /// texts of the same token count, so nothing is padded and every vector equals the text's
    /// `embed_query` bit for bit, whatever was imported with it. A batch of long texts also holds fewer than 8
    /// (`DOC_BATCH_SCORES`).
    pub fn embed_documents(&self, texts: &[String]) -> Vec<std::result::Result<Vec<f32>, EmbedError>> {
        let encoded: Vec<Encoded> = texts.iter().map(|t| self.tokenizer.encode(t)).collect();
        let mut order: Vec<usize> = (0..texts.len()).collect();
        order.sort_by_key(|&i| (encoded[i].input_ids.len(), i));
        let mut out: Vec<Option<std::result::Result<Vec<f32>, EmbedError>>> = vec![None; texts.len()];
        let mut batches: Vec<&[usize]> = Vec::new();
        for group in order.chunk_by(|&a, &b| encoded[a].input_ids.len() == encoded[b].input_ids.len()) {
            let len = encoded[group[0]].input_ids.len().max(1);
            for chunk in group.chunks((DOC_BATCH_SCORES / (len * len)).clamp(1, DOC_BATCH)) {
                if encoded[chunk[0]].input_ids.is_empty() {
                    chunk
                        .iter()
                        .for_each(|&i| out[i] = Some(Err(EmbedError::new(400, "Invalid input: empty sequence"))));
                } else {
                    batches.push(chunk);
                }
            }
        }
        let result = |r: Result<Vec<Vec<f32>>>,
                      chunk: &[usize],
                      out: &mut Vec<Option<std::result::Result<Vec<f32>, EmbedError>>>| match r {
            Ok(vs) => chunk.iter().zip(vs).for_each(|(&i, v)| out[i] = Some(Ok(v))),
            Err(e) => chunk.iter().for_each(|&i| out[i] = Some(Err(EmbedError::new(500, format!("{e:#}"))))),
        };
        for chunk in batches {
            let batch: Vec<Encoded> = chunk.iter().map(|&i| encoded[i].clone()).collect();
            result(self.run(batch), chunk, &mut out);
        }
        out.into_iter().map(|r| r.unwrap_or_else(|| Err(EmbedError::new(500, "model returned no embedding")))).collect()
    }

    /// Runs the model on `batch` (every row the same length) on its thread and mean-pools each row over its mask.
    fn run(&self, batch: Vec<Encoded>) -> Result<Vec<Vec<f32>>> {
        let (session, inputs) = (self.session.clone(), self.inputs.clone());
        self.thread.run(move || inputs.run(&session, &batch))?
    }
}

impl TextInputs {
    fn run(&self, session: &Mutex<Session>, batch: &[Encoded]) -> Result<Vec<Vec<f32>>> {
        let mut session = session.lock().map_err(|_| anyhow!("embedder lock poisoned"))?;
        let rows = batch.len();
        let n = batch[0].input_ids.len();
        let flat =
            |f: fn(&Encoded) -> &Vec<i64>| -> Vec<i64> { batch.iter().flat_map(|e| f(e).iter().copied()).collect() };
        let mut inputs: Vec<(String, Tensor<i64>)> =
            vec![("input_ids".into(), Tensor::from_array(([rows, n], flat(|e| &e.input_ids)))?)];
        if self.has_attention_mask {
            inputs.push(("attention_mask".into(), Tensor::from_array(([rows, n], flat(|e| &e.attention_mask)))?));
        }
        if self.has_token_type_ids {
            inputs.push(("token_type_ids".into(), Tensor::from_array(([rows, n], flat(|e| &e.token_type_ids)))?));
        }
        let mut inputs: Vec<(String, ort::value::DynValue)> =
            inputs.into_iter().map(|(k, v)| (k, v.into_dyn())).collect();
        if self.is_image_model {
            // v31: a placeholder image (every value 0.5) for a text-only run.
            inputs.push((
                "pixel_values".into(),
                Tensor::from_array(([1usize, 3, 224, 224], vec![0.5f32; 3 * 224 * 224]))?.into_dyn(),
            ));
        }
        let outputs = session.run(inputs)?;
        let (shape, data) = outputs[self.output_name.as_str()].try_extract_tensor::<f32>()?;
        let dims: Vec<usize> = shape.iter().map(|d| *d as usize).collect();
        match dims[..] {
            [r, seq, dim] if r == rows => Ok((0..rows)
                .map(|i| mean_pooling(&data[i * seq * dim..(i + 1) * seq * dim], seq, dim, &batch[i].attention_mask))
                .collect()),
            [r, dim] if r == rows => Ok((0..rows).map(|i| data[i * dim..(i + 1) * dim].to_vec()).collect()),
            _ => Err(anyhow!("unexpected output shape {dims:?}")),
        }
    }
}

/// How many texts go through the model at once (v31: 8).
pub const DOC_BATCH: usize = 8;

/// Most attention scores (texts × tokens²) a batch computes: 8 texts of 256 tokens, 2 of 512. A batch's scores
/// are held at once, so 8 texts of 512 tokens held ~250 MB more for a few percent of speed.
pub const DOC_BATCH_SCORES: usize = 8 * 256 * 256;

/// v31 `TextEmbedder::mean_pooling`: per dimension the mask-weighted sum over tokens (f32, in token
/// order), divided by the mask sum.
pub fn mean_pooling(data: &[f32], seq: usize, dim: usize, mask: &[i64]) -> Vec<f32> {
    let mut out = Vec::with_capacity(dim);
    for i in 0..dim {
        let mut sum = 0.0f32;
        for j in 0..seq {
            sum += data[j * dim + i] * mask[j] as f32;
        }
        out.push(sum);
    }
    let mut mask_sum = 0.0f32;
    for m in mask {
        mask_sum += *m as f32;
    }
    for v in &mut out {
        *v /= mask_sum;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_onnx_environment_for_every_model() {
        // `ort` refuses a second environment, so a second model could not load before they shared one.
        let first = onnx_env().expect("first model");
        let second = onnx_env().expect("second model");
        drop((first, second));
        assert!(onnx_env().is_ok());
    }

    #[test]
    fn query_cache_keeps_the_recent_ones() {
        let mut c = QueryCache::default();
        for i in 0..QueryCache::cap() {
            c.put(&format!("q{i}"), &[i as f32]);
        }
        assert_eq!(c.get("q0"), Some(vec![0.0]));
        c.put("new", &[9.0]);
        assert_eq!(c.map.len(), QueryCache::cap());
        assert!(c.get("q1").is_none(), "the least recently used goes");
        assert_eq!(c.get("q0"), Some(vec![0.0]));
        assert_eq!(c.get("new"), Some(vec![9.0]));
    }
}

#[cfg(test)]
mod doc_batch_tests {
    use super::*;

    /// Documents embedded in batches (8 of a length, fewer of long texts) get the vectors the model gives each text
    /// alone (`embed_query`), bit for bit. When the model is in the test models dir.
    #[test]
    fn document_batches_give_the_vectors_of_one_text_at_a_time() {
        let dir = std::env::var("TS_V31_TEST_MODELS")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/v31-test-models").to_string());
        let dir = std::path::Path::new(&dir).join("ts_all-MiniLM-L12-v2");
        if !dir.join("model.onnx").exists() {
            eprintln!("skipped: {} missing", dir.display());
            return;
        }
        let e = TextEmbedder::load(&dir).expect("load");
        let words = ["rates", "rise", "bank", "court", "rules", "budget", "pears", "plums", "mining", "theatre"];
        // 70 texts over 7 lengths: several batches of 8 per length, short last ones, and texts cut at 512 tokens
        // that go 2 to a batch.
        let texts: Vec<String> = (0..70)
            .map(|i| {
                let n = if i % 7 == 6 { 600 } else { 3 + (i % 7) * 40 };
                (0..n).map(|k| words[(i * 7 + k) % words.len()]).collect::<Vec<_>>().join(" ")
            })
            .collect();
        assert_eq!(DOC_BATCH_SCORES / (512 * 512), 2);
        let docs = e.embed_documents(&texts);
        for (t, d) in texts.iter().zip(docs) {
            let d = d.expect("embedded");
            let q = e.embed_query(t).expect("query");
            assert!(d.iter().map(|x| x.to_bits()).eq(q.iter().map(|x| x.to_bits())), "{t}");
        }
    }
}

/// The model's longest input in tokens, when its files say: `max_seq_length` in `sentence_bert_config.json`
/// (sentence-transformers) or in `config.json`.
fn max_seq_length(dir: &Path, config: &serde_json::Value) -> Option<usize> {
    let read = |v: &serde_json::Value| v.get("max_seq_length").and_then(serde_json::Value::as_u64).map(|n| n as usize);
    std::fs::read(dir.join("sentence_bert_config.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|c| read(&c))
        .or_else(|| read(config))
}

#[cfg(test)]
mod xlmr_tests {
    /// Known XLM-RoBERTa tokenizations (the fairseq ids of `xlm-roberta-base`, whose SentencePiece model the
    /// multilingual E5 models share), when the model is in the test models dir.
    #[test]
    fn xlm_roberta_ids() {
        let dir = std::env::var("TS_V31_TEST_MODELS")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/v31-test-models").to_string());
        let path = std::path::Path::new(&dir).join("ts_multilingual-e5-small/sentencepiece.bpe.model");
        if !path.exists() {
            eprintln!("skipped: {} missing", path.display());
            return;
        }
        let t = super::sentencepiece::XlmRobertaTokenizer::load(&path).unwrap();
        assert_eq!(t.encode("Hello world").0, vec![0, 35378, 8999, 2]);
        assert_eq!(t.encode("Hello world!").0, vec![0, 35378, 8999, 38, 2]);
        assert_eq!(t.encode("   ").0, vec![0, 2]);
        // The precompiled NFKC map (full-width letters) and extra whitespace removed.
        assert_eq!(t.encode("\u{FF28}\u{FF45}\u{FF4C}\u{FF4C}\u{FF4F}   world  ").0, vec![0, 35378, 8999, 2]);
        // A long text goes to 512 tokens (v31 cut at 128, #3004), or to the model's own `max_seq_length`; the last
        // token is `</s>` and the start is the same either way.
        let long = "the quick brown fox jumps over the lazy dog ".repeat(80);
        let full = t.encode(&long).0;
        assert_eq!(full.len(), 512);
        assert_eq!(full[511], 2);
        let t128 = super::sentencepiece::XlmRobertaTokenizer::load(&path).unwrap().with_max_len(128);
        let cut = t128.encode(&long).0;
        assert_eq!(cut.len(), 128);
        assert_eq!((cut[127], &cut[..127]), (2, &full[..127]));
    }
}
